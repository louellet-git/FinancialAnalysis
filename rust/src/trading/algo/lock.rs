//! S3 (item 5 of the brief; Quality and Risk, 2026-12-01): one order process at a time on one machine. Each order process (`fa algo run --send`,
//! `fa algo close --send`) holds an exclusive lock on the file `data/processed/algo/order.lock` (`flock` on Unix, `LockFileEx` on Windows, through
//! `std::fs::File::try_lock`) while it runs. A second process waits at most `LOCK_WAIT_SECS`, then refuses with the reason; it never skips the
//! lock. Across cloud containers (no shared disk) the bound is the sleeve's own cash (`Facts::sleeve_cash`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest wait for the lock of a second order process (seconds).
pub const LOCK_WAIT_SECS: u64 = 60;

/// The lock file of the order processes of a repo checkout (git ignores `data/`).
pub fn lock_path(repo: &Path) -> PathBuf {
    repo.join("data/processed/algo/order.lock")
}

/// The held lock: it is released when this value is dropped (also at a panic or an error exit; the OS releases it when the process ends).
#[derive(Debug)]
pub struct OrderLock {
    _file: std::fs::File,
    pub path: PathBuf,
}

/// Take the lock, waiting at most `wait`. A file that cannot be made or locked for another reason is an error (fail closed).
pub fn acquire(path: &Path, wait: Duration) -> Result<OrderLock, String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("the order lock {}: {e}", path.display()))?;
    }
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path).map_err(|e| format!("the order lock {}: {e}", path.display()))?;
    let end = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(OrderLock { _file: file, path: path.to_path_buf() }),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < end => std::thread::sleep(Duration::from_millis(100)),
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(format!("another order process on this machine holds the lock {} after {} s: refused (the lock is never skipped); wait for it to end, then start again", path.display(), wait.as_secs()))
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(format!("the order lock {}: {e} (fail closed)", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_order_process_waits_for_the_lock_then_refuses_and_never_skips() {
        let dir = std::env::temp_dir().join(format!("fa-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("order.lock");
        assert_eq!(lock_path(Path::new("/r")), Path::new("/r/data/processed/algo/order.lock"));
        // Two processes start together (two threads with two handles of the same file: flock locks each open file).
        let first = acquire(&path, Duration::from_secs(1)).unwrap();
        let p2 = path.clone();
        let second = std::thread::spawn(move || acquire(&p2, Duration::from_millis(300)));
        let e = second.join().unwrap().unwrap_err();
        assert!(e.contains("refused") && e.contains("never skipped"), "{e}");
        // A second process that waits long enough gets the lock when the first ends.
        let p3 = path.clone();
        let waiting = std::thread::spawn(move || acquire(&p3, Duration::from_secs(5)).map(|_| Instant::now()));
        std::thread::sleep(Duration::from_millis(400));
        let released = Instant::now();
        drop(first);
        let got = waiting.join().unwrap().unwrap();
        assert!(got >= released, "the second took the lock only after the first released it");
        assert_eq!(LOCK_WAIT_SECS, 60);
    }
}
