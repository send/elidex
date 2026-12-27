//! A browser profile has one root, shared by all its storage backends.

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Keep temporary profiles alive while a content thread still holds a backend.
#[derive(Clone, Debug)]
pub struct ProfileRoot(Root);

#[derive(Clone, Debug)]
enum Root {
    Persistent(PathBuf),
    Temporary(Arc<tempfile::TempDir>),
}

impl ProfileRoot {
    /// Resolve the platform directory once when starting a browser.
    ///
    /// # Errors
    /// Returns the filesystem error if even a temporary directory cannot be created.
    pub fn resolve() -> std::io::Result<Self> {
        Self::from_data_dir(dirs::data_dir())
    }

    fn from_data_dir(data_dir: Option<PathBuf>) -> std::io::Result<Self> {
        if let Some(dir) = data_dir {
            return Ok(dir.join("elidex").into());
        }
        let profile = Self::temporary()?;
        tracing::warn!("No platform data directory. This profile will not persist after exit.");
        Ok(profile)
    }

    /// Create an isolated profile removed on a best-effort basis at last drop.
    ///
    /// # Errors
    /// Returns the filesystem error if creating the profile fails.
    pub fn temporary() -> std::io::Result<Self> {
        let mut builder = tempfile::Builder::new();
        builder.prefix("elidex-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(std::fs::Permissions::from_mode(0o700));
        }
        builder
            .tempdir()
            .map(|dir| Self(Root::Temporary(Arc::new(dir))))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        match &self.0 {
            Root::Persistent(path) => path,
            Root::Temporary(dir) => dir.path(),
        }
    }
}

impl From<PathBuf> for ProfileRoot {
    fn from(path: PathBuf) -> Self {
        Self(Root::Persistent(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn temporary_profile_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = ProfileRoot::temporary().unwrap();
        assert_eq!(
            root.path().metadata().unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn persistent_profile_survives_shutdown() {
        let data = tempfile::tempdir().unwrap();
        let root = ProfileRoot::from_data_dir(Some(data.path().to_owned())).unwrap();
        let path = data.path().join("elidex");
        assert_eq!(root.path(), path);
        std::fs::create_dir(&path).unwrap();
        drop(root);
        assert!(path.is_dir());
    }

    #[test]
    fn missing_data_directory_gives_each_launch_its_own_profile() {
        let first = ProfileRoot::from_data_dir(None).unwrap();
        let second = ProfileRoot::from_data_dir(None).unwrap();
        let path = first.path().to_owned();
        assert_ne!(path, second.path());
        assert!(path.is_dir());
        drop(first);
        assert!(!path.exists());
        assert!(second.path().is_dir());
    }
}
