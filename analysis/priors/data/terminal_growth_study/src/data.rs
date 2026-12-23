//! The companies of the two folders of the store, their predictor at a base year and their later growth. It reads the
//! facts files and the industry codes. It opens no price file.

use financial_analysis::dcf::auto::{Rules, YearData};
use financial_analysis::dcf::auto_cli::load_table;
use financial_analysis::dcf::auto_pit::{load_company_years, model_at};
use financial_analysis::dcf::calibrate::{FadeCell, ProcessTable, GROWTH_LIMITS};
use financial_analysis::dcf::panel::{cache_tickers, company_panel, PanelRow, RuleCounts};
use financial_analysis::dcf::process::PathsSpec;
use mapcheck::registry::Registry;
use mapcheck::run::{facts_path, read_facts};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::path::Path;

/// The least revenue of the base year of the primary sample.
pub const MIN_REVENUE: f64 = 1e9;
/// The frame: a fiscal year of the panel in this range (a 10-K filer of 2010 to 2016).
pub const FRAME: std::ops::RangeInclusive<i32> = 2010..=2016;

#[derive(Clone, Debug)]
pub struct Company {
    pub id: String,
    /// "ticker" or "_cik".
    pub folder: &'static str,
    pub sic: Option<u32>,
    pub rows: Vec<PanelRow>,
    /// The company mean of the growth that the builder gives at the base year.
    pub m: f64,
    pub revenue: f64,
}

#[derive(Default, Debug)]
pub struct Load {
    pub companies: Vec<Company>,
    /// Counts of the companies that leave, by folder and reason.
    pub dropped: BTreeMap<(&'static str, String), usize>,
}

fn json_of(path: &Path) -> Option<serde_json::Value> {
    let bytes = std::fs::read(path).ok()?;
    let mut text = Vec::new();
    if path.extension().is_some_and(|e| e == "gz") {
        flate2::read::GzDecoder::new(&bytes[..]).read_to_end(&mut text).ok()?;
    } else {
        text = bytes;
    }
    serde_json::from_slice(&text).ok()
}

fn number(v: &serde_json::Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// The SIC code: the list of earnings reports of a ticker folder, else the filing list of the SEC.
fn sic_of(dir: &Path) -> Option<u32> {
    ["sec_8k_earnings.json", "submissions.json.gz", "submissions.json"].iter().find_map(|f| json_of(&dir.join(f)).and_then(|j| number(&j["sic"]))).map(|n| n as u32).filter(|n| *n > 0)
}

pub struct Tables {
    pub table: ProcessTable,
    pub fade: Vec<FadeCell>,
}

pub fn tables(path: &Path) -> Tables {
    let (table, fade) = load_table(path).expect("table");
    Tables { table, fade }
}

/// The company mean at the base year from the years up to the base year. The builder reads `years[..=b]` only.
pub fn predictor(name: &str, years: &[YearData], b: usize, t: &Tables) -> Result<f64, String> {
    let m = model_at(name, years, b, &t.table, &t.fade, &Rules::default()).map_err(|r| {
        let s = format!("{r:?}");
        format!("builder: {}", s.split(['(', ' ', '{']).next().unwrap_or(""))
    })?;
    let spec = PathsSpec::from_toml(&m.toml).map_err(|_| "model file".to_string())?;
    Ok(spec.process["growth"].target.mean())
}

/// The row of the fiscal year `y`; of two rows with one label, the row that is in sequence.
pub fn row_of(rows: &[PanelRow], y: i32) -> Option<&PanelRow> {
    rows.iter().filter(|r| r.year == y).max_by_key(|r| r.prev_ok)
}

/// The growth of the fiscal year `y`: in sequence, and inside the limits of a growth value of the repository (the limits of
/// the history of the builder and of the calibration).
pub fn growth_of(rows: &[PanelRow], y: i32) -> Option<f64> {
    row_of(rows, y).and_then(|r| r.growth).filter(|g| *g > GROWTH_LIMITS.0 && *g < GROWTH_LIMITS.1)
}

enum One {
    Keep(String, Company),
    Drop(&'static str, String),
    Outside,
}

fn one(registry: &Registry, cache: &Path, name: &str, folder: &'static str, base: i32, growths: i32, t: &Tables) -> One {
    let Some(path) = facts_path(cache, name) else { return One::Outside };
    let Ok(facts) = read_facts(&path) else { return One::Drop(folder, "facts not read".into()) };
    let mut counts = RuleCounts::default();
    let Some(panel) = company_panel(registry, name, &facts, &mut counts) else { return One::Outside };
    let rows = panel.rows;
    if panel.template != "standard" || !rows.iter().any(|r| FRAME.contains(&r.year)) {
        return One::Outside;
    }
    // revenue at the base year, then `growths` growth values in sequence up to it
    let Some(at) = row_of(&rows, base) else { return One::Outside };
    if at.revenue < MIN_REVENUE {
        return One::Outside;
    }
    if !(0..growths).all(|k| row_of(&rows, base - k).is_some_and(|r| r.prev_ok)) {
        return One::Drop(folder, "no full history".into());
    }
    let Some((_, years)) = load_company_years(registry, cache, name, &[]) else { return One::Drop(folder, "no years".into()) };
    let Some(b) = years.iter().position(|y| y.end == at.end) else { return One::Drop(folder, "base year not found".into()) };
    let m = match predictor(name, &years, b, t) {
        Ok(m) => m,
        Err(why) => return One::Drop(folder, why),
    };
    // the company number of the SEC (one company with two tickers is one company)
    let id = json_of(&path).and_then(|j| number(&j["cik"])).map_or_else(|| format!("name:{name}"), |n| format!("{n:010}"));
    let revenue = at.revenue;
    let sic = sic_of(&cache.join(name));
    One::Keep(id.clone(), Company { id, folder, sic, rows, m, revenue })
}

/// The primary sample at a base year, from the ticker folders and then from `_cik`.
pub fn load(store: &Path, base: i32, growths: i32, t: &Tables) -> Load {
    let registry = Registry::embedded().expect("registry");
    let mut out = Load::default();
    let mut seen: HashSet<String> = HashSet::new();
    for (folder, cache) in [("ticker", store.to_path_buf()), ("_cik", store.join("_cik"))] {
        let names = cache_tickers(&cache).expect("folder");
        let found: Vec<One> = names.par_iter().map(|n| one(&registry, &cache, n, folder, base, growths, t)).collect();
        for x in found {
            match x {
                One::Keep(id, c) => {
                    if seen.insert(id) {
                        out.companies.push(c);
                    } else {
                        *out.dropped.entry((folder, "second entry of one company".into())).or_default() += 1;
                    }
                }
                One::Drop(f, why) => *out.dropped.entry((f, why)).or_default() += 1,
                One::Outside => {}
            }
        }
    }
    out
}
