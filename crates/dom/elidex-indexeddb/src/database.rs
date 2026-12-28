//! `IndexedDB` database open/delete/upgrade protocol.
//!
//! Implements the W3C `IndexedDB` 3.0 algorithms to open (§5.1), delete (§5.3) and
//! upgrade (§5.7) a database. Opening:
//! - DB not found → create + `upgradeneeded`
//! - version > current → `upgradeneeded` (versionchange transaction)
//! - version < current → `VersionError`
//! - version == current → success

use crate::backend::{BackendError, IdbBackend};
use crate::scheduling::HeadCourse;
use crate::transaction::{IdbTransaction, IdbTransactionMode};

/// What an open request (an open or a deletion) comes to when it is first in its
/// connection queue (§5.1 steps 4, 5 and 7 and the condition of step 10, §5.3
/// step 4).
#[derive(Debug)]
pub enum HeadDecision {
    /// An open at the version that the database has (§5.1 step 11).
    Opened(IdbDatabaseHandle),
    /// A deletion of a database that does not exist (§5.3 step 4).
    NoDatabase,
    /// An open that upgrades the database: [`begin_upgrade`], then the
    /// `upgradeneeded` callback, then the commit of that transaction.  The new
    /// version is the handle's.
    Upgrade {
        handle: IdbDatabaseHandle,
        old_version: u64,
    },
    /// A deletion of a database that exists, at `version`.
    Delete { version: u64 },
    /// An error, of the request or of the backend.
    Failed(BackendError),
}

impl HeadDecision {
    /// Decide an open, writing nothing: on `Upgrade` the database is neither
    /// created nor re-versioned yet, which [`begin_upgrade`] does.
    ///
    /// - If `version` is `None`, opens at the current version (or 1 if new).
    /// - If `version` is `Some(0)`, fails with `DataError`.
    /// - If `version` is lower than the current one, fails with `VersionError`.
    #[must_use]
    pub fn for_open(backend: &IdbBackend, db_name: &str, version: Option<u64>) -> Self {
        // Spec: version 0 is not allowed
        if version == Some(0) {
            return Self::Failed(BackendError::DataError("version must not be 0".into()));
        }

        let current = match database_version(backend, db_name) {
            Ok(current) => current,
            Err(e) => return Self::Failed(e),
        };
        let requested = version.unwrap_or_else(|| current.unwrap_or(1));
        // A database that does not exist has version 0 (step 6).
        let old_version = current.unwrap_or(0);
        let handle = IdbDatabaseHandle {
            db_name: db_name.to_owned(),
            version: requested,
        };

        match old_version.cmp(&requested) {
            std::cmp::Ordering::Greater => Self::Failed(BackendError::VersionError(format!(
                "requested version {requested} < current version {old_version}"
            ))),
            std::cmp::Ordering::Less => Self::Upgrade {
                handle,
                old_version,
            },
            std::cmp::Ordering::Equal => Self::Opened(handle),
        }
    }

    /// Decide a deletion, writing nothing.
    #[must_use]
    pub fn for_deletion(backend: &IdbBackend, db_name: &str) -> Self {
        match database_version(backend, db_name) {
            Ok(Some(version)) => Self::Delete { version },
            Ok(None) => Self::NoDatabase,
            Err(e) => Self::Failed(e),
        }
    }

    /// How the request goes on.
    #[must_use]
    pub fn course(&self) -> HeadCourse {
        match self {
            Self::Opened(_) | Self::NoDatabase | Self::Failed(_) => HeadCourse::Result,
            Self::Upgrade { .. } => HeadCourse::Upgrade,
            Self::Delete { .. } => HeadCourse::Delete,
        }
    }

    /// The old and the new version for the `versionchange` and `blocked` events
    /// of a request that changes the database.
    #[must_use]
    pub fn versions(&self) -> Option<(u64, Option<u64>)> {
        match self {
            Self::Upgrade {
                handle,
                old_version,
            } => Some((*old_version, Some(handle.version()))),
            Self::Delete { version } => Some((*version, None)),
            Self::Opened(_) | Self::NoDatabase | Self::Failed(_) => None,
        }
    }
}

/// A handle to an opened `IndexedDB` database.
#[derive(Debug, Clone)]
pub struct IdbDatabaseHandle {
    db_name: String,
    version: u64,
}

impl IdbDatabaseHandle {
    /// Returns the database name.
    pub fn name(&self) -> &str {
        &self.db_name
    }

    /// Returns the current version.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// List object store names for this database.
    pub fn object_store_names(&self, backend: &IdbBackend) -> Result<Vec<String>, BackendError> {
        backend.list_store_names(&self.db_name)
    }
}

/// The stage at which [`begin_upgrade`] failed.  No transaction is left open.
#[derive(Debug)]
pub enum BeginUpgradeError {
    /// Creating the database failed: nothing was written.
    Create(BackendError),
    /// `BEGIN` failed: a database created for this upgrade stays, at version 0.
    Begin(BackendError),
    /// Writing the version failed: the transaction was rolled back.
    WriteVersion(BackendError),
}

impl From<BeginUpgradeError> for BackendError {
    fn from(e: BeginUpgradeError) -> Self {
        match e {
            BeginUpgradeError::Create(e)
            | BeginUpgradeError::Begin(e)
            | BeginUpgradeError::WriteVersion(e) => e,
        }
    }
}

/// Start the upgrade of [`HeadDecision::Upgrade`]: create the database if it
/// does not exist, begin the upgrade transaction and write the new version in
/// it.
///
/// Creation precedes `BEGIN` because it is not part of the upgrade transaction
/// (§5.1 step 6), while the version change is (§5.7 step 8): an abort restores
/// the old version and leaves a new database at version 0.  The caller must
/// hold the backend, since creation writes before the transaction exists.
pub fn begin_upgrade(
    backend: &IdbBackend,
    handle: &IdbDatabaseHandle,
) -> Result<IdbTransaction, BeginUpgradeError> {
    let name = handle.name();
    if database_version(backend, name)
        .map_err(BeginUpgradeError::Create)?
        .is_none()
    {
        backend
            .set_version(name, 0)
            .map_err(BeginUpgradeError::Create)?;
    }
    let mut txn = IdbTransaction::begin(
        backend.conn(),
        name,
        Vec::new(),
        IdbTransactionMode::VersionChange,
    )
    .map_err(BeginUpgradeError::Begin)?;
    if let Err(e) = backend.set_version(name, handle.version()) {
        // The write error is the one to report, whatever the rollback says.
        let _ = txn.abort(backend.conn());
        return Err(BeginUpgradeError::WriteVersion(e));
    }
    Ok(txn)
}

/// The version of a database, or `None` if it does not exist.  A database
/// whose first upgrade was aborted exists at version 0.
pub fn database_version(backend: &IdbBackend, db_name: &str) -> Result<Option<u64>, BackendError> {
    backend.get_version(db_name)
}

/// Delete a database (§5.3 steps 10–12): returns the version it had, or `None`
/// if there is no such database.  The caller must hold the backend.
pub fn delete_step(backend: &IdbBackend, db_name: &str) -> Result<Option<u64>, BackendError> {
    let version = database_version(backend, db_name)?;
    if version.is_some() {
        backend.delete_database(db_name)?;
    }
    Ok(version)
}

/// The result of `databases()`: name and version of each database of this
/// origin, leaving out those at version 0 (§4.3 databases() step 4.3.1).
pub fn list_databases(backend: &IdbBackend) -> Result<Vec<(String, u64)>, BackendError> {
    let names = backend.list_database_names()?;
    let mut result = Vec::with_capacity(names.len());
    for name in names {
        let version = backend.get_version(&name)?.unwrap_or(0);
        if version != 0 {
            result.push((name, version));
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem_backend() -> IdbBackend {
        IdbBackend::open_in_memory().unwrap()
    }

    /// A backend where database `mydb` is at `version`, or does not exist.
    fn backend_at(version: Option<u64>) -> IdbBackend {
        let b = mem_backend();
        if let Some(version) = version {
            b.set_version("mydb", version).unwrap();
        }
        b
    }

    fn describe(decision: &HeadDecision) -> String {
        match decision {
            HeadDecision::Opened(handle) => format!("open {} {}", handle.name(), handle.version()),
            HeadDecision::NoDatabase => "no database".to_owned(),
            HeadDecision::Upgrade {
                handle,
                old_version,
            } => format!(
                "upgrade {} {old_version}>{}",
                handle.name(),
                handle.version()
            ),
            HeadDecision::Delete { version } => format!("delete {version}"),
            HeadDecision::Failed(BackendError::VersionError(_)) => "VersionError".to_owned(),
            HeadDecision::Failed(BackendError::DataError(_)) => "DataError".to_owned(),
            HeadDecision::Failed(e) => format!("{e:?}"),
        }
    }

    #[test]
    fn an_open_is_decided_by_the_two_versions() {
        use HeadCourse::{Result, Upgrade};
        for (current, requested, expected, course, versions) in [
            (None, None, "upgrade mydb 0>1", Upgrade, Some((0, Some(1)))),
            (
                None,
                Some(3),
                "upgrade mydb 0>3",
                Upgrade,
                Some((0, Some(3))),
            ),
            // Version 0: what an aborted first upgrade leaves.
            (Some(0), None, "open mydb 0", Result, None),
            (
                Some(0),
                Some(1),
                "upgrade mydb 0>1",
                Upgrade,
                Some((0, Some(1))),
            ),
            (Some(3), None, "open mydb 3", Result, None),
            (Some(3), Some(3), "open mydb 3", Result, None),
            (Some(3), Some(2), "VersionError", Result, None),
            (
                Some(3),
                Some(5),
                "upgrade mydb 3>5",
                Upgrade,
                Some((3, Some(5))),
            ),
            (None, Some(0), "DataError", Result, None),
            (Some(3), Some(0), "DataError", Result, None),
        ] {
            let b = backend_at(current);
            let decision = HeadDecision::for_open(&b, "mydb", requested);
            let case = format!("{current:?} {requested:?}");
            assert_eq!(describe(&decision), expected, "{case}");
            assert_eq!(decision.course(), course, "{case}");
            assert_eq!(decision.versions(), versions, "{case}");
            let after = database_version(&b, "mydb").unwrap();
            assert_eq!(after, current, "written: {case}");
        }
    }

    #[test]
    fn a_deletion_is_decided_by_whether_the_database_exists() {
        use HeadCourse::{Delete, Result};
        for (current, expected, course, versions) in [
            (None, "no database", Result, None),
            (Some(0), "delete 0", Delete, Some((0, None))),
            (Some(3), "delete 3", Delete, Some((3, None))),
        ] {
            let b = backend_at(current);
            let decision = HeadDecision::for_deletion(&b, "mydb");
            assert_eq!(describe(&decision), expected);
            assert_eq!(decision.course(), course, "{current:?}");
            assert_eq!(decision.versions(), versions, "{current:?}");
            let after = database_version(&b, "mydb").unwrap();
            assert_eq!(after, current, "written");
        }
    }

    #[test]
    fn a_backend_failure_is_the_result_of_either() {
        let b = backend_at(Some(3));
        b.conn().execute_batch("DROP TABLE _idb_meta").unwrap();
        for decision in [
            HeadDecision::for_open(&b, "mydb", Some(5)),
            HeadDecision::for_deletion(&b, "mydb"),
        ] {
            assert!(matches!(decision, HeadDecision::Failed(_)), "{decision:?}");
            assert_eq!(decision.course(), HeadCourse::Result);
            assert_eq!(decision.versions(), None);
        }
    }

    #[test]
    fn delete_existing_database() {
        let b = mem_backend();
        b.set_version("mydb", 3).unwrap();
        b.create_object_store("mydb", "store1", None, false)
            .unwrap();

        let old_ver = delete_step(&b, "mydb").unwrap();
        assert_eq!(old_ver, Some(3));
        assert_eq!(b.get_version("mydb").unwrap(), None);
    }

    #[test]
    fn delete_nonexistent_database() {
        let b = mem_backend();
        let old_ver = delete_step(&b, "nope").unwrap();
        assert_eq!(old_ver, None);
    }

    #[test]
    fn list_databases_returns_all() {
        let b = mem_backend();
        b.set_version("alpha", 1).unwrap();
        b.set_version("beta", 3).unwrap();

        let mut dbs = list_databases(&b).unwrap();
        dbs.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(dbs, vec![("alpha".into(), 1), ("beta".into(), 3)]);
    }

    #[test]
    fn list_databases_skips_version_zero() {
        let b = mem_backend();
        b.set_version("aborted", 0).unwrap();
        b.set_version("kept", 1).unwrap();
        assert_eq!(list_databases(&b).unwrap(), vec![("kept".into(), 1)]);
    }

    fn upgrade_handle(b: &IdbBackend, name: &str, version: u64) -> IdbDatabaseHandle {
        match HeadDecision::for_open(b, name, Some(version)) {
            HeadDecision::Upgrade { handle, .. } => handle,
            other => panic!("expected Upgrade, got {other:?}"),
        }
    }

    #[test]
    fn database_version_tells_absent_from_zero() {
        let b = mem_backend();
        assert_eq!(database_version(&b, "mydb").unwrap(), None);
        b.set_version("mydb", 0).unwrap();
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(0));
    }

    #[test]
    fn delete_step_returns_the_version_it_removed() {
        let b = mem_backend();
        // Version 0: what an aborted first upgrade leaves, a database all the same.
        for version in [4, 0] {
            b.set_version("mydb", version).unwrap();
            assert_eq!(delete_step(&b, "mydb").unwrap(), Some(version));
            assert_eq!(database_version(&b, "mydb").unwrap(), None);
            assert_eq!(delete_step(&b, "mydb").unwrap(), None);
        }
    }

    #[test]
    fn delete_step_reports_a_failed_delete() {
        let b = mem_backend();
        b.set_version("mydb", 4).unwrap();
        b.conn()
            .execute_batch(
                "CREATE TEMP TRIGGER deny BEFORE DELETE ON _idb_meta
                 BEGIN SELECT RAISE(ABORT, 'denied'); END",
            )
            .unwrap();
        assert!(delete_step(&b, "mydb").is_err());
    }

    /// §5.7 step 8: the version change is part of the upgrade transaction.
    #[test]
    fn begin_upgrade_rollback_restores_the_version() {
        let b = mem_backend();
        b.set_version("mydb", 2).unwrap();
        let mut txn = begin_upgrade(&b, &upgrade_handle(&b, "mydb", 5)).unwrap();
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(5));
        txn.abort(b.conn()).unwrap();
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(2));
    }

    /// §5.1 step 6, §5.8 step 3: an abort leaves a new database at version 0.
    #[test]
    fn begin_upgrade_creates_a_new_database_outside_the_transaction() {
        let b = mem_backend();
        let mut txn = begin_upgrade(&b, &upgrade_handle(&b, "mydb", 1)).unwrap();
        txn.abort(b.conn()).unwrap();
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(0));
    }

    #[test]
    fn begin_upgrade_create_failure_writes_nothing() {
        let b = mem_backend();
        b.conn()
            .execute_batch(
                "CREATE TEMP TRIGGER deny BEFORE INSERT ON _idb_meta
                 BEGIN SELECT RAISE(ABORT, 'denied'); END",
            )
            .unwrap();
        let err = begin_upgrade(&b, &upgrade_handle(&b, "mydb", 1));
        assert!(matches!(err, Err(BeginUpgradeError::Create(_))));
        assert!(b.conn().is_autocommit());
        assert_eq!(database_version(&b, "mydb").unwrap(), None);
    }

    #[test]
    fn begin_upgrade_begin_failure_leaves_the_created_database() {
        let b = mem_backend();
        let handle = upgrade_handle(&b, "mydb", 1);
        b.conn().execute_batch("BEGIN").unwrap();
        let err = begin_upgrade(&b, &handle);
        assert!(matches!(err, Err(BeginUpgradeError::Begin(_))));
        b.conn().execute_batch("COMMIT").unwrap();
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(0));
    }

    #[test]
    fn begin_upgrade_version_write_failure_rolls_back() {
        let b = mem_backend();
        b.conn()
            .execute_batch(
                "CREATE TEMP TRIGGER deny BEFORE UPDATE ON _idb_meta
                 BEGIN SELECT RAISE(ABORT, 'denied'); END",
            )
            .unwrap();
        let err = begin_upgrade(&b, &upgrade_handle(&b, "mydb", 1));
        assert!(matches!(err, Err(BeginUpgradeError::WriteVersion(_))));
        assert!(
            b.conn().is_autocommit(),
            "the transaction must not stay open"
        );
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(0));
    }

    #[test]
    fn handle_object_store_names() {
        let b = mem_backend();
        b.set_version("mydb", 1).unwrap();
        b.create_object_store("mydb", "users", None, false).unwrap();
        b.create_object_store("mydb", "posts", None, false).unwrap();

        let handle = IdbDatabaseHandle {
            db_name: "mydb".into(),
            version: 1,
        };
        let names = handle.object_store_names(&b).unwrap();
        assert_eq!(names, vec!["posts", "users"]);
    }
}
