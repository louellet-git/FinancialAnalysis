//! The blind years of version 6 and their guard. Moved unchanged from `walkforward.rs` (RF stage 2b), so that the score
//! commands that call the guard do not reach the walk-forward code; `walkforward.rs` re-exports these names.

use super::DcfError;

/// The blind start years of version 6 (design 3b; the table of a start year Y is the cut Y - 1, so the table cuts 2011 to 2014 feed them).
/// A scored base year or start year in this range is blind. The ONE definition for `blind_cut`, `guard_scored_years` and the version 6 harness.
pub const BLIND_YEARS: std::ops::RangeInclusive<i32> = 2012..=2015;

/// The blind years inside the scored range `[lo, hi]` (a bound that is `None` is open).
pub fn blind_years_in(lo: Option<i32>, hi: Option<i32>) -> Vec<i32> {
    BLIND_YEARS.filter(|y| lo.is_none_or(|l| *y >= l) && hi.is_none_or(|h| *y <= h)).collect()
}

/// The shared guard of the blind years: a command that scores base years from `lo` to `hi` is refused when the range holds a blind year.
/// It runs before any store read.
pub fn guard_scored_years(command: &str, lo: Option<i32>, hi: Option<i32>) -> Result<(), DcfError> {
    let hit = blind_years_in(lo, hi);
    if hit.is_empty() {
        return Ok(());
    }
    Err(DcfError(format!(
        "{command}: the scored base years {}..{} hold the blind years {hit:?} (the blind start years of version 6 are {}..={}): refused before any read. Use `fa dcf walkforward --version6 --counts-only` for counts.",
        lo.map_or("open".to_string(), |y| y.to_string()),
        hi.map_or("open".to_string(), |y| y.to_string()),
        BLIND_YEARS.start(),
        BLIND_YEARS.end()
    )))
}
