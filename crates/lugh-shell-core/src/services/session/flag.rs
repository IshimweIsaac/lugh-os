//! The `locked` flag: where the locked state survives a shell restart.

use std::fmt;
use std::path::PathBuf;

/// Where the locked state survives a shell restart.
pub(super) trait FlagStore: Send + Sync + fmt::Debug {
    fn exists(&self) -> bool;
    fn set(&self) -> std::io::Result<()>;
    fn clear(&self) -> std::io::Result<()>;
}

/// `$XDG_RUNTIME_DIR/lugh/locked`.
#[derive(Debug)]
pub(super) struct FileFlag {
    pub(super) path: Option<PathBuf>,
}

impl FileFlag {
    pub(super) fn from_env(uid: u32) -> Self {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|d| d.is_absolute())
            .or_else(|| Some(PathBuf::from(format!("/run/user/{uid}"))).filter(|d| d.is_dir()));
        if dir.is_none() {
            tracing::warn!("no XDG_RUNTIME_DIR: the lock will not survive a shell restart");
        }
        Self {
            path: dir.map(|d| d.join("lugh").join("locked")),
        }
    }
}

impl FlagStore for FileFlag {
    fn exists(&self) -> bool {
        self.path
            .as_ref()
            .is_some_and(|p| p.symlink_metadata().is_ok())
    }

    fn set(&self) -> std::io::Result<()> {
        use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)?;
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map(drop)
    }

    fn clear(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}
