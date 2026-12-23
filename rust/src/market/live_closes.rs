//! `--live-closes` (ticket `T-20261222-price-source-stop`, "Design of the run-time read"): the closes after the store
//! rows, read from Alpaca at run time and kept in memory. No file is written: an Alpaca bar is never stored
//! (`docs/DATA-SOURCES.md`, "Alpaca stock closes: no stored copy").
//!
//! The option is off by default. A command that has it calls `read` one time, before its first calculation. `read` asks
//! for the tickers of the run (feed `sip`, split adjusted, from `OVERLAP_CALENDAR_DAYS` days before the last store row to
//! the day before today), compares the overlap days with the store (`join`) and gives the rows to the one reader of the
//! price files (`prices::read_cache`). Data host only, `GET` only (`alpaca::Client::stock_bars`).

use super::alpaca::{self, Alpaca, Client, Keys};
use super::price_source::{add_days, FetchError, PriceSource, Row};
use super::prices::{self, Live, PricePoint};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub const FLAG: &str = "--live-closes";
/// The source of a row of the run-time read, for the line of a command that prints one close.
pub const SOURCE_SHORT: &str = "alpaca sip, read at run time, not stored";
/// The consolidated feed. The plan of the account gives it one day late at most.
pub const FEED: &str = "sip";
/// The overlap days of the store and of the run-time read agree to this relative difference.
pub const OVERLAP_TOLERANCE: f64 = 0.005;
/// The read of a ticker starts this many calendar days before its last store row.
pub const OVERLAP_CALENDAR_DAYS: i64 = 10;
/// Fewer overlap days than this cannot show that the two series are one series.
pub const MIN_OVERLAP_DAYS: usize = 3;
/// Tickers whose last store rows are this many days apart at most go in one batch.
const BATCH_SPREAD_DAYS: i64 = 31;

/// The arguments without `--live-closes`, and whether the option was there.
pub fn take_flag(args: &[String]) -> (Vec<String>, bool) {
    let rest: Vec<String> = args.iter().filter(|a| *a != FLAG).cloned().collect();
    let on = rest.len() != args.len();
    (rest, on)
}

/// The split ratio (live close over store close) that `ratio` is, if it is one: n or 1/n for a whole n, or 3:2, 4:3, 5:4,
/// 5:2, 5:3 and the inverse of each.
fn split_ratio(ratio: f64) -> Option<f64> {
    let whole = (2..=50).chain([100]).map(f64::from);
    let parts = [(3.0, 2.0), (4.0, 3.0), (5.0, 4.0), (5.0, 2.0), (5.0, 3.0)].into_iter().map(|(a, b)| a / b);
    whole
        .chain(parts)
        .flat_map(|x| [x, 1.0 / x])
        .filter(|x| (ratio / x - 1.0).abs() <= OVERLAP_TOLERANCE)
        .min_by(|a, b| (ratio / a - 1.0).abs().total_cmp(&(ratio / b - 1.0).abs()))
}

/// The run-time rows of one ticker against its store rows. `Ok` with no row: the read has no day after the store. `Err`:
/// the two series do not agree on the overlap days, so the ticker gets no new row.
pub fn join(store: &[PricePoint], read: &[Row]) -> Result<Live, String> {
    let last = store.iter().map(|p| p.date.as_str()).max().ok_or("no store row")?;
    let from = add_days(last, -OVERLAP_CALENDAR_DAYS).ok_or_else(|| format!("bad date of the last store row '{last}'"))?;
    let good = |x: f64| x.is_finite() && x > 0.0;
    let kept: HashMap<&str, f64> = store.iter().filter(|p| p.date >= from && good(p.close)).map(|p| (p.date.as_str(), p.close)).collect();
    let ratios: Vec<f64> = read.iter().filter(|r| good(r.close)).filter_map(|r| kept.get(r.date.as_str()).map(|c| r.close / c)).collect();
    let new: Vec<PricePoint> = read
        .iter()
        .filter(|r| r.date.as_str() > last && good(r.close))
        .map(|r| PricePoint { date: r.date.clone(), open: r.open, high: r.high, low: r.low, close: r.close, volume: r.volume })
        .collect();
    if new.is_empty() {
        return Ok(Live { ratio: 1.0, rows: new });
    }
    if ratios.len() < MIN_OVERLAP_DAYS {
        return Err(format!("{} overlap day(s) with the store, {MIN_OVERLAP_DAYS} or more are needed", ratios.len()));
    }
    if ratios.iter().all(|r| (r - 1.0).abs() <= OVERLAP_TOLERANCE) {
        return Ok(Live { ratio: 1.0, rows: new });
    }
    let mut sorted = ratios.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let one = split_ratio(sorted[sorted.len() / 2]).filter(|x| ratios.iter().all(|r| (r / x - 1.0).abs() <= OVERLAP_TOLERANCE));
    match one {
        Some(ratio) => Ok(Live { ratio, rows: new }),
        None => {
            let worst = ratios.iter().map(|r| (r - 1.0).abs()).fold(0.0, f64::max);
            Err(format!("the overlap differs from the store by up to {:.2}% and not by one split ratio (for example a spin-off)", 100.0 * worst))
        }
    }
}

/// What one run-time read gave.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Summary {
    /// The tickers of the run.
    pub tickers: usize,
    /// The newest date of a close of the run (a row of the run-time read, or of the store); `None` when no ticker has a row.
    pub newest: Option<String>,
    /// The tickers that got a row from the run-time read.
    pub added: usize,
    /// The tickers with no row of the newest date: ticker, reason.
    pub missing: Vec<(String, String)>,
    /// The tickers whose store rows got a split ratio in memory.
    pub ratios: Vec<(String, f64)>,
    /// The tickers where the split table of the cache does not agree with that ratio.
    pub basis_warnings: Vec<String>,
    pub requests: usize,
}

impl Summary {
    /// The names of `missing`, joined by commas.
    pub fn missing_names(&self) -> String {
        self.missing.iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join(",")
    }

    /// The lines that a command prints: the source, the newest date, how many and which tickers do not have it.
    pub fn text(&self) -> String {
        let mut s = format!(
            "LIVE CLOSES: source Alpaca stock bars (feed {FEED}, split adjusted), read at run time, not stored ({} requests); rows added for {} of {} tickers; newest date {}; {} of {} tickers do not have it.\n",
            self.requests,
            self.added,
            self.tickers,
            self.newest.as_deref().unwrap_or("none"),
            self.missing.len(),
            self.tickers
        );
        // one line for each reason, so a list of many tickers stays readable
        let mut by_reason: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (t, why) in &self.missing {
            by_reason.entry(why).or_default().push(t);
        }
        for (why, names) in by_reason {
            s.push_str(&format!("LIVE CLOSES: without it ({why}): {}\n", names.join(", ")));
        }
        if !self.ratios.is_empty() {
            let list: Vec<String> = self.ratios.iter().map(|(t, r)| format!("{t} x {r}")).collect();
            s.push_str(&format!("LIVE CLOSES: split ratio on the store rows in memory: {}\n", list.join(", ")));
        }
        for w in &self.basis_warnings {
            s.push_str(&format!("LIVE CLOSES WARNING: {w}\n"));
        }
        s
    }
}

/// The keys, or the reason to stop.
fn need_keys(keys: Option<Keys>) -> Result<Keys, String> {
    keys.ok_or_else(|| format!("{FLAG} needs the Alpaca keys {} and {} (environment or .env): a key is missing, so the run stops before any calculation", alpaca::KEY_ID_ENV, alpaca::SECRET_ENV))
}

/// The run-time read of a command: the keys, then one batch read of `tickers`. The rows stay in memory for `prices::read_cache`.
pub fn read(repo: &Path, cache: &Path, tickers: &[String]) -> Result<Summary, String> {
    let keys = need_keys(Keys::read(repo))?;
    let source = Alpaca::new(Client::live(keys), FEED, alpaca::now_utc);
    read_from(&source, cache, tickers, &alpaca::ny_day(alpaca::now_utc()).0)
}

/// A symbol that the stock endpoint takes (`IBM`, `BRK-B`). One other symbol in a request fails the whole request.
fn us_symbol(t: &str) -> bool {
    let (root, class) = t.split_once(['-', '.']).map_or((t, None), |(a, b)| (a, Some(b)));
    let letters = |s: &str, max: usize| !s.is_empty() && s.len() <= max && s.bytes().all(|b| b.is_ascii_uppercase());
    letters(root, 6) && class.is_none_or(|c| letters(c, 2))
}

/// The bars of one batch. An HTTP 400 is a symbol that the source refuses: the batch is cut in two until that symbol is
/// alone, so that the others still get their rows. Any other error stops the run.
fn fetch_batch(source: &Alpaca, batch: &[String], from: &str, to: &str, out: &mut HashMap<String, Vec<Row>>, refused: &mut Vec<String>) -> Result<(), String> {
    match source.fetch_many(batch, Some(from), to) {
        Ok(rows) => {
            out.extend(rows);
            Ok(())
        }
        Err(FetchError::Failed(e)) if e.starts_with("HTTP 400 ") => {
            if let [one] = batch {
                refused.push(one.clone());
                return Ok(());
            }
            let (a, b) = batch.split_at(batch.len() / 2);
            fetch_batch(source, a, from, to, out, refused)?;
            fetch_batch(source, b, from, to, out, refused)
        }
        Err(e) => Err(format!("{FLAG}: the read of the closes failed, so the run stops: {e}")),
    }
}

/// `read` with a given source and a given date of today (New York).
pub fn read_from(source: &Alpaca, cache: &Path, tickers: &[String], today: &str) -> Result<Summary, String> {
    let mut names: Vec<String> = tickers.iter().map(|t| t.to_uppercase()).collect();
    names.sort();
    names.dedup();
    let mut summary = Summary { tickers: names.len(), ..Default::default() };
    // the store rows of each ticker, by the date of the last row
    let mut store: Vec<(String, String, PathBuf, Vec<PricePoint>)> = Vec::new();
    for t in names {
        let path = prices::cache_path(cache, &t);
        let rows = if path.is_file() { prices::read_cache(&path).unwrap_or_default() } else { Vec::new() };
        match rows.iter().map(|p| p.date.clone()).max() {
            None => summary.missing.push((t, "no price file in the cache".into())),
            Some(_) if !us_symbol(&t) => summary.missing.push((t, "not a US stock symbol".into())),
            Some(last) => store.push((last, t, path, rows)),
        }
    }
    store.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    // the end is one day back: the plan does not give the `sip` rows of the running day
    let to = add_days(today, -1).ok_or_else(|| format!("bad date '{today}'"))?;
    let mut read: HashMap<String, Vec<Row>> = HashMap::new();
    let mut refused = Vec::new();
    let mut i = 0;
    while i < store.len() {
        let first = store[i].0.clone();
        let limit = add_days(&first, BATCH_SPREAD_DAYS).ok_or_else(|| format!("bad date of the last store row '{first}'"))?;
        let n = store[i..].iter().take_while(|s| s.0 <= limit).count().max(1);
        let batch: Vec<String> = store[i..i + n].iter().map(|s| s.1.clone()).collect();
        let from = add_days(&first, -OVERLAP_CALENDAR_DAYS).ok_or_else(|| format!("bad date of the last store row '{first}'"))?;
        fetch_batch(source, &batch, &from, &to, &mut read, &mut refused)?;
        i += n;
    }
    summary.requests = source.requests();

    let splits = crate::market::splits::load_splits(cache).unwrap_or_default();
    let mut have: Vec<(String, String)> = Vec::new(); // ticker, the date of its newest close after the read
    for (last, t, path, rows) in store {
        if refused.contains(&t) {
            summary.missing.push((t, "the source refuses the symbol".into()));
            continue;
        }
        match join(&rows, read.get(&t).map_or(&[][..], Vec::as_slice)) {
            Err(why) => summary.missing.push((t, why)),
            Ok(live) => match live.rows.iter().map(|r| r.date.clone()).max() {
                // no new row: the store row is its newest close (it can be the newest date of the run)
                None => have.push((t, last)),
                Some(newest) => {
                    if live.ratio != 1.0 {
                        summary.ratios.push((t.clone(), live.ratio));
                    }
                    let factor = crate::market::splits::split_factor(&splits, &t, &last, &newest);
                    if (factor * live.ratio - 1.0).abs() > OVERLAP_TOLERANCE {
                        summary.basis_warnings.push(format!(
                            "{t}: the closes have the ratio {} and the split table of the cache has the factor {factor} after {last}: a value for each share of {t} can be on the wrong share basis",
                            live.ratio
                        ));
                    }
                    prices::set_live(path, live);
                    summary.added += 1;
                    have.push((t, newest));
                }
            },
        }
    }
    summary.newest = have.iter().map(|j| j.1.clone()).max();
    for (t, d) in have {
        if Some(&d) != summary.newest.as_ref() {
            summary.missing.push((t, format!("its newest row is {d}")));
        }
    }
    summary.missing.sort();
    Ok(summary)
}

/// Can a commit take `file`? True in a git work tree where git does not ignore the file. The folder of the file does not have to exist.
/// For a symbolic link, its place and its target count. An answer of git that is not clear is an error, so the caller refuses the write.
fn git_takes(file: &Path) -> Result<bool, String> {
    git_takes_with(file, &|| std::process::Command::new("git"))
}

/// `git_takes` with the command that starts git (a test gives a different one).
fn git_takes_with(file: &Path, git: &dyn Fn() -> std::process::Command) -> Result<bool, String> {
    let name = file.display();
    let path = std::env::current_dir().map_err(|e| e.to_string())?.join(file);
    let dir = path.ancestors().skip(1).find(|d| d.is_dir()).ok_or_else(|| format!("{name}: no folder"))?;
    let real = dir.canonicalize().map_err(|e| format!("{name}: {e}"))?;
    let mut places = vec![real.join(path.strip_prefix(dir).map_err(|e| e.to_string())?)];
    if path.is_symlink() {
        places.push(path.canonicalize().map_err(|e| format!("{name}: the target of the link: {e}"))?);
    }
    for place in places {
        if place_is_taken(&place, git).map_err(|e| format!("{name}: {e}"))? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn place_is_taken(place: &Path, git: &dyn Fn() -> std::process::Command) -> Result<bool, String> {
    let dir = place.ancestors().skip(1).find(|d| d.is_dir()).ok_or("no folder")?;
    // exit code and error text of git; the variables of a different repo do not count, and the text is in English
    let run = |args: &[&std::ffi::OsStr]| -> Result<(Option<i32>, String), String> {
        let mut c = git();
        for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_COMMON_DIR", "GIT_INDEX_FILE", "GIT_CEILING_DIRECTORIES"] {
            c.env_remove(v);
        }
        let o = c.env("LC_ALL", "C").arg("-C").arg(dir).args(args).output().map_err(|e| format!("git does not start ({e}), so it is not known if a commit can take the file"))?;
        Ok((o.status.code(), String::from_utf8_lossy(&o.stderr).trim().to_string()))
    };
    let unclear = |text: String| Err(format!("git gives an error, so it is not known if a commit can take the file: {text}"));
    match run(&["rev-parse".as_ref(), "--is-inside-work-tree".as_ref()])? {
        (Some(0), _) => {}
        (_, text) if text.contains("not a git repository") && !dir.ancestors().any(|d| d.join(".git").symlink_metadata().is_ok()) => return Ok(false),
        (_, text) => return unclear(text),
    }
    match run(&["check-ignore".as_ref(), "-q".as_ref(), place.as_os_str()])? {
        (Some(0), _) => Ok(false),
        (Some(1), _) => Ok(true),
        (_, text) => unclear(text),
    }
}

/// No Alpaca price goes into a file that a commit can take, for example a file of a clone of the data store (class P of
/// `chiefs/louellet-git/quality/RECORD.md`, 2026-12-23). A cache with no git keeps the rows on this machine: permitted.
pub fn refuse_price_file(file: &Path) -> Result<(), String> {
    if git_takes(file)? {
        return Err(format!("{}: git can take this file (a clone of the store), and an Alpaca price must not go into the store or the repo. Use a cache with no git, or --live-closes", file.display()));
    }
    Ok(())
}

/// A file with closes of the run-time read stays on this machine. It is refused under the data cache (the store) and in a
/// git work tree where git does not ignore it (a file that a commit can take).
pub fn refuse_tracked_output(cache: &Path, files: &[&str]) -> Result<(), String> {
    for file in files {
        let path = std::env::current_dir().map_err(|e| e.to_string())?.join(file);
        let dir = path.ancestors().skip(1).find(|d| d.is_dir()).ok_or_else(|| format!("{file}: no folder"))?;
        let real = dir.canonicalize().map_err(|e| format!("{file}: {e}"))?;
        let in_cache = cache.canonicalize().is_ok_and(|c| real.starts_with(c));
        if in_cache || git_takes(&path)? {
            return Err(format!("{file}: a file of a run with {FLAG} has Alpaca closes, so it cannot go into the data cache or into a git work tree (use data/processed/ or a folder outside)"));
        }
    }
    Ok(())
}

/// A new folder with an empty git repo, for the tests of the writers.
#[cfg(test)]
pub(crate) fn git_folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("fa_git_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert!(std::process::Command::new("git").args(["init", "-q"]).arg(&d).status().unwrap().success());
    d
}

#[cfg(test)]
#[path = "live_closes_tests.rs"]
mod tests;
