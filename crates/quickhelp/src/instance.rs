//! Single-instance advisory lock.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

/// Outcome of attempting to acquire the single-instance lock.
pub enum InstanceLock {
    /// Lock acquired; keep the file handle alive for the process lifetime.
    Acquired(File),
    /// Another live process holds the lock.
    AlreadyRunning,
    /// The lock file could not be created or locked for a non-contention reason.
    /// The app should continue without single-instance enforcement.
    Unavailable,
}

/// Tries to acquire an exclusive, non-blocking lock on `path`.
///
/// If the lock is held by another process, returns [`InstanceLock::AlreadyRunning`].
/// If the lock file cannot be created or locked due to permissions or other I/O
/// errors, returns [`InstanceLock::Unavailable`] so the app can still start.
pub fn acquire(path: &Path) -> InstanceLock {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && std::fs::create_dir_all(parent).is_err() {
            return InstanceLock::Unavailable;
        }
    }

    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
    {
        Ok(file) => file,
        Err(_err) => return InstanceLock::Unavailable,
    };

    match fs4::FileExt::try_lock(&file) {
        Ok(()) => InstanceLock::Acquired(file),
        Err(fs4::TryLockError::WouldBlock) => InstanceLock::AlreadyRunning,
        Err(_err) => InstanceLock::Unavailable,
    }
}

/// Resolves the lock file path, honoring `QUICK_HELP_LOCK`.
///
/// Relative env values are resolved against `cwd`. An empty env value is ignored.
pub fn lock_path(env_lock: Option<&str>, cwd: &Path) -> PathBuf {
    if let Some(value) = env_lock {
        if !value.trim().is_empty() {
            let path = PathBuf::from(value);
            return if path.is_absolute() {
                path
            } else {
                cwd.join(path)
            };
        }
    }
    std::env::temp_dir().join("quick-help-center.lock")
}
