//! `fa macro state --date D`: what the market prices of the date D give, one CSV row for each measure (ticket
//! `T-20261223-e7-s3-state-market`, part A). It is a measurement for a date.
//!
//! The command reads files of the cache only. It sends no request and writes nothing into the cache. Each value comes
//! from the function that another command uses: the Treasury curve readers of `fa rates`, the breakeven and 5y5y
//! functions of `fa rates inflation`, `rates_derived::derived_series` (10Y less 3M), `forwards::forwards_on` (GSW),
//! `macro_test::hqm_spread::monthly` and the rows of `fa dcf premium-series`. The 10Y less 2Y slope is the one value
//! with no function before: the difference of two published yields.
//!
//! Point in time: no row dated after D is used. An HQM month is used from its publication day (`bonds::hqm_available`,
//! record A-203), so a month that has ended and is not published at D is not used. Treasury and GSW rows are selected
//! by their date; a later revision of a past row is not visible.
//!
//! Premium: each engine folder of a Friday is one run, with its start time in `meta.json` (`started`). A run is used at D
//! only if its Friday and its start day are on or before D; of those, the newest Friday and then the latest start time
//! (equal times: the lowest engine id). The output of a date uses only runs that existed on that date, so a later rerun or
//! a later batch does not change it, and a past date before the first stored run has no premium row.
//!
//! Hold of the Head of Staff, 2026-12-23: a run that used closes read at run time is not used, because the terms do not
//! permit us to pass on a number that derives from them. Such a run says `yes` in the column `live_closes` of its
//! `premium.csv`, or has `--live-closes` in the command of its `meta.json`, or has `"reproducible_from_store": false` in its
//! `meta.json` (the mark that the script of the store writes for such a point). With `--no-premium` the command does not read
//! the premium: its three rows are empty, the source says why, and the run is not late for them.
//!
//! With `--drivers` the rows of `macro_test::drivers::drivers` follow (the driver values of Table 2 of the E7 design page).

use super::CmdError;
use crate::rates::{parse_treasury_csv, Live, Rates};
use mapcheck::dates;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const HEADER: &str = "date,measure,value,unit,data_date,source";

/// The maximum age in days of each input at the date D. The age is D less the data date of the input.
pub const MAX_AGE_TREASURY: i64 = 7;
/// The store is updated once a week and the last row of the Board file is some days old at that time.
pub const MAX_AGE_GSW: i64 = 14;
/// The age of the HQM month is counted from its last day.
pub const MAX_AGE_HQM: i64 = 75;
/// The age of the premium row is counted from its anchor date.
pub const MAX_AGE_PREMIUM: i64 = 14;

pub fn usage() -> String {
    format!(
        "fa macro state --date YYYY-MM-DD [--cache DIR] [--out FILE] [--allow-late] [--no-premium] [--drivers]
  What the market prices of the date give: a measurement for a date. CSV with the header {HEADER}.
  Treasury par yields, slopes, GSW one-year forward rates, real yields, the inflation gap (nominal less real), the HQM 10Y
  spread and the weekly market premium. Reads files only: <cache>/rates/, <cache>/bonds/treasury_hqm/, <cache>/series/premium/.
  Default --cache: <repo>/data/raw. A value that does not exist is an empty field.
  Rows are selected by their data date. A GSW row of a past date can be in the file before the Board published it at that
  time, and a later revision of a past row is not visible.
  Premium: only runs that started on or before the date (and have a Friday on or before it) are used: the newest Friday,
  then the latest start time (equal times: the lowest engine id). A later rerun or a later batch does not change the output
  of a date, and a past date before the first stored run has no premium row.
  A run that used closes read at run time is never used (column live_closes of premium.csv, --live-closes in its command, or
  reproducible_from_store = false in its meta.json):
  the terms do not permit us to pass on a number that derives from them.
  --no-premium does not read the premium: its three rows are empty, their source says why, and they do not make the run fail.
  --drivers adds one row for each of the 7 drivers of Table 2 of the E7 design page (measure driver_...): the value that the
  driver test uses at the end of month t; month t of a date is the last month that ended on or before it. Also reads
  <cache>/macro/official/, <cache>/macro/fred/ and <cache>/commodity/worldbank/. A month with no value is a late input. The
  dollar driver has no value (it waits for record R1) and does not make the run fail.
  Maximum age of an input at the date (days): Treasury nominal {MAX_AGE_TREASURY}, Treasury real {MAX_AGE_TREASURY}, GSW {MAX_AGE_GSW},
  HQM {MAX_AGE_HQM} (from the month end), premium {MAX_AGE_PREMIUM} (from the anchor date).
  A late or absent input, or a measure with no value, is a data error (exit code 65) that names it. --allow-late prints
  the rows with what exists and names them on standard error."
    )
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub measure: &'static str,
    pub value: Option<String>,
    pub unit: &'static str,
    pub data_date: Option<i64>,
    pub source: String,
}

#[derive(Debug, Default)]
pub struct State {
    pub rows: Vec<Row>,
    /// One text for each input that is late or absent, and one for each measure with no value.
    pub late: Vec<String>,
}

/// The cache-only switch of this thread while the command reads: with the switch on, a Treasury year file that is not in
/// the cache is an error and no request is sent. The drop restores the earlier thread setting.
struct FilesOnly(Option<bool>);

impl FilesOnly {
    fn on() -> FilesOnly {
        let earlier = mapcheck::http::cache_only_for_thread();
        mapcheck::http::set_cache_only_for_thread(Some(true));
        FilesOnly(earlier)
    }
}

impl Drop for FilesOnly {
    fn drop(&mut self) {
        mapcheck::http::set_cache_only_for_thread(self.0);
    }
}

/// A reader of the cache. Use it only while a `FilesOnly` value lives.
fn reader(cache: &Path) -> Rates {
    Rates::with_net(cache.to_path_buf(), Box::new(Live::new()), dates::today())
}

fn year_of(day: i64) -> i64 {
    dates::format(day)[..4].parse().unwrap_or(0)
}

pub(super) fn year_file(cache: &Path, year: i64, real: bool) -> PathBuf {
    cache.join("rates").join(format!("treasury_{}_{year}.csv", if real { "real" } else { "nominal" }))
}

/// The date to ask the Treasury readers: D, or 31 December before when the cache has no file of the year of D yet.
/// A file that exists and does not parse is an error, also with `--allow-late`.
fn treasury_on(cache: &Path, day: i64, real: bool) -> Result<i64, String> {
    let year = year_of(day);
    for y in [year, year - 1] {
        let p = year_file(cache, y, real);
        if let Ok(t) = std::fs::read_to_string(&p) {
            parse_treasury_csv(&t).map_err(|e| format!("{}: {e}", p.display()))?;
        }
    }
    Ok(if year_file(cache, year, real).exists() { day } else { dates::days_from_civil(year, 1, 1) - 1 })
}

fn percent(decimal: f64) -> String {
    format!("{:.4}", 100.0 * decimal)
}

fn row(measure: &'static str, unit: &'static str, value: Option<String>, data_date: Option<i64>, source: impl Into<String>) -> Row {
    Row { measure, value, unit, data_date, source: source.into() }
}

fn check_age(late: &mut Vec<String>, series: &str, day: i64, found: Result<i64, String>, max: i64) {
    match found {
        Err(e) => late.push(format!("series {series}: no value on or before {} ({e})", dates::format(day))),
        Ok(d) if day - d > max => {
            late.push(format!("series {series}: the data of {} is {} days old at {} (maximum {max})", dates::format(d), day - d, dates::format(day)))
        }
        Ok(_) => {}
    }
}

const UST: &str = "U.S. Treasury daily par yield curve";
const UST_REAL: &str = "U.S. Treasury daily par real yield curve";
const GAP: &str = "U.S. Treasury nominal less real par yield";

fn treasury_rows(cache: &Path, day: i64, out: &mut State) -> Result<(), String> {
    let mut rates = reader(cache);
    let nom_on = treasury_on(cache, day, false)?;
    let real_on = treasury_on(cache, day, true)?;

    let nominal = rates.treasury_curve(Some(nom_on), false);
    check_age(&mut out.late, "UST nominal par yields", day, nominal.as_ref().map(|c| c.0).map_err(Clone::clone), MAX_AGE_TREASURY);
    let nom_day = nominal.as_ref().ok().map(|c| c.0);
    for (measure, tenor) in [("ust_3m", "3M"), ("ust_2y", "2Y"), ("ust_10y", "10Y"), ("ust_30y", "30Y")] {
        let v = rates.treasury_yield(tenor, Some(nom_on), false).ok().map(|o| percent(o.value));
        out.rows.push(row(measure, "percent", v, nom_day, UST));
    }
    let slope_2y = nominal.as_ref().ok().and_then(|(_, c)| Some(percent(c.get("10Y")? - c.get("2Y")?)));
    out.rows.push(row("slope_10y_2y", "percentage points", slope_2y, nom_day, UST));
    let slope_3m = nominal.as_ref().ok().and_then(|(d, c)| {
        let one = BTreeMap::from([(*d, c.clone())]);
        crate::rates_derived::derived_series(&one, &BTreeMap::new()).get("T10Y3M").and_then(|s| s.get(d)).map(|v| format!("{v:.4}"))
    });
    out.rows.push(row("slope_10y_3m", "percentage points", slope_3m, nom_day, UST));

    let real = rates.treasury_curve(Some(real_on), true);
    check_age(&mut out.late, "UST real par yields", day, real.as_ref().map(|c| c.0).map_err(Clone::clone), MAX_AGE_TREASURY);
    let real_day = real.as_ref().ok().map(|c| c.0);
    for (measure, tenor) in [("ust_real_5y", "5Y"), ("ust_real_10y", "10Y")] {
        let v = rates.treasury_yield(tenor, Some(real_on), true).ok().map(|o| percent(o.value));
        out.rows.push(row(measure, "percent", v, real_day, UST_REAL));
    }

    let on = nom_on.min(real_on);
    let gaps = [
        ("inflation_gap_5y", rates.breakeven_inflation("5Y", Some(on))),
        ("inflation_gap_10y", rates.breakeven_inflation("10Y", Some(on))),
        ("inflation_gap_5y5y", rates.forward_inflation_5y5y(Some(on))),
    ];
    let mut common = Err("no date has both curves".to_string());
    for (measure, o) in gaps {
        let data_day = o.as_ref().ok().and_then(|o| dates::parse(&o.date));
        match (&o, data_day) {
            (Ok(_), Some(d)) => common = Ok(d),
            (Err(e), _) if common.is_err() => common = Err(e.clone()),
            _ => {}
        }
        out.rows.push(row(measure, "percent", o.ok().map(|o| percent(o.value)), data_day, GAP));
    }
    check_age(&mut out.late, "inflation gap (nominal less real)", day, common, MAX_AGE_TREASURY);
    Ok(())
}

fn forward_rows(cache: &Path, day: i64, out: &mut State) -> Result<(), String> {
    let path = cache.join("rates").join("gsw_feds200628.csv");
    let found = match std::fs::read_to_string(&path) {
        Err(e) => Err(format!("{}: {e}", path.display())),
        Ok(t) => {
            let ds = crate::forwards::parse_gsw(&t).map_err(|e| format!("{}: {e}", path.display()))?;
            crate::forwards::forwards_on(&ds, &dates::format(day), day)
        }
    };
    let data_day = found.as_ref().ok().and_then(|f| dates::parse(&f.date));
    check_age(&mut out.late, "GSW forward rates", day, found.as_ref().map_err(Clone::clone).and_then(|_| data_day.ok_or_else(|| "bad date".to_string())), MAX_AGE_GSW);
    for (measure, start) in [("forward_1y_in_1y", 1), ("forward_1y_in_4y", 4), ("forward_1y_in_9y", 9)] {
        let v = found.as_ref().ok().and_then(|f| f.one_year_forwards.iter().find(|p| p.years == start)).map(|p| percent(p.rate));
        out.rows.push(row(measure, "percent", v, data_day, "Federal Reserve Board GSW curve (feds200628; fitted; coupon-equivalent)"));
    }
    Ok(())
}

/// The HQM months of the cache, `Err` in the second place when the cache has no file.
pub type HqmMonths = Result<BTreeMap<i64, BTreeMap<i64, f64>>, String>;

pub fn load_hqm(cache: &Path) -> Result<HqmMonths, String> {
    let dir = crate::hqm::dir(cache);
    let any = crate::hqm::FILES.iter().any(|n| dir.join(format!("{n}.xls")).exists());
    match crate::hqm::load_monthly(cache) {
        Ok(m) => Ok(Ok(m)),
        Err(e) if any => Err(e),
        Err(e) => Ok(Err(e)),
    }
}

/// The first day of the next month.
fn next_month(first: i64) -> i64 {
    let y = year_of(first);
    let m: i64 = dates::format(first)[5..7].parse().unwrap_or(1);
    if m == 12 {
        dates::days_from_civil(y + 1, 1, 1)
    } else {
        dates::days_from_civil(y, m + 1, 1)
    }
}

fn hqm_row(cache: &Path, day: i64, months: HqmMonths, out: &mut State) -> Result<(), String> {
    let found: Result<crate::macro_test::hqm_spread::Row, String> = match months {
        Err(e) => Err(e),
        Ok(mut m) => {
            m.retain(|first, _| crate::bonds::hqm_available(*first) <= day);
            match m.keys().next_back().copied() {
                None => Err("no HQM month is published at the date".into()),
                Some(newest) => {
                    // Two months before the newest one too, in case the newest has no spread.
                    let start = dates::parse(&format!("{}-01", &dates::format(newest - 62)[..7])).ok_or("bad date")?;
                    let start = if year_file(cache, year_of(start), false).exists() { start } else { dates::days_from_civil(year_of(newest), 1, 1) };
                    match reader(cache).treasury_history("10Y", Some(start), Some(treasury_on(cache, day, false)?), false) {
                        Err(e) => Err(e),
                        Ok(ust) => {
                            let (rows, missing) = crate::macro_test::hqm_spread::monthly(&m, &ust)?;
                            rows.into_iter().next_back().ok_or_else(|| missing.last().map_or("no month".to_string(), |(m, w)| format!("{m}: {w}")))
                        }
                    }
                }
            }
        }
    };
    let end = match &found {
        Ok(r) => Ok(next_month(dates::parse(&format!("{}-01", r.month)).ok_or("bad month")?) - 1),
        Err(e) => Err(e.clone()),
    };
    check_age(&mut out.late, "HQM 10Y spread", day, end.clone(), MAX_AGE_HQM);
    let source = match &found {
        Ok(r) => format!("U.S. Treasury HQM 10Y spot less mean UST 10Y par of the month {}", r.month),
        Err(_) => "U.S. Treasury HQM 10Y spot less mean UST 10Y par of the month".to_string(),
    };
    out.rows.push(row("hqm_spread_10y", "percentage points", found.ok().map(|r| percent(r.spread)), end.ok(), source));
    Ok(())
}

/// The series before the new version has no `--rules` text: its base is the last fiscal year (`base_roll=0`).
pub const BASE_OLD: &str = "old base (fiscal year)";
pub const BASE_NEW: &str = "new base (last four quarters)";
/// A run with no readable `meta.json`, or no `command` text in it, says nothing about its base.
pub const BASE_UNKNOWN: &str = "base not recorded";

/// The base label of a run, from the `command` text of its `meta.json`.
fn base_label(command: Option<&str>) -> &'static str {
    match command {
        None => BASE_UNKNOWN,
        Some(c) if c.contains("base_roll=1") => BASE_NEW,
        Some(_) => BASE_OLD,
    }
}

struct Premium {
    engine: String,
    anchor: i64,
    s1: Option<String>,
    n_value: Option<String>,
    /// The base of the fundamentals of the run, from the command line of `meta.json`.
    base: &'static str,
    /// The start day of the run, from `meta.json`.
    started: i64,
}

/// The source text of the premium rows with `--no-premium`.
pub const NO_PREMIUM_SOURCE: &str = "no permitted source of closes for the premium (hold of 2026-12-23)";
/// Added to the late text of the premium when a newer run was left out for its closes.
const LIVE_SKIPPED: &str = "a newer run exists but used run-time closes (not permitted)";

/// One engine folder of one Friday.
struct Run {
    friday: i64,
    engine: String,
    file: PathBuf,
    /// The start day and the start text of `meta.json`.
    started: (i64, String),
    command: Option<String>,
    /// `true` when `meta.json` says `"reproducible_from_store": false` (the boolean or the text).
    not_reproducible: bool,
}

/// `None` when the run has no readable start day: such a run is not shown to exist on any date.
fn read_run(friday: i64, engine: String, folder: &Path) -> Option<Run> {
    let meta: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(folder.join("meta.json")).ok()?).ok()?;
    let text = |key: &str| meta.get(key).and_then(|s| s.as_str()).map(String::from);
    let start = text("started")?;
    let started = (start.get(..10).and_then(dates::parse)?, start);
    let not_reproducible = meta.get("reproducible_from_store").is_some_and(|v| v.as_bool() == Some(false) || v.as_str().is_some_and(|s| s.trim().eq_ignore_ascii_case("false")));
    Some(Run { friday, engine, file: folder.join("premium.csv"), started, command: text("command"), not_reproducible })
}

fn entries(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    read.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect()
}

/// Did the run use closes read at run time? See the module text. Each value of `live_closes` other than empty and `no`
/// counts as yes.
fn used_live_closes(run: &Run) -> Result<bool, String> {
    if run.not_reproducible || run.command.as_deref().is_some_and(|c| c.contains("--live-closes")) {
        return Ok(true);
    }
    let text = std::fs::read_to_string(&run.file).map_err(|e| format!("{}: {e}", run.file.display()))?;
    let mut lines = text.lines().map(|l| l.split(',').map(str::trim).collect::<Vec<_>>());
    let header = lines.next().unwrap_or_default();
    let column = |name: &str| header.iter().position(|h| *h == name);
    let (Some(f), Some(live)) = (column("friday"), column("live_closes")) else { return Ok(false) };
    let want = dates::format(run.friday);
    Ok(lines.filter(|c| c.get(f) == Some(&want.as_str())).any(|c| c.get(live).is_some_and(|v| !v.is_empty() && !v.eq_ignore_ascii_case("no"))))
}

/// The row of the run that the date `day` uses (the rule of the module text), `None` when no run is usable. The second
/// value is `true` when a newer run was left out because it used closes read at run time.
fn newest_premium(cache: &Path, day: i64) -> Result<(Option<Premium>, bool), String> {
    let mut usable: Vec<Run> = Vec::new();
    for (engine, dir) in entries(&cache.join("series").join("premium")) {
        for (name, folder) in entries(&dir) {
            let Some(friday) = dates::parse(&name).filter(|f| *f <= day) else { continue };
            if folder.join("premium.csv").is_file() {
                usable.extend(read_run(friday, engine.clone(), &folder).filter(|r| r.started.0 <= day));
            }
        }
    }
    // Best first. The engine ids are compared the other way round, so that of equal start times the lowest id is first.
    usable.sort_by(|a, b| (b.friday, &b.started.1, &a.engine).cmp(&(a.friday, &a.started.1, &b.engine)));
    let (mut best, mut skipped) = (None, false);
    for run in usable {
        if used_live_closes(&run)? {
            skipped = true;
        } else {
            best = Some(run);
            break;
        }
    }
    let Some(Run { friday, engine, file, started, command, .. }) = best else { return Ok((None, skipped)) };
    let fail = |w: String| format!("{}: {w}", file.display());
    let text = std::fs::read_to_string(&file).map_err(|e| fail(e.to_string()))?;
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
    let column = |name: &str| header.iter().position(|h| *h == name).ok_or_else(|| fail(format!("no column {name}")));
    let (f, a, s, n) = (column("friday")?, column("anchor")?, column("s1")?, column("n_value")?);
    let want = dates::format(friday);
    let cells: Vec<&str> = lines.map(|l| l.split(',').collect::<Vec<_>>()).find(|c| c.get(f) == Some(&want.as_str())).ok_or_else(|| fail(format!("no row of {want}")))?;
    let cell = |i: usize| cells.get(i).filter(|v| !v.is_empty()).map(|v| v.to_string());
    let anchor = cell(a).and_then(|t| dates::parse(&t)).filter(|d| *d <= day).ok_or_else(|| fail("the anchor date is absent or after the date".into()))?;
    let premium = Premium { engine, anchor, s1: cell(s), n_value: cell(n), base: base_label(command.as_deref()), started: started.0 };
    Ok((Some(premium), skipped))
}

/// Gives `false` when no run is usable or the premium is not read (`no_premium`): the three rows are then empty, and at
/// most one text in `late` names the cause.
fn premium_rows(cache: &Path, day: i64, no_premium: bool, out: &mut State) -> Result<bool, String> {
    if no_premium {
        for (measure, unit) in [("market_premium_s1", "decimal per year"), ("market_premium_n_value", "names"), ("market_premium_engine", "engine id")] {
            out.rows.push(row(measure, unit, None, None, NO_PREMIUM_SOURCE));
        }
        return Ok(false);
    }
    let (p, skipped) = newest_premium(cache, day)?;
    let before = out.late.len();
    match &p {
        Some(p) => check_age(&mut out.late, "market premium", day, Ok(p.anchor), MAX_AGE_PREMIUM),
        None => out.late.push(format!("series market premium: no run that started on or before {}", dates::format(day))),
    }
    if skipped {
        if let Some(text) = out.late.get_mut(before) {
            text.push_str(&format!(" - {LIVE_SKIPPED}"));
        }
    }
    let found = p.is_some();
    let anchor = p.as_ref().map(|p| p.anchor);
    let source = match &p {
        Some(p) => format!("fa dcf premium-series engine {} - {} - run started {}", p.engine, p.base, dates::format(p.started)),
        None => "fa dcf premium-series".to_string(),
    };
    out.rows.push(row("market_premium_s1", "decimal per year", p.as_ref().and_then(|p| p.s1.clone()), anchor, source.clone()));
    out.rows.push(row("market_premium_n_value", "names", p.as_ref().and_then(|p| p.n_value.clone()), anchor, source.clone()));
    out.rows.push(row("market_premium_engine", "engine id", p.map(|p| p.engine), anchor, source));
    Ok(found)
}

/// The measures of the date. `hqm` is `load_hqm(cache)`.
pub fn state(cache: &Path, day: i64, hqm: HqmMonths, no_premium: bool) -> Result<State, String> {
    let _files_only = FilesOnly::on();
    let mut out = State::default();
    treasury_rows(cache, day, &mut out)?;
    forward_rows(cache, day, &mut out)?;
    hqm_row(cache, day, hqm, &mut out)?;
    let has_run = premium_rows(cache, day, no_premium, &mut out)?;
    for r in out.rows.iter().filter(|r| r.value.is_none() && (has_run || !r.measure.starts_with("market_premium_"))) {
        out.late.push(format!("measure {}: no value at {}", r.measure, dates::format(r.data_date.unwrap_or(day))));
    }
    Ok(out)
}

pub fn csv(day: i64, rows: &[Row]) -> String {
    let date = dates::format(day);
    let mut s = format!("{HEADER}\n");
    for r in rows {
        let data_date = r.data_date.map(dates::format).unwrap_or_default();
        s.push_str(&format!("{date},{},{},{},{data_date},{}\n", r.measure, r.value.as_deref().unwrap_or(""), r.unit, r.source));
    }
    s
}

/// Add the 7 driver rows of the month of the date (`drivers::month_of`), and one late text for each month with no value.
fn driver_rows(cache: &Path, day: i64, out: &mut State) -> Result<(), String> {
    for d in super::drivers::drivers(cache, super::drivers::month_of(day))? {
        // Decimals have 6 places and percentage points 4: the same resolution (0.0001 percentage point).
        let places = if d.unit == "decimal" { 6 } else { 4 };
        out.rows.push(row(d.measure, d.unit, d.value.map(|v| format!("{v:.places$}")), d.data_date, d.source));
        out.late.extend(d.missing);
    }
    Ok(())
}

/// The CSV text and the late series of the date. Without `allow_late` a late series is an error.
fn finish(day: i64, s: State, allow_late: bool) -> Result<(String, Vec<String>), String> {
    if !allow_late && !s.late.is_empty() {
        return Err(format!("late or missing input; {}", s.late.join("; ")));
    }
    Ok((csv(day, &s.rows), s.late))
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, CmdError> {
    use CmdError::{Data, Usage};
    if args.iter().any(|x| x == "-h" || x == "--help") {
        println!("{}", usage());
        return Ok(0);
    }
    let path = |v: &str| if Path::new(v).is_absolute() { PathBuf::from(v) } else { repo.join(v) };
    let (mut cache, mut date, mut file, mut allow_late) = (repo.join("data").join("raw"), None, None, false);
    let (mut no_premium, mut with_drivers) = (false, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--no-premium" {
            no_premium = true;
            continue;
        }
        if a == "--drivers" {
            with_drivers = true;
            continue;
        }
        if a == "--allow-late" {
            allow_late = true;
            continue;
        }
        if !["--date", "--cache", "--out"].contains(&a.as_str()) {
            return Err(Usage(format!("unknown argument '{a}'")));
        }
        let Some(v) = it.next().filter(|v| !v.starts_with("--")) else { return Err(Usage(format!("{a} needs a value"))) };
        match a.as_str() {
            "--date" => date = Some(dates::parse(v).ok_or_else(|| Usage(format!("bad --date '{v}': use YYYY-MM-DD")))?),
            "--cache" => cache = path(v),
            _ => file = Some(PathBuf::from(v)),
        }
    }
    let Some(day) = date else { return Err(Usage("state needs --date YYYY-MM-DD".into())) };
    let hqm = load_hqm(&cache).map_err(Data)?;
    let mut s = state(&cache, day, hqm, no_premium).map_err(Data)?;
    if with_drivers {
        driver_rows(&cache, day, &mut s).map_err(Data)?;
    }
    let (text, late) = finish(day, s, allow_late).map_err(Data)?;
    for l in &late {
        eprintln!("fa: late: {l}");
    }
    print!("{text}");
    if let Some(f) = file {
        crate::rates::save_cache(&f, &text).map_err(|e| Data(format!("cannot write {e}")))?;
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    /// The state of the date without the driver rows, as the command makes it.
    fn run(cache: &Path, day: i64, hqm: HqmMonths, allow_late: bool, no_premium: bool) -> Result<(String, Vec<String>), String> {
        finish(day, state(cache, day, hqm, no_premium)?, allow_late)
    }

    fn day(s: &str) -> i64 {
        dates::parse(s).unwrap()
    }

    /// The date of the tests. The HQM fixture file has months to 2026-03, so it holds months after this date.
    const D: &str = "2026-02-20";
    /// The Friday before D. Its run started on the Saturday after it, so it exists at D; the run of D itself does not.
    const F: &str = "2026-02-13";

    fn weekdays(from: &str, to: &str) -> Vec<i64> {
        (day(from)..=day(to)).filter(|d| !matches!((d + 4).rem_euclid(7), 0 | 6)).collect()
    }

    fn us(d: i64) -> String {
        let t = dates::format(d);
        format!("{}/{}/{}", &t[5..7], &t[8..10], &t[..4])
    }

    /// Made-up yields in percent that differ by day; rows newest first, as in the Treasury files.
    fn treasury_text(real: bool, year: i64, to: &str) -> String {
        let mut s = String::from(if real { "Date,\"5 YR\",\"10 YR\"\n" } else { "Date,\"3 Mo\",\"2 Yr\",\"5 Yr\",\"10 Yr\",\"30 Yr\"\n" });
        let end = day(to).min(day(&format!("{year}-12-31")));
        for d in weekdays(&format!("{year}-01-01"), &dates::format(end)).into_iter().rev() {
            let x = (d % 7) as f64 / 100.0;
            let _ = if real {
                writeln!(s, "{},{:.2},{:.2}", us(d), 1.50 + x, 1.90 + 2.0 * x)
            } else {
                writeln!(s, "{},{:.2},{:.2},{:.2},{:.2},{:.2}", us(d), 4.30 + x, 3.90 + x, 4.00 + x, 4.40 + 2.0 * x, 4.90 + x)
            };
        }
        s
    }

    fn gsw_header() -> String {
        let mut names: Vec<String> = ["BETA0", "BETA1", "BETA2", "BETA3", "TAU1", "TAU2"].iter().map(|s| s.to_string()).collect();
        for n in 1..=30 {
            names.extend(["SVENY", "SVENF", "SVENPY"].iter().map(|p| format!("{p}{n:02}")));
        }
        names.extend(["SVEN1F01", "SVEN1F04", "SVEN1F09"].iter().map(|s| s.to_string()));
        format!("Date,{}\n", names.join(","))
    }

    fn gsw_row(d: i64, value: &str) -> String {
        let n = gsw_header().split(',').count() - 1;
        format!("{},{}\n", dates::format(d), vec![value; n].join(","))
    }

    fn gsw_text(to: &str) -> String {
        let mut s = gsw_header();
        for d in weekdays("2026-01-02", to) {
            s.push_str(&gsw_row(d, &format!("{:.4}", 4.0 + (d % 7) as f64 / 10.0)));
        }
        s
    }

    fn write(path: PathBuf, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn premium(cache: &Path, engine: &str, friday: &str, anchor: &str, s1: &str, started: &str) {
        let dir = cache.join("series/premium").join(engine).join(friday);
        write(dir.join("premium.csv"), &format!("friday,anchor,curve_source,curve_date,zero10,s1,n_value,n_list\n{friday},{anchor},gsw,{anchor},0.05,{s1},418,503\n"));
        write(dir.join("meta.json"), &format!("{{\"started\":\"{started}\"}}"));
    }

    struct Cache(PathBuf);

    impl Drop for Cache {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The last date of each input: nominal, real, GSW, premium (Friday and anchor; the run starts the day after).
    fn cache(name: &str, nominal: &str, real: &str, gsw: &str, friday: &str) -> Cache {
        let c = std::env::temp_dir().join(format!("fa-state-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        for (is_real, to) in [(false, nominal), (true, real)] {
            for year in [2025, 2026] {
                write(year_file(&c, year, is_real), &treasury_text(is_real, year, to));
            }
        }
        write(c.join("rates/gsw_feds200628.csv"), &gsw_text(gsw));
        let started = format!("{}T02:00:00Z", dates::format(day(friday) + 1));
        premium(&c, "engine-a", friday, friday, "0.035437504474721215", &started);
        let xls = crate::hqm::dir(&c).join("hqm_24_28.xls");
        std::fs::create_dir_all(xls.parent().unwrap()).unwrap();
        std::fs::copy(format!("{}/tests/fixtures/rates/hqm_spot_small.xls", env!("CARGO_MANIFEST_DIR")), xls).unwrap();
        Cache(c)
    }

    fn full(name: &str) -> Cache {
        cache(name, D, D, D, F)
    }

    fn out(c: &Cache) -> String {
        run(&c.0, day(D), load_hqm(&c.0).unwrap(), false, false).unwrap().0
    }

    /// Put a line at the top of the rows (the Treasury files are newest first).
    fn prepend(path: &Path, line: &str) {
        let t = std::fs::read_to_string(path).unwrap();
        let (header, rest) = t.split_once('\n').unwrap();
        std::fs::write(path, format!("{header}\n{line}\n{rest}")).unwrap();
    }

    /// Test 1. A row dated after D in each input changes no byte.
    #[test]
    fn a_row_after_the_date_changes_no_byte() {
        let c = full("pit");
        let before = out(&c);
        let months = load_hqm(&c.0).unwrap().unwrap();
        // The HQM file holds months that are not published at D.
        assert!(months.keys().any(|m| crate::bonds::hqm_available(*m) > day(D)));

        prepend(&year_file(&c.0, 2026, false), "02/23/2026,99.00,99.00,99.00,99.00,99.00");
        prepend(&year_file(&c.0, 2026, true), "02/23/2026,55.00,55.00");
        write(year_file(&c.0, 2027, false), "Date,\"3 Mo\",\"10 Yr\"\n01/04/2027,88.00,88.00\n");
        let gsw = c.0.join("rates/gsw_feds200628.csv");
        let t = std::fs::read_to_string(&gsw).unwrap();
        write(gsw, &(t + &gsw_row(day("2026-02-23"), "77.0")));
        // Newer Friday folders, the run of D itself included (it starts the day after D).
        premium(&c.0, "engine-a", D, D, "9.9", "2026-02-21T02:00:00Z");
        premium(&c.0, "engine-z", "2026-02-27", "2026-02-27", "8.8", "2026-02-28T02:00:00Z");
        assert_eq!(out(&c), before);
        // A rerun of the Friday that D uses, started after D.
        premium(&c.0, "engine-z", F, F, "7.7", "2026-02-21T00:00:00Z");
        assert_eq!(out(&c), before);
        // A batch run that started long after D.
        premium(&c.0, "engine-0", F, F, "6.6", "2026-06-01T00:00:00Z");
        premium(&c.0, "engine-0", D, D, "5.5", "2026-06-01T00:00:00Z");
        assert_eq!(out(&c), before);

        // HQM: absurd months after D (poison), and no month after D (truncation).
        let mut poisoned = months.clone();
        for m in ["2026-02", "2026-03", "2026-04"] {
            poisoned.insert(day(&format!("{m}-01")), BTreeMap::from([(10, 25.0)]));
        }
        let mut cut = months.clone();
        cut.retain(|m, _| crate::bonds::hqm_available(*m) <= day(D));
        for h in [poisoned, cut] {
            assert_eq!(run(&c.0, day(D), Ok(h), false, false).unwrap().0, before);
        }

        // Publication day: January 2026 has ended on 3 February and Treasury publishes it on 6 February.
        let month_at = |on: &str| value(&state(&c.0, day(on), Ok(months.clone()), false).unwrap(), "hqm_spread_10y").data_date;
        assert_eq!(month_at("2026-02-05"), Some(day("2025-12-31")));
        assert_eq!(month_at("2026-02-06"), Some(day("2026-01-31")));
    }

    /// Test 2. Each input passes at its maximum age and fails one day later, and the message names it.
    #[test]
    fn a_late_input_is_an_error_that_names_the_series() {
        // D less 7 days is Friday 13 February; less 14 days is Friday 6 February.
        let ok = cache("age-ok", "2026-02-13", "2026-02-13", "2026-02-06", "2026-02-06");
        assert!(state(&ok.0, day(D), load_hqm(&ok.0).unwrap(), false).unwrap().late.is_empty());
        for (series, n, r, g, f) in [
            ("UST nominal par yields", "2026-02-12", D, D, F),
            ("UST real par yields", D, "2026-02-12", D, F),
            ("GSW forward rates", D, D, "2026-02-05", F),
            ("market premium", D, D, D, "2026-02-05"),
        ] {
            let c = cache(&format!("late-{}", series.replace(' ', "-")), n, r, g, f);
            let e = run(&c.0, day(D), load_hqm(&c.0).unwrap(), false, false).unwrap_err();
            assert!(e.contains(&format!("series {series}:")), "{series}: {e}");
            let (text, late) = run(&c.0, day(D), load_hqm(&c.0).unwrap(), true, false).unwrap();
            assert!(late.iter().any(|l| l.contains(series)) && text.starts_with(HEADER));
        }
        // HQM: the month 2025-12 ends 75 days before 2026-03-16.
        let c = full("late-hqm");
        let mut months = load_hqm(&c.0).unwrap().unwrap();
        months.retain(|m, _| *m <= day("2025-12-01"));
        let late_of = |on: &str| state(&c.0, day(on), Ok(months.clone()), false).unwrap().late.into_iter().any(|l| l.contains("HQM 10Y spread"));
        assert!(!late_of("2026-03-15"));
        assert!(!late_of("2026-03-16"));
        assert!(late_of("2026-03-17"));
        // A new year with no Treasury file of that year yet: the spread is read from the files that exist.
        let next = state(&c.0, day("2027-01-05"), load_hqm(&c.0).unwrap(), false).unwrap();
        assert!(value(&next, "hqm_spread_10y").value.is_some() && value(&next, "ust_10y").value.is_some());
        // An absent year file is an absent input, and no request is sent.
        let gone = full("late-no-file");
        for year in [2025, 2026] {
            std::fs::remove_file(year_file(&gone.0, year, false)).unwrap();
        }
        let e = run(&gone.0, day(D), load_hqm(&gone.0).unwrap(), false, false).unwrap_err();
        assert!(e.contains("series UST nominal par yields: no value") && e.contains("cache-only"), "{e}");
        // No run that existed on the date: one text for the premium, none for its three measures.
        let none = state(&c.0, day(F), load_hqm(&c.0).unwrap(), false).unwrap();
        let premium_late: Vec<&String> = none.late.iter().filter(|l| l.contains("premium")).collect();
        assert_eq!(premium_late, [&format!("series market premium: no run that started on or before {F}")]);
        for measure in ["market_premium_s1", "market_premium_n_value", "market_premium_engine"] {
            assert_eq!(value(&none, measure).value, None);
        }
        // The command gives a data error (exit code 65 in main).
        let args: Vec<String> = ["--date", "2026-03-20", "--cache", c.0.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert!(matches!(command(Path::new("/"), &args), Err(CmdError::Data(m)) if m.contains("series market premium")));
    }

    fn value<'a>(s: &'a State, measure: &str) -> &'a Row {
        s.rows.iter().find(|r| r.measure == measure).unwrap()
    }

    /// Test 3. Each value equals the value of the existing function.
    #[test]
    fn each_value_equals_the_existing_function() {
        let c = full("equal");
        let s = state(&c.0, day(D), load_hqm(&c.0).unwrap(), false).unwrap();
        let on = Some(day(D));
        let _files_only = FilesOnly::on();
        let mut r = reader(&c.0);
        let check = |measure: &str, want: f64| assert_eq!(value(&s, measure).value, Some(percent(want)), "{measure}");
        for (m, t, real) in [("ust_3m", "3M", false), ("ust_2y", "2Y", false), ("ust_10y", "10Y", false), ("ust_30y", "30Y", false), ("ust_real_5y", "5Y", true), ("ust_real_10y", "10Y", true)] {
            check(m, r.treasury_yield(t, on, real).unwrap().value);
        }
        let i = r.breakeven_inflation("5Y", on).unwrap();
        check("inflation_gap_5y", i.value);
        check("inflation_gap_10y", r.breakeven_inflation("10Y", on).unwrap().value);
        check("inflation_gap_5y5y", r.forward_inflation_5y5y(on).unwrap().value);
        let (_, nom) = r.treasury_curve(on, false).unwrap();
        check("slope_10y_2y", nom["10Y"] - nom["2Y"]);
        let derived = r.derived(2026, 2026).unwrap();
        assert_eq!(value(&s, "slope_10y_3m").value, Some(format!("{:.4}", derived["T10Y3M"][&day(D)])));
        let gsw = std::fs::read_to_string(c.0.join("rates/gsw_feds200628.csv")).unwrap();
        let f = crate::forwards::forwards_on(&crate::forwards::parse_gsw(&gsw).unwrap(), D, day(D)).unwrap();
        for (p, m) in f.one_year_forwards.iter().zip(["forward_1y_in_1y", "forward_1y_in_4y", "forward_1y_in_9y"]) {
            check(m, p.rate);
        }
        let months = load_hqm(&c.0).unwrap().unwrap();
        let ust = r.treasury_history("10Y", Some(day("2025-01-01")), on, false).unwrap();
        let spread = crate::macro_test::hqm_spread::monthly(&months, &ust).unwrap().0;
        let jan = spread.iter().find(|x| x.month == "2026-01").unwrap();
        check("hqm_spread_10y", jan.spread);
        assert_eq!(value(&s, "hqm_spread_10y").data_date, Some(day("2026-01-31")));
        assert_eq!(value(&s, "market_premium_s1").value.as_deref(), Some("0.035437504474721215"));
        assert_eq!(value(&s, "market_premium_n_value").value.as_deref(), Some("418"));
        assert_eq!(value(&s, "market_premium_engine").value.as_deref(), Some("engine-a"));
        assert!(value(&s, "market_premium_s1").source.ends_with(" - run started 2026-02-14"));
        // The literals, by hand from the fixture. D is day 20504 and 20504 mod 7 is 1, so the yields of D in percent are
        // 3M 4.31, 2Y 3.91, 5Y 4.01, 10Y 4.42, real 5Y 1.51, real 10Y 1.92; the GSW row is 4.0 + 1/10.
        // HQM: January 2026 is 5.00 in the fixture file. The 22 weekdays of January 2026 are 5 with remainder 0, 5 with 1,
        // 4 with 4, 4 with 5 and 4 with 6 (sum 65), so the UST mean is 4.40 + 0.02 * 65 / 22 = 4.4591 and the spread
        // is 5.00 less 4.4591.
        for (measure, want) in [
            ("ust_10y", "4.4200"),
            ("slope_10y_2y", "0.5100"),
            ("slope_10y_3m", "0.1100"),
            ("ust_real_10y", "1.9200"),
            ("inflation_gap_5y", "2.5000"),
            ("forward_1y_in_1y", "4.1000"),
            ("hqm_spread_10y", "0.5409"),
            ("market_premium_s1", "0.035437504474721215"),
        ] {
            assert_eq!(value(&s, measure).value.as_deref(), Some(want), "{measure}");
        }
        // Two runs of the same Friday that exist at D: the run that started last.
        premium(&c.0, "engine-0", F, F, "0.01", "2026-02-15T00:00:00Z");
        let s = state(&c.0, day(D), Ok(months), false).unwrap();
        assert_eq!(value(&s, "market_premium_engine").value.as_deref(), Some("engine-0"));
    }

    /// Test 4. A fixed header; a value that does not exist is an empty field.
    #[test]
    fn fixed_header_and_no_zero_for_a_missing_value() {
        let c = full("empty");
        let text = out(&c);
        assert_eq!(text.lines().next(), Some("date,measure,value,unit,data_date,source"));
        assert!(text.lines().all(|l| l.split(',').count() == 6), "{text}");
        let names: Vec<&str> = text.lines().skip(1).map(|l| l.split(',').nth(1).unwrap()).collect();
        // No 3M column, no s1, no GSW forward, no HQM file.
        for year in [2025, 2026] {
            write(year_file(&c.0, year, false), &treasury_text(false, year, D).replace("3 Mo", "4 Mo"));
        }
        let gsw = c.0.join("rates/gsw_feds200628.csv");
        // A row with a zero yield and no one-year forward (the last three columns).
        let t = std::fs::read_to_string(&gsw).unwrap();
        let row = gsw_row(day("2026-02-21"), "1.0");
        let t = t + row.trim_end().strip_suffix("1.0,1.0,1.0").unwrap() + "NA,NA,NA\n";
        write(gsw, &t);
        premium(&c.0, "engine-a", D, D, "", "2026-02-21T00:00:00Z");
        std::fs::remove_dir_all(crate::hqm::dir(&c.0)).unwrap();
        let (text, late) = run(&c.0, day("2026-02-21"), load_hqm(&c.0).unwrap(), true, false).unwrap();
        assert!(late.iter().any(|l| l.contains("HQM 10Y spread")));
        assert_eq!(text.lines().skip(1).map(|l| l.split(',').nth(1).unwrap()).collect::<Vec<_>>(), names);
        for measure in ["ust_3m", "slope_10y_3m", "forward_1y_in_1y", "market_premium_s1", "hqm_spread_10y"] {
            let line = text.lines().find(|l| l.split(',').nth(1) == Some(measure)).unwrap();
            assert_eq!(line.split(',').nth(2), Some(""), "{line}");
        }
    }

    /// A blank cell, an empty s1 and an NA are missing values: an error that names the measure.
    #[test]
    fn a_missing_value_is_an_error_that_names_the_measure() {
        let c = full("novalue");
        let path = year_file(&c.0, 2026, false);
        let text = std::fs::read_to_string(&path).unwrap();
        let line = text.lines().nth(1).unwrap();
        assert!(line.starts_with("02/20/2026,") && line.ends_with(",4.91"), "{line}");
        write(path, &text.replacen(line, line.trim_end_matches("4.91"), 1));
        premium(&c.0, "engine-a", F, F, "", "2026-02-14T02:00:00Z");
        let gsw = c.0.join("rates/gsw_feds200628.csv");
        let t = std::fs::read_to_string(&gsw).unwrap();
        let last = t.lines().last().unwrap().to_string();
        let na = format!("{},NA", last.rsplit_once(',').unwrap().0);
        write(gsw, &t.replace(&last, &na));
        let e = run(&c.0, day(D), load_hqm(&c.0).unwrap(), false, false).unwrap_err();
        for (measure, data_date) in [("ust_30y", D), ("forward_1y_in_9y", D), ("market_premium_s1", F)] {
            assert!(e.contains(&format!("measure {measure}: no value at {data_date}")), "{measure}: {e}");
        }
        let (text, late) = run(&c.0, day(D), load_hqm(&c.0).unwrap(), true, false).unwrap();
        assert_eq!(late.len(), 3, "{late:?}");
        assert!(text.contains(",ust_30y,,percent,"));
        let args: Vec<String> = ["--date", D, "--cache", c.0.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert!(matches!(command(Path::new("/"), &args), Err(CmdError::Data(m)) if m.contains("measure ust_30y")));
    }

    /// The run that a date uses (the store has the case of 2026-12-04, with the same three start days).
    #[test]
    fn a_date_uses_only_the_runs_that_existed_on_it() {
        let c = full("runs");
        premium(&c.0, "engine-w", "2026-11-27", "2026-11-27", "0.04", "2026-11-28T02:00:00Z");
        let friday = "2026-12-04";
        premium(&c.0, "engine-f", friday, friday, "0.01", "2026-12-05T06:20:44Z");
        premium(&c.0, "engine-b", friday, friday, "0.02", "2026-12-12T14:29:28Z");
        premium(&c.0, "engine-0", friday, friday, "0.03", "2026-12-19T02:38:47Z");
        let row = |on: &str| value(&state(&c.0, day(on), load_hqm(&c.0).unwrap(), false).unwrap(), "market_premium_engine").clone();
        let engine = |on: &str| row(on).value.unwrap();
        // No run of 4 December exists on that day: the run of the Friday before.
        assert_eq!(engine("2026-12-04"), "engine-w");
        assert_eq!(engine("2026-12-05"), "engine-f");
        assert_eq!(engine("2026-12-08"), "engine-f");
        assert_eq!(engine("2026-12-12"), "engine-b");
        assert_eq!(engine("2026-12-19"), "engine-0");
        // A run with no meta.json, or with one that does not parse, is never used.
        let dir = |e: &str, f: &str| c.0.join("series/premium").join(e).join(f);
        for (e, f) in [("engine-1", friday), ("engine-2", "2026-12-11")] {
            premium(&c.0, e, f, f, "0.05", "2026-12-12T00:00:00Z");
            std::fs::remove_file(dir(e, f).join("meta.json")).unwrap();
        }
        write(dir("engine-2", "2026-12-11").join("meta.json"), "not JSON");
        assert_eq!(engine("2026-12-19"), "engine-0");
        // A later batch of a newer Friday counts from its own start day only.
        premium(&c.0, "engine-9", "2026-12-11", "2026-12-11", "0.06", "2027-03-01T00:00:00Z");
        assert_eq!(engine("2026-12-19"), "engine-0");
        assert_eq!(engine("2027-03-01"), "engine-9");
        // Equal start times: the lowest engine id.
        premium(&c.0, "engine-3", "2026-12-11", "2026-12-11", "0.07", "2027-03-01T00:00:00Z");
        assert_eq!(engine("2027-03-01"), "engine-3");
        // Before the first stored run there is no premium row, and the late text names the premium.
        assert_eq!(row(F).value, None);
        let e = run(&c.0, day(F), load_hqm(&c.0).unwrap(), false, false).unwrap_err();
        assert!(e.contains(&format!("series market premium: no run that started on or before {F}")), "{e}");
    }

    /// A run of a Friday that says something about its closes: the value of the column `live_closes` and the command.
    fn marked_premium(c: &Cache, engine: &str, friday: &str, started: &str, live: &str, command: &str) {
        let dir = c.0.join("series/premium").join(engine).join(friday);
        write(dir.join("premium.csv"), &format!("friday,anchor,curve_source,curve_date,zero10,s1,n_value,n_list,live_closes\n{friday},{friday},par,{friday},0.05,0.9,416,503,{live}\n"));
        write(dir.join("meta.json"), &format!("{{\"started\":\"{started}\",\"command\":\"{command}\"}}"));
    }

    /// A run that says `yes` in `live_closes` is left out: the output is that of the stored-closes run.
    #[test]
    fn a_run_with_live_closes_in_its_row_is_not_used() {
        let c = full("live-column");
        let before = out(&c);
        for (engine, live) in [("engine-l", "yes"), ("engine-t", "true"), ("engine-1", "1")] {
            marked_premium(&c, engine, F, "2026-02-19T00:00:00Z", live, "fa dcf premium-series");
            marked_premium(&c, engine, D, "2026-02-20T01:00:00Z", live, "fa dcf premium-series");
            assert_eq!(out(&c), before, "{live}");
        }
        // `no` and an empty value are stored closes: such a run is used.
        for (engine, live) in [("engine-n", "no"), ("engine-e", "")] {
            marked_premium(&c, engine, D, "2026-02-20T02:00:00Z", live, "fa dcf premium-series");
            let s = state(&c.0, day(D), load_hqm(&c.0).unwrap(), false).unwrap();
            assert_eq!(value(&s, "market_premium_engine").value.as_deref(), Some(engine));
            std::fs::remove_dir_all(c.0.join("series/premium").join(engine)).unwrap();
        }
    }

    /// The word `--live-closes` in the command of the run is enough.
    #[test]
    fn a_run_with_live_closes_in_its_command_is_not_used() {
        let c = full("live-command");
        let before = out(&c);
        let command = "fa dcf premium-series --out premium.csv --live-closes";
        marked_premium(&c, "engine-l", F, "2026-02-19T00:00:00Z", "", command);
        marked_premium(&c, "engine-l", D, "2026-02-20T01:00:00Z", "", command);
        assert_eq!(out(&c), before);
    }

    /// The mark `"reproducible_from_store": false` in `meta.json` is enough; `true` and no mark are stored closes.
    #[test]
    fn a_run_marked_not_reproducible_is_not_used() {
        let c = full("not-reproducible");
        let before = out(&c);
        let mark = |engine: &str, value: &str| {
            marked_premium(&c, engine, D, "2026-02-20T01:00:00Z", "", "fa dcf premium-series");
            let meta = format!("{{\"started\":\"2026-02-20T01:00:00Z\",\"command\":\"fa dcf premium-series\",\"reproducible_from_store\":{value}}}");
            write(c.0.join("series/premium").join(engine).join(D).join("meta.json"), &meta);
        };
        for (engine, value) in [("engine-f", "false"), ("engine-s", "\"false\"")] {
            mark(engine, value);
            assert_eq!(out(&c), before, "{value}");
        }
        mark("engine-t", "true");
        let s = state(&c.0, day(D), load_hqm(&c.0).unwrap(), false).unwrap();
        assert_eq!(value(&s, "market_premium_engine").value.as_deref(), Some("engine-t"));
    }

    /// `--no-premium`: three empty rows with the reason, not late, also with no premium folder.
    #[test]
    fn no_premium_leaves_the_rows_empty_and_the_run_is_not_late() {
        let c = full("no-premium");
        let normal = out(&c);
        std::fs::remove_dir_all(c.0.join("series")).unwrap();
        let (text, late) = run(&c.0, day(D), load_hqm(&c.0).unwrap(), false, true).unwrap();
        assert!(late.is_empty(), "{late:?}");
        let reason = "no permitted source of closes for the premium (hold of 2026-12-23)";
        let mut want: Vec<String> = normal.lines().filter(|l| !l.contains(",market_premium_")).map(String::from).collect();
        for (measure, unit) in [("market_premium_s1", "decimal per year"), ("market_premium_n_value", "names"), ("market_premium_engine", "engine id")] {
            want.push(format!("{D},{measure},,{unit},,{reason}"));
        }
        assert_eq!(text.lines().collect::<Vec<_>>(), want);
        let args: Vec<String> = ["--date", D, "--no-premium", "--cache", c.0.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert_eq!(command(Path::new("/"), &args).unwrap(), 0);
    }

    /// A late or absent premium with a newer run that was left out says so.
    #[test]
    fn the_late_text_names_a_newer_run_with_live_closes() {
        let words = "a newer run exists but used run-time closes (not permitted)";
        let c = cache("live-late", D, D, D, "2026-02-05");
        let premium_late = |c: &Cache| run(&c.0, day(D), load_hqm(&c.0).unwrap(), false, false).unwrap_err();
        assert!(!premium_late(&c).contains(words));
        // A run that started after D did not exist on D: no words.
        marked_premium(&c, "engine-l", F, "2026-02-21T00:00:00Z", "yes", "");
        assert!(!premium_late(&c).contains(words));
        marked_premium(&c, "engine-l", F, "2026-02-14T00:00:00Z", "yes", "");
        let e = premium_late(&c);
        assert!(e.contains("series market premium: the data of 2026-02-05") && e.contains(words), "{e}");
        // No stored-closes run at all.
        std::fs::remove_dir_all(c.0.join("series/premium/engine-a")).unwrap();
        let e = premium_late(&c);
        assert!(e.contains("series market premium: no run that started") && e.contains(words), "{e}");
        let args: Vec<String> = ["--date", D, "--cache", c.0.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert!(matches!(command(Path::new("/"), &args), Err(CmdError::Data(m)) if m.contains(words)));
    }

    /// `--out` makes the folder and leaves no temporary file.
    #[test]
    fn out_makes_the_folder_and_leaves_no_temporary_file() {
        let c = full("out");
        let dir = c.0.join("new/folder");
        let file = dir.join("state.csv");
        let args: Vec<String> = ["--date", D, "--cache", c.0.to_str().unwrap(), "--out", file.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert_eq!(command(Path::new("/"), &args).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), out(&c));
        let names: Vec<String> = entries(&dir).into_iter().map(|e| e.0).collect();
        assert_eq!(names, ["state.csv"]);
    }

    /// The reader restores the thread switch that it found.
    #[test]
    fn the_cache_only_setting_of_the_thread_is_restored() {
        for earlier in [Some(false), Some(true), None] {
            mapcheck::http::set_cache_only_for_thread(earlier);
            drop(FilesOnly::on());
            assert_eq!(mapcheck::http::cache_only_for_thread(), earlier);
        }
    }

    /// The base label is read from the command line of the run record, not fixed in the code.
    #[test]
    fn the_base_label_comes_from_the_command_of_the_run() {
        let c = full("base");
        let source = |c: &Cache| value(&state(&c.0, day(D), load_hqm(&c.0).unwrap(), false).unwrap(), "market_premium_s1").source.clone();
        // The fixture run record has no command text.
        assert!(source(&c).contains(BASE_UNKNOWN), "{}", source(&c));
        let meta = c.0.join("series/premium/engine-a").join(F).join("meta.json");
        write(meta.clone(), "{\"started\":\"2026-02-14T00:00:00Z\",\"command\":\"fa dcf premium-series --start 2026-02-13 --end 2026-02-13 --out premium.csv\"}");
        assert!(source(&c).contains(BASE_OLD));
        write(meta.clone(), "{\"started\":\"2026-02-14T00:00:00Z\",\"command\":\"fa dcf premium-series --rules base_roll=1 --bridge --out premium.csv\"}");
        assert!(source(&c).contains(BASE_NEW), "{}", source(&c));
        std::fs::remove_file(meta).unwrap();
        assert_eq!(source(&c), "fa dcf premium-series");
    }

    fn command_out(c: &Cache, on: &str, options: &[&str]) -> Result<String, String> {
        let file = c.0.join("out.csv");
        let mut args = vec!["--date", on, "--cache", c.0.to_str().unwrap(), "--out", file.to_str().unwrap()];
        args.extend(options);
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        match command(Path::new("/"), &args) {
            Ok(code) => {
                assert_eq!(code, 0);
                Ok(std::fs::read_to_string(&file).unwrap())
            }
            // `main` gives exit code 65 for this error.
            Err(CmdError::Data(e)) => Err(e),
            Err(CmdError::Usage(e)) => panic!("{e}"),
        }
    }

    /// Driver test 8. The text was written by the code before `--drivers` existed (commit 26198953), from the same made-up cache.
    #[test]
    fn without_drivers_the_output_is_the_output_before_the_option() {
        let c = full("no-drivers");
        assert_eq!(command_out(&c, D, &[]).unwrap(), BEFORE_DRIVERS);
        // The driver files in the cache change nothing.
        crate::macro_test::drivers::tests::write_files(&c.0);
        assert_eq!(command_out(&c, D, &[]).unwrap(), BEFORE_DRIVERS);
    }

    /// Driver test 7. The rows of the command are the output of `drivers::drivers`, after the rows without the option.
    #[test]
    fn the_driver_rows_are_the_output_of_the_module() {
        let c = full("drivers");
        crate::macro_test::drivers::tests::write_files(&c.0);
        let text = command_out(&c, D, &["--drivers"]).unwrap();
        let rows: Vec<&str> = text.strip_prefix(BEFORE_DRIVERS).unwrap().lines().collect();
        // D is 20 February 2026: month t is January 2026.
        let module = crate::macro_test::drivers::drivers(&c.0, day("2026-01-01")).unwrap();
        assert_eq!((rows.len(), module.len()), (7, 7));
        for (line, d) in rows.iter().zip(&module) {
            let f: Vec<&str> = line.split(',').collect();
            assert_eq!(f.len(), 6, "{line}");
            assert_eq!((f[0], f[1], f[3], f[5]), (D, d.measure, d.unit, d.source.as_str()));
            assert_eq!(f[4], d.data_date.map(dates::format).unwrap_or_default());
            match d.value {
                Some(v) => assert!((f[2].parse::<f64>().unwrap() - v).abs() <= 0.00005, "{line}"),
                None => assert_eq!((f[1], f[2]), ("driver_dollar", "")),
            }
        }
        // By hand: ln(110/100) = 0.0953102 and 103/100 - 1.
        assert!(rows[0].starts_with("2026-02-20,driver_growth,0.095310,decimal,2025-12-31,PAYEMS (macro/fred/PAYEMS.csv)"), "{}", rows[0]);
        assert!(rows[1].starts_with("2026-02-20,driver_inflation,0.030000,decimal,2025-12-31,"), "{}", rows[1]);
    }

    /// Driver test 5, the command. At 2026-03-01 month t is February: the driver files end in December 2025.
    #[test]
    fn a_driver_with_no_value_is_late_only_with_the_option() {
        let on = "2026-03-01";
        let c = cache("drivers-late", "2026-02-27", "2026-02-27", "2026-02-27", "2026-02-20");
        crate::macro_test::drivers::tests::write_files(&c.0);
        assert!(command_out(&c, on, &[]).is_ok());
        let e = command_out(&c, on, &["--drivers"]).unwrap_err();
        for id in ["PAYEMS", "CPIAUCNS", "TB3MS", "World Bank crude oil average"] {
            assert!(e.contains(&format!("series {id}: no value for the month 2026-01")), "{id}: {e}");
        }
        let text = command_out(&c, on, &["--drivers", "--allow-late"]).unwrap();
        assert!(text.contains("2026-03-01,driver_growth,,decimal,,series PAYEMS: no value for the month 2026-01\n"), "{text}");
        assert!(text.lines().all(|l| l.split(',').count() == 6), "{text}");
    }

    const BEFORE_DRIVERS: &str = "\
date,measure,value,unit,data_date,source
2026-02-20,ust_3m,4.3100,percent,2026-02-20,U.S. Treasury daily par yield curve
2026-02-20,ust_2y,3.9100,percent,2026-02-20,U.S. Treasury daily par yield curve
2026-02-20,ust_10y,4.4200,percent,2026-02-20,U.S. Treasury daily par yield curve
2026-02-20,ust_30y,4.9100,percent,2026-02-20,U.S. Treasury daily par yield curve
2026-02-20,slope_10y_2y,0.5100,percentage points,2026-02-20,U.S. Treasury daily par yield curve
2026-02-20,slope_10y_3m,0.1100,percentage points,2026-02-20,U.S. Treasury daily par yield curve
2026-02-20,ust_real_5y,1.5100,percent,2026-02-20,U.S. Treasury daily par real yield curve
2026-02-20,ust_real_10y,1.9200,percent,2026-02-20,U.S. Treasury daily par real yield curve
2026-02-20,inflation_gap_5y,2.5000,percent,2026-02-20,U.S. Treasury nominal less real par yield
2026-02-20,inflation_gap_10y,2.5000,percent,2026-02-20,U.S. Treasury nominal less real par yield
2026-02-20,inflation_gap_5y5y,2.5000,percent,2026-02-20,U.S. Treasury nominal less real par yield
2026-02-20,forward_1y_in_1y,4.1000,percent,2026-02-20,Federal Reserve Board GSW curve (feds200628; fitted; coupon-equivalent)
2026-02-20,forward_1y_in_4y,4.1000,percent,2026-02-20,Federal Reserve Board GSW curve (feds200628; fitted; coupon-equivalent)
2026-02-20,forward_1y_in_9y,4.1000,percent,2026-02-20,Federal Reserve Board GSW curve (feds200628; fitted; coupon-equivalent)
2026-02-20,hqm_spread_10y,0.5409,percentage points,2026-01-31,U.S. Treasury HQM 10Y spot less mean UST 10Y par of the month 2026-01
2026-02-20,market_premium_s1,0.035437504474721215,decimal per year,2026-02-13,fa dcf premium-series engine engine-a - base not recorded - run started 2026-02-14
2026-02-20,market_premium_n_value,418,names,2026-02-13,fa dcf premium-series engine engine-a - base not recorded - run started 2026-02-14
2026-02-20,market_premium_engine,engine-a,engine id,2026-02-13,fa dcf premium-series engine engine-a - base not recorded - run started 2026-02-14
";
}
