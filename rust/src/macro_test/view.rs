//! `fa macro view`: the economics view engine, version 1, layer A only (the SPF level).
//! Design (frozen at 3982324, records R1 to R4): `analysis/macro/2026-11-21-view-engine-design.md`.
//!
//! - Survey of t: the latest first-quarter survey whose release date is on or before t (rule 1.1).
//! - ERP_A(t) = median STOCK10 - GSW10 at the release date (points per year); Growth_A(t) = RGDP10 + CPI10 (rule 1).
//! - A window D1 to D2 is covered when a release date falls after D1 and on or before D2, and a survey is out
//!   at D1 (rules 2.2 to 2.4). A window that is not covered gives EMPTY values and the source "no release".
//! - Units: the file has decimals per year (SPF points / 100).
//!
//! GSW10 is the column SVENY10 of `rates/gsw_feds200628.csv` (store copy, read as a file, never downloaded). The yield is
//! continuously compounded. Source: the header block of the Board file `feds200628.csv` ("Zero-coupon yield,
//! Continuously Compounded,SVENYXX"), as copied in the test fixture of `forwards.rs`, and docs/HIDDEN-ASSUMPTIONS.md
//! #58. The real file is not in this checkout, so the header itself was not read here. The return form of STOCK10 is
//! open (design rule 7): ERP_A may mix two units.
//! A survey whose last GSW10 row is more than 10 days before the release is left out (R4.2); an older survey fills its place.
//!
//! The design does not say which windows the command writes. This command takes them from the caller (`--windows FILE`).
//! The split of the plug (design rule 6.6, last item) belongs to the reader of Fundamental Research (`fa dcf attribute --common file --common-file FILE`, record R4.1).
//!
//! The command reads files only. It starts no download and sends no order.

use super::data::{fmt_date, parse_date};
use super::CmdError;
use crate::market::spf::{self, Row};
use std::path::{Path, PathBuf};

pub const HEADER: &str = "date,d1,erp_change,growth_change,source,growth_parts";
pub const SOURCE_SPF: &str = "spf";
pub const SOURCE_NONE: &str = "no release";
/// The allowed values of the column `source`.
pub const SOURCES: [&str; 2] = [SOURCE_SPF, SOURCE_NONE];

pub const USAGE: &str = "\
fa macro view --windows FILE [--cache DIR] [--out FILE]

Economics view engine, version 1, layer A (SPF level). Design: analysis/macro/2026-11-21-view-engine-design.md.
  --windows FILE  CSV, one window each line: d1,date (YYYY-MM-DD, D1 before D2; a header line is allowed)
  --cache DIR     data store, default data/raw: macro/spf/medianLevel_<date>.xlsx (newest), macro/spf/spf-release-dates_<date>.txt
                  (newest), rates/gsw_feds200628.csv (SVENY10, continuously compounded). Nothing is downloaded.
  --out FILE      write the CSV there (default: standard output)
Output header: date,d1,erp_change,growth_change,source,growth_parts. The changes are decimals per year (0.0040 = 0.40 points).
source is 'spf' or 'no release' (then the changes are empty, never 0). A reading of the market, not a cause, not a trade signal.";

/// The level of one survey, known from its release date. SPF points per year.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub release: i64,
    pub rgdp10: f64,
    pub cpi10: f64,
    pub stock10: f64,
    /// GSW10 at the release date, in points (percent per year).
    pub gsw10_points: f64,
    /// Calendar days from the last GSW10 row on or before the release to the release (R4.2).
    pub gsw_gap_days: i64,
}

/// A survey is left out when the last GSW10 row is more than this many calendar days before the release (R4.2).
pub const GSW_MAX_GAP_DAYS: i64 = 10;

impl Level {
    pub fn erp_points(&self) -> f64 {
        self.stock10 - self.gsw10_points
    }
    pub fn growth_points(&self) -> f64 {
        self.rgdp10 + self.cpi10
    }
}

/// The last GSW10 row on or before `day`: (its day, value in decimals).
pub fn gsw_last(days: &[i64], values: &[f64], day: i64) -> Option<(i64, f64)> {
    let n = days.partition_point(|&d| d <= day);
    n.checked_sub(1).map(|i| (days[i], values[i]))
}

/// The levels, sorted by release date, from the Q1 rows of `fa spf show`. A row with a bound instead of a published
/// release date, a missing RGDP10, CPI10 or STOCK10, or no GSW10 on or before the release is left out; the count of
/// the left-out rows is the second value.
pub fn levels(rows: &[Row], gsw_days: &[i64], gsw_values: &[f64]) -> (Vec<Level>, usize) {
    let mut out = Vec::new();
    let mut skipped = 0;
    for (_, v, date, bound) in rows {
        let release = parse_date(date).ok();
        let ok = (!bound).then_some(()).and(release).zip(v[0]).zip(v[1]).zip(v[2]);
        let Some((((release, rgdp10), cpi10), stock10)) = ok else {
            skipped += 1;
            continue;
        };
        let Some((gday, g)) = gsw_last(gsw_days, gsw_values, release).filter(|&(gd, _)| release - gd <= GSW_MAX_GAP_DAYS) else {
            skipped += 1;
            continue;
        };
        out.push(Level { release, rgdp10, cpi10, stock10, gsw10_points: g * 100.0, gsw_gap_days: release - gday });
    }
    out.sort_by_key(|l| l.release);
    (out, skipped)
}

/// The survey of `t`: the latest release on or before `t` (rule 1.1). `levels` is sorted by release.
pub fn survey_at(levels: &[Level], t: i64) -> Option<&Level> {
    levels.iter().rev().find(|l| l.release <= t)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewRow {
    pub date: i64,
    pub d1: i64,
    /// Decimals per year; None = EMPTY.
    pub erp_change: Option<f64>,
    pub growth_change: Option<f64>,
    pub source: &'static str,
    pub growth_parts: String,
}

fn num(x: f64) -> String {
    format!("{x:?}")
}

/// One window (rules 2.1 to 2.4).
pub fn view_row(levels: &[Level], d1: i64, d2: i64) -> ViewRow {
    let empty = ViewRow { date: d2, d1, erp_change: None, growth_change: None, source: SOURCE_NONE, growth_parts: String::new() };
    if !levels.iter().any(|l| l.release > d1 && l.release <= d2) {
        return empty;
    }
    let (Some(a), Some(b)) = (survey_at(levels, d1), survey_at(levels, d2)) else { return empty };
    // Round the change in points first, then divide: 0.40 points is 0.0040.
    let dec = |pts: f64| (pts * 1e8).round() / 1e8 / 100.0;
    ViewRow {
        date: d2,
        d1,
        erp_change: Some(dec(b.erp_points() - a.erp_points())),
        growth_change: Some(dec(b.growth_points() - a.growth_points())),
        source: SOURCE_SPF,
        growth_parts: format!("RGDP10 {} + CPI10 {}", num(b.rgdp10), num(b.cpi10)),
    }
}

pub fn csv(rows: &[ViewRow]) -> String {
    let mut s = format!("{HEADER}\n");
    for r in rows {
        let f = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.8}"));
        s += &format!("{},{},{},{},{},{}\n", fmt_date(r.date), fmt_date(r.d1), f(r.erp_change), f(r.growth_change), r.source, r.growth_parts);
    }
    s
}

/// The windows file: `d1,date` on each line (exactly two fields). The first non-empty line is a header only
/// when neither of its fields is a date; a line with one bad date is an error, never a skipped header.
pub fn parse_windows(text: &str) -> Result<Vec<(i64, i64)>, String> {
    let mut out = Vec::new();
    let mut first = true;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let is_first = first;
        first = false;
        let p: Vec<&str> = line.split(',').map(str::trim).collect();
        if p.len() != 2 {
            return Err(format!("windows line {}: want d1,date (two fields)", i + 1));
        }
        match (parse_date(p[0]), parse_date(p[1])) {
            (Ok(a), Ok(b)) if a < b => out.push((a, b)),
            (Ok(_), Ok(_)) => return Err(format!("windows line {}: d1 must be before date", i + 1)),
            (Err(_), Err(_)) if is_first => {}
            _ => return Err(format!("windows line {}: bad date", i + 1)),
        }
    }
    if out.is_empty() {
        return Err("the windows file has no window".into());
    }
    Ok(out)
}

/// All windows; the second value is the number of covered windows.
pub fn build(levels: &[Level], windows: &[(i64, i64)]) -> (Vec<ViewRow>, usize) {
    let rows: Vec<ViewRow> = windows.iter().map(|&(a, b)| view_row(levels, a, b)).collect();
    let covered = rows.iter().filter(|r| r.source == SOURCE_SPF).count();
    (rows, covered)
}

/// The count line on stderr (design rule 2.5).
pub fn summary_line(windows: usize, covered: usize, used: usize, left_out: usize) -> String {
    format!("fa: windows {windows} | covered {covered} | surveys used {used} | surveys left out {left_out}")
}

/// The gap line of one survey on stderr (R4.2).
pub fn gap_line(l: &Level) -> String {
    format!("fa: survey {} GSW10 gap {} days", fmt_date(l.release), l.gsw_gap_days)
}

fn resolve(repo: &Path, p: &str) -> PathBuf {
    let p = PathBuf::from(p);
    if p.is_absolute() {
        p
    } else {
        repo.join(p)
    }
}

pub fn command(repo: &Path, a: &[String]) -> Result<i32, CmdError> {
    use CmdError::{Data, Usage};
    if a.iter().any(|x| x == "-h" || x == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let (mut windows, mut cache, mut out) = (None, "data/raw".to_string(), None);
    let mut i = 0;
    while i < a.len() {
        let slot = match a[i].as_str() {
            "--windows" => &mut windows,
            "--out" => &mut out,
            "--cache" => {
                let v = a.get(i + 1).filter(|v| !v.starts_with("--")).ok_or_else(|| Usage("--cache needs a value".into()))?;
                cache = v.clone();
                i += 2;
                continue;
            }
            x => return Err(Usage(if x.starts_with('-') { format!("unknown flag '{x}'") } else { format!("unexpected argument '{x}'") })),
        };
        let v = a.get(i + 1).filter(|v| !v.starts_with("--")).ok_or_else(|| Usage(format!("{} needs a value", a[i])))?;
        *slot = Some(v.clone());
        i += 2;
    }
    let windows = windows.ok_or_else(|| Usage("view needs --windows FILE".into()))?;
    let cache = resolve(repo, &cache);
    let read = |p: &Path| std::fs::read(p).map_err(|e| Data(format!("cannot read {}: {e} (this command downloads nothing)", p.display())));
    let wtext = String::from_utf8(read(&resolve(repo, &windows))?).map_err(|_| Data("windows file is not UTF-8".into()))?;
    let wins = parse_windows(&wtext).map_err(Data)?;
    let dir = spf::spf_dir(&cache);
    let xlsx = spf::newest(&dir, "medianLevel_", ".xlsx").ok_or_else(|| Data(format!("no medianLevel_*.xlsx in {}", dir.display())))?;
    let rel = spf::newest(&dir, "spf-release-dates_", ".txt").ok_or_else(|| Data(format!("no spf-release-dates_*.txt in {}", dir.display())))?;
    let rel_text = String::from_utf8(read(&rel)?).map_err(|_| Data("release dates file is not UTF-8".into()))?;
    let rows = spf::q1_rows(&read(&xlsx)?, Some(&rel_text)).map_err(Data)?;
    // The store copy only: `forwards::load` can download, so it is not used here.
    let gsw_path = cache.join("rates").join("gsw_feds200628.csv");
    let gsw_text = String::from_utf8(read(&gsw_path)?).map_err(|_| Data("GSW file is not UTF-8".into()))?;
    let gsw = crate::forwards::parse_gsw(&gsw_text).map_err(Data)?;
    let (gd, gv) = gsw.history("SVENY10").map_err(Data)?;
    let (levels, skipped) = levels(&rows, &gd, &gv);
    for l in &levels {
        eprintln!("{}", gap_line(l));
    }
    let (view, covered) = build(&levels, &wins);
    let text = csv(&view);
    match out {
        Some(o) => {
            let o = resolve(repo, &o);
            std::fs::write(&o, &text).map_err(|e| Data(format!("cannot write {}: {e}", o.display())))?;
            println!("wrote {}", o.display());
        }
        None => print!("{text}"),
    }
    eprintln!("{}", summary_line(view.len(), covered, levels.len(), skipped));
    Ok(0)
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
