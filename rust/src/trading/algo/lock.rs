//! S3 (item 5 of the brief; Quality and Risk, 2026-12-01): one order process at a time for each sleeve on one machine. Each order process
//! (`fa algo run --send`, `fa algo close --send`) holds an exclusive lock on the file `data/processed/algo/order-<sleeve>.lock` (`flock` on Unix,
//! `LockFileEx` on Windows, through `std::fs::File::try_lock`) while it runs. A second process of the same sleeve waits at most `LOCK_WAIT_SECS`,
//! then refuses with the reason; it never skips the lock. Two different sleeves run at the same time (one lock file for each sleeve, Quality,
//! 2026-12-02): on one host the three sleeves then send at most 3 x 60 = 180 requests a minute, under the 200 of the account.
//! The sleeve comes from the code (the instrument of the admitted task, or the dcf sleeve), never from a free command-line value:
//! `lock_path` refuses a name that is not in `KNOWN_SLEEVES`.
//! Across cloud containers (no shared disk) the bound is the sleeve's own cash (`Facts::sleeve_cash`).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The longest wait for the lock of a second order process (seconds).
pub const LOCK_WAIT_SECS: u64 = 60;

/// The lock file of the order processes of one sleeve of a repo checkout (git ignores `data/`). A sleeve that is not a known sleeve is refused.
pub fn lock_path(repo: &Path, sleeve: &str) -> Result<PathBuf, String> {
    if !super::paper::KNOWN_SLEEVES.contains(&sleeve) {
        return Err(format!("the order lock: the sleeve {sleeve} is not a known sleeve ({}): refused", super::paper::KNOWN_SLEEVES.join(", ")));
    }
    Ok(repo.join(format!("data/processed/algo/order-{sleeve}.lock")))
}

/// Take the lock of the sleeve, waiting at most `LOCK_WAIT_SECS`.
pub fn acquire_sleeve(repo: &Path, sleeve: &str) -> Result<OrderLock, String> {
    acquire(&lock_path(repo, sleeve)?, Duration::from_secs(LOCK_WAIT_SECS))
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
                return Err(format!("another order process of this sleeve on this machine holds the lock {} after {} s: refused (the lock is never skipped); wait for it to end, then start again", path.display(), wait.as_secs()))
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
        let path = dir.join("order-spy-a.lock");
        assert_eq!(lock_path(Path::new("/r"), "spy-a").unwrap(), Path::new("/r/data/processed/algo/order-spy-a.lock"));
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

    #[test]
    fn two_sleeves_hold_their_locks_at_the_same_time_and_a_free_name_is_refused() {
        let repo = std::env::temp_dir().join(format!("fa-lock-sleeves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        let stock = acquire_sleeve(&repo, "spy-a").unwrap();
        // The other sleeves take their own locks at once while the stock sleeve holds its lock.
        let option = acquire(&lock_path(&repo, "spy-opt-b").unwrap(), Duration::from_millis(200)).unwrap();
        let dcf = acquire(&lock_path(&repo, "dcf-stocks").unwrap(), Duration::from_millis(200)).unwrap();
        assert_ne!(stock.path, option.path);
        assert_ne!(option.path, dcf.path);
        // A second process of the same sleeve waits, then refuses.
        let e = acquire(&lock_path(&repo, "spy-a").unwrap(), Duration::from_millis(200)).unwrap_err();
        assert!(e.contains("refused") && e.contains("never skipped"), "{e}");
        // A name that is not a sleeve of the code is refused before any file is made.
        for bad in ["", "spy", "../x", "spy-a/../x"] {
            assert!(lock_path(&repo, bad).unwrap_err().contains("not a known sleeve"), "{bad}");
        }
        // Three sleeves at 60 requests a minute each stay under the 200 of the account.
        assert!(super::super::paper::KNOWN_SLEEVES.len() as u32 * 60 <= 200);
        drop((stock, option, dcf));
        let _ = std::fs::remove_dir_all(&repo);
    }
}
