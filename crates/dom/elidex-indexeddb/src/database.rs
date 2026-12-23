//! `IndexedDB` database open/delete/upgrade protocol.
//!
//! Implements the W3C `IndexedDB` 3.0 §2.4 open/upgrade algorithm:
//! - DB not found → create + `upgradeneeded`
//! - version > current → `upgradeneeded` (versionchange transaction)
//! - version < current → `VersionError`
//! - version == current → success

use crate::backend::{BackendError, IdbBackend};
use crate::transaction::{IdbTransaction, IdbTransactionMode};

/// Result of [`decide_open`] and `open_database`.
#[derive(Debug)]
pub enum IdbOpenResult {
    /// Database opened successfully at the requested version.
    Success(IdbDatabaseHandle),
    /// An upgrade is needed. The caller must run the `upgradeneeded` callback
    /// inside a versionchange transaction, then call `finish_upgrade()`.
    UpgradeNeeded {
        handle: IdbDatabaseHandle,
        old_version: u64,
        new_version: u64,
    },
}

/// A handle to an opened `IndexedDB` database.
#[derive(Debug)]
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

/// Decide what an open request comes to, writing nothing (§5.1 steps 4, 5, 7
/// and the condition of step 10).
///
/// - If `version` is `None`, opens at the current version (or 1 if new).
/// - If `version` is `Some(0)`, returns `DataError`.
/// - If `version` is `Some(v)` where `v < current`, returns `VersionError`.
///
/// On `UpgradeNeeded` the database is neither created nor re-versioned yet:
/// that is [`begin_upgrade`].
pub fn decide_open(
    backend: &IdbBackend,
    db_name: &str,
    version: Option<u64>,
) -> Result<IdbOpenResult, BackendError> {
    // Spec: version 0 is not allowed
    if version == Some(0) {
        return Err(BackendError::DataError("version must not be 0".into()));
    }

    let current = database_version(backend, db_name)?;
    let requested = version.unwrap_or_else(|| current.unwrap_or(1));
    // A database that does not exist has version 0 (step 6).
    let old_version = current.unwrap_or(0);
    let handle = IdbDatabaseHandle {
        db_name: db_name.to_owned(),
        version: requested,
    };

    match old_version.cmp(&requested) {
        std::cmp::Ordering::Greater => Err(BackendError::VersionError(format!(
            "requested version {requested} < current version {old_version}"
        ))),
        std::cmp::Ordering::Less => Ok(IdbOpenResult::UpgradeNeeded {
            handle,
            old_version,
            new_version: requested,
        }),
        std::cmp::Ordering::Equal => Ok(IdbOpenResult::Success(handle)),
    }
}

/// [`decide_open`] that also writes the new version, outside any transaction.
pub fn open_database(
    backend: &IdbBackend,
    db_name: &str,
    version: Option<u64>,
) -> Result<IdbOpenResult, BackendError> {
    let result = decide_open(backend, db_name, version)?;
    if let IdbOpenResult::UpgradeNeeded { new_version, .. } = result {
        backend.set_version(db_name, new_version)?;
    }
    Ok(result)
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

/// Start the upgrade that [`decide_open`] asked for: create the database if it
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

/// Delete a database (§5.3 steps 10–12): returns the version it had, 0 if it
/// did not exist.  The caller must hold the backend.
pub fn delete_step(backend: &IdbBackend, db_name: &str) -> Result<u64, BackendError> {
    let version = database_version(backend, db_name)?.unwrap_or(0);
    backend.delete_database(db_name)?;
    Ok(version)
}

/// Delete a database entirely: [`delete_step`] under the name the host calls.
pub fn delete_database(backend: &IdbBackend, db_name: &str) -> Result<u64, BackendError> {
    delete_step(backend, db_name)
}

/// Finish an upgrade by committing the version. Called after the `upgradeneeded`
/// callback completes successfully. If the upgrade was aborted, call
/// `abort_upgrade` instead.
pub fn finish_upgrade(
    backend: &IdbBackend,
    handle: &IdbDatabaseHandle,
) -> Result<(), BackendError> {
    // Version was already set in open_database. This is a confirmation point
    // that the upgrade transaction committed successfully.
    // In the full implementation, this is where we'd verify the transaction state.
    let _ = backend.get_version(&handle.db_name)?;
    Ok(())
}

/// Abort an upgrade — revert to the old version.
pub fn abort_upgrade(
    backend: &IdbBackend,
    handle: &IdbDatabaseHandle,
    old_version: u64,
) -> Result<(), BackendError> {
    if old_version == 0 {
        // Database was newly created — delete it entirely
        backend.delete_database(&handle.db_name)?;
    } else {
        backend.set_version(&handle.db_name, old_version)?;
    }
    Ok(())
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

    #[test]
    fn open_new_database_triggers_upgrade() {
        let b = mem_backend();
        let result = open_database(&b, "mydb", Some(1)).unwrap();
        match result {
            IdbOpenResult::UpgradeNeeded {
                handle,
                old_version,
                new_version,
            } => {
                assert_eq!(handle.name(), "mydb");
                assert_eq!(handle.version(), 1);
                assert_eq!(old_version, 0);
                assert_eq!(new_version, 1);
            }
            IdbOpenResult::Success(_) => panic!("expected UpgradeNeeded"),
        }
    }

    #[test]
    fn open_new_database_default_version() {
        let b = mem_backend();
        let result = open_database(&b, "mydb", None).unwrap();
        match result {
            IdbOpenResult::UpgradeNeeded { new_version, .. } => {
                assert_eq!(new_version, 1);
            }
            IdbOpenResult::Success(_) => panic!("expected UpgradeNeeded"),
        }
    }

    #[test]
    fn open_existing_same_version() {
        let b = mem_backend();
        b.set_version("mydb", 3).unwrap();
        let result = open_database(&b, "mydb", Some(3)).unwrap();
        match result {
            IdbOpenResult::Success(handle) => {
                assert_eq!(handle.version(), 3);
            }
            IdbOpenResult::UpgradeNeeded { .. } => panic!("expected Success"),
        }
    }

    #[test]
    fn open_existing_no_version_returns_current() {
        let b = mem_backend();
        b.set_version("mydb", 5).unwrap();
        let result = open_database(&b, "mydb", None).unwrap();
        match result {
            IdbOpenResult::Success(handle) => {
                assert_eq!(handle.version(), 5);
            }
            IdbOpenResult::UpgradeNeeded { .. } => panic!("expected Success"),
        }
    }

    #[test]
    fn open_existing_higher_version_triggers_upgrade() {
        let b = mem_backend();
        b.set_version("mydb", 2).unwrap();
        let result = open_database(&b, "mydb", Some(5)).unwrap();
        match result {
            IdbOpenResult::UpgradeNeeded {
                old_version,
                new_version,
                ..
            } => {
                assert_eq!(old_version, 2);
                assert_eq!(new_version, 5);
            }
            IdbOpenResult::Success(_) => panic!("expected UpgradeNeeded"),
        }
    }

    #[test]
    fn open_existing_lower_version_is_error() {
        let b = mem_backend();
        b.set_version("mydb", 5).unwrap();
        let err = open_database(&b, "mydb", Some(3));
        assert!(matches!(err, Err(BackendError::VersionError(_))));
    }

    #[test]
    fn open_version_zero_is_error() {
        let b = mem_backend();
        let err = open_database(&b, "mydb", Some(0));
        assert!(matches!(err, Err(BackendError::DataError(_))));
    }

    #[test]
    fn delete_existing_database() {
        let b = mem_backend();
        b.set_version("mydb", 3).unwrap();
        b.create_object_store("mydb", "store1", None, false)
            .unwrap();

        let old_ver = delete_database(&b, "mydb").unwrap();
        assert_eq!(old_ver, 3);
        assert_eq!(b.get_version("mydb").unwrap(), None);
    }

    #[test]
    fn delete_nonexistent_database() {
        let b = mem_backend();
        let old_ver = delete_database(&b, "nope").unwrap();
        assert_eq!(old_ver, 0);
    }

    #[test]
    fn abort_upgrade_new_db_deletes_it() {
        let b = mem_backend();
        let result = open_database(&b, "mydb", Some(1)).unwrap();
        match result {
            IdbOpenResult::UpgradeNeeded { handle, .. } => {
                abort_upgrade(&b, &handle, 0).unwrap();
                assert_eq!(b.get_version("mydb").unwrap(), None);
            }
            IdbOpenResult::Success(_) => panic!("expected UpgradeNeeded"),
        }
    }

    #[test]
    fn abort_upgrade_existing_db_reverts_version() {
        let b = mem_backend();
        b.set_version("mydb", 2).unwrap();
        let result = open_database(&b, "mydb", Some(5)).unwrap();
        match result {
            IdbOpenResult::UpgradeNeeded { handle, .. } => {
                abort_upgrade(&b, &handle, 2).unwrap();
                assert_eq!(b.get_version("mydb").unwrap(), Some(2));
            }
            IdbOpenResult::Success(_) => panic!("expected UpgradeNeeded"),
        }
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
        match decide_open(b, name, Some(version)).unwrap() {
            IdbOpenResult::UpgradeNeeded { handle, .. } => handle,
            IdbOpenResult::Success(_) => panic!("expected UpgradeNeeded"),
        }
    }

    #[test]
    fn decide_open_writes_nothing() {
        let b = mem_backend();
        upgrade_handle(&b, "new", 3);
        assert_eq!(database_version(&b, "new").unwrap(), None);

        b.set_version("old", 2).unwrap();
        upgrade_handle(&b, "old", 3);
        assert_eq!(database_version(&b, "old").unwrap(), Some(2));
    }

    #[test]
    fn decide_open_version_zero_database_needs_no_upgrade_without_version() {
        let b = mem_backend();
        b.set_version("mydb", 0).unwrap();
        match decide_open(&b, "mydb", None).unwrap() {
            IdbOpenResult::Success(handle) => assert_eq!(handle.version(), 0),
            IdbOpenResult::UpgradeNeeded { .. } => panic!("expected Success"),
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
        b.set_version("mydb", 4).unwrap();
        assert_eq!(delete_step(&b, "mydb").unwrap(), 4);
        assert_eq!(database_version(&b, "mydb").unwrap(), None);
        assert_eq!(delete_step(&b, "mydb").unwrap(), 0);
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

    #[test]
    fn begin_upgrade_rollback_restores_the_version() {
        let b = mem_backend();
        b.set_version("mydb", 2).unwrap();
        let mut txn = begin_upgrade(&b, &upgrade_handle(&b, "mydb", 5)).unwrap();
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(5));
        txn.abort(b.conn()).unwrap();
        assert_eq!(database_version(&b, "mydb").unwrap(), Some(2));
    }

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
