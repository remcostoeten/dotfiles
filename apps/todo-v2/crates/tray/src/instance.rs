use std::collections::hash_map::DefaultHasher;
use std::fs::{File, OpenOptions};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use todo_ipc::IpcEndpoint;

/// Holds an OS-level exclusive advisory file lock (`flock` on Unix, `LockFileEx` on Windows)
/// so duplicate `todo-tray` instances never create duplicate tray icons for the same daemon.
pub struct SingleInstanceGuard {
    _file: File,
}

pub enum LockStatus {
    Acquired(SingleInstanceGuard),
    AlreadyRunning,
}

impl SingleInstanceGuard {
    pub fn try_acquire(endpoint: &IpcEndpoint) -> Result<LockStatus, std::io::Error> {
        let path = lock_path_for(endpoint);
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path)?;

        match file.try_lock() {
            Ok(()) => Ok(LockStatus::Acquired(Self { _file: file })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(LockStatus::AlreadyRunning),
            Err(std::fs::TryLockError::Error(err)) => Err(err),
        }
    }
}

fn lock_path_for(endpoint: &IpcEndpoint) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    endpoint.to_string().hash(&mut hasher);
    let hash = hasher.finish();
    std::env::temp_dir().join(format!("todo-v2-tray-{hash:016x}.lock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prevents_duplicate_tray_instances_for_same_endpoint() {
        let ep = IpcEndpoint::from_raw(format!("/tmp/todo-v2-tray-lock-test-{}", std::process::id()));
        let first = SingleInstanceGuard::try_acquire(&ep).unwrap();
        let LockStatus::Acquired(guard) = first else {
            panic!("first lock should succeed");
        };

        let second = SingleInstanceGuard::try_acquire(&ep).unwrap();
        assert!(matches!(second, LockStatus::AlreadyRunning));

        drop(guard);

        let third = SingleInstanceGuard::try_acquire(&ep).unwrap();
        assert!(matches!(third, LockStatus::Acquired(_)));
    }
}
