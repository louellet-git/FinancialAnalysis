//! `fa dcf walkforward`: the walk-forward test of the automatic model (ticket `T-20261130-m2-walkforward`; design
//! `analysis/priors/walk_forward_design_2026-11-30.md`, sections 2 to 4, phase 1). One command, one page, no network, no agent.
//!
//! For each cut year `Y`:
//! 1. The parameter table is estimated from the facts FILED on or before 31 December of `Y` (`CompanyFacts::filed_up_to`), for all
//!    companies of the universe of that date. No price, no return and no value over price enters the table.
//! 2. The observations are the 10-K filings of the year `Y + 1`. The date is the filing date. The facts are those filed on or before
//!    that day (the vintage; a later restatement does not enter). The price is the close of the first trading day after the filing.
//! 3. For each observation: the model value (the P50 and the quantiles), the three rival ratios, the price returns at 1 and 3 years,
//!    and the band row of `fa dcf pit` (the real values come from the facts of today).
//!
//! The parts S, P, H, B, V1, V2 and V3 of the design are computed on the rows and written to the page. The poison run
//! (every fact filed after the date times 1,000, every price after the date times 3) runs inside the command and must give the same rows.
//!
//! The universe is a trait (`UniverseSource`). Today it is the list of tickers of today (`TodayList`): the page says SURVIVOR BIAS and
//! the part S fails. The universe of each date with the companies that left (ticket M1) plugs in here.
//!
//! Limits: the store has no dividends (price returns); no exit data (M1); no data before the first filings of the store.

use super::auto::*;
use super::auto_pit::{base_years, coverage, company_observations, PitObs, PitParams, Series as PitSeries};
use super::calib_report::fade_cells;
use super::calibrate::{estimate_table, FadeCell, FadeFile, ProcessTable, TableMeta};
use super::panel::{bucket, company_panel, CompanyPanel, RuleCounts};
use super::auto_returns::{beta_reset, beta_warning, close_on_or_after, days_of, model_dist, spearman, ModelDist, RetParams, MIN_YEAR_OBS};
use super::wf_stats::{newey_west, percentile_of, shuffle_in_groups, two_way_slope, z_ranks, Clustered, Nw, Slope};
use super::DcfError;
use crate::portfolio::strategies::{ratios, template_of_facts, years_of_facts, Ratios};
use mapcheck::facts::CompanyFacts;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};

type R<T> = Result<T, DcfError>;

/// The design file that holds the pass rules (pre-registration). The page prints its commit.
pub const DESIGN_FILE: &str = "analysis/priors/walk_forward_design_2026-11-30.md";
/// A cut whose scored filings are all before this date was seen when the defaults were chosen ("not blind").
pub const DESIGN_DATE: &str = "2026-11-30";
/// The log of the blind read of record (one line for each read: date, cuts, git blob hash of the design file, code commit). A second read of
/// the same cuts under the same design file is refused (Quality and Risk, 2026-12-02).
pub const BLIND_READ_LOG: &str = "analysis/priors/blind_read_log.tsv";

#[cfg(test)]
thread_local! {
    /// The number of calls of `evaluate` in this test thread (a test shows that `--counts-only` never calls it).
    pub static EVAL_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// What the guard knows about the key of a read: the blob of the design file, and the other blobs that the log holds for the same cuts
/// (a design file that was edited since an earlier read gives a NEW key; the page of version 6 says so loudly).
#[derive(Debug, Clone, PartialEq)]
pub struct BlindKey {
    pub blob: String,
    pub other_blobs: Vec<String>,
}

/// Write the line of the blind read of record of `cuts` under the design file `design_file` (the key is the git blob of that file), or
/// refuse when the log has a read under the same blob that shares ANY start year with `cuts` (not only the same list: a read of 2012 to
/// 2014 after a read of 2012 to 2015 reads a year again). It runs before any store read, so a run that fails later still
/// counts as the read. Version 5 uses `DESIGN_FILE`; version 6 uses its own design file (PR 426 guard, key of the file of the version).
pub fn record_blind_read_for(repo: &Path, design_file: &str, cuts: &[i32]) -> R<BlindKey> {
    let design = git(repo, &["hash-object", &repo.join(design_file).to_string_lossy()])
        .ok_or_else(|| DcfError(format!("the design file {design_file} cannot be hashed: no blind read without it")))?;
    let key = cuts.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",");
    let log = repo.join(BLIND_READ_LOG);
    let text = std::fs::read_to_string(&log).unwrap_or_default();
    if let Some(line) = text.lines().find(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        f.len() >= 3 && f[2] == design && f[1].split(',').any(|y| y.trim().parse::<i32>().is_ok_and(|y| cuts.contains(&y)))
    }) {
        return Err(DcfError(format!("the blind read of record of the cuts {key} under this design file shares a start year with a read made before ({}: {line}); a second read is refused", log.display())));
    }
    let other_blobs: Vec<String> = text.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        (f.len() >= 3 && f[1] == key && f[2] != design).then(|| f[2].to_string())
    }).collect();
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir).map_err(|e| DcfError(format!("{}: {e}", dir.display())))?;
    }
    let code = git(repo, &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let head = if text.is_empty() { "date\tcuts\tdesign file blob\tcode commit\n" } else { "" };
    let line = format!("{head}{}\t{key}\t{design}\t{code}\n", mapcheck::dates::format(mapcheck::dates::today()));
    use std::io::Write as _;
    std::fs::OpenOptions::new().create(true).append(true).open(&log).and_then(|mut f| f.write_all(line.as_bytes())).map_err(|e| DcfError(format!("{}: {e}", log.display())))?;
    Ok(BlindKey { blob: design, other_blobs })
}

/// The blind read of version 5 (the key is the blob of `DESIGN_FILE`).
pub fn record_blind_read(repo: &Path, cuts: &[i32]) -> R<()> {
    record_blind_read_for(repo, DESIGN_FILE, cuts).map(|_| ())
}
/// Paths of the value model of each observation (as `fa dcf returns`) and of the band model (as `fa dcf pit`).
pub const VALUE_PATHS: usize = 1000;
pub const BAND_PATHS: usize = 2000;
/// The seed of the models and of the placebo (design, part H).
pub const SEED: u64 = 7;
/// The factor of the poison run on the facts filed after the date, and on the prices after the date.
pub const POISON_FACTS: f64 = 1000.0;
pub const POISON_PRICES: f64 = 3.0;
/// Pass rules of the design, section 4.
pub const T_MIN: f64 = 2.0;
pub const BAND_CELLS_MIN: f64 = 0.80;
pub const V2_CUTS_MIN: f64 = 0.60;
/// A filing more than this many days after the end of its last fiscal year is not an observation (an amendment of an old year).
pub const MAX_FILING_LAG: i64 = 400;
/// The classes of the first lines of the page.
pub const CLASSES: [&str; 8] = ["standard", "bank", "insurer", "utility", "real estate", "miner", "fund", "other"];

pub const USAGE: &str = "\
fa dcf walkforward --cuts Y1..Y2 --cache DIR [--tickers-file FILE] [--out PAGE] [--limit N]
  The walk-forward test of the automatic model (design: analysis/priors/walk_forward_design_2026-11-30.md, sections 2 to 4).
  For each cut year Y: the parameter table from the facts filed on or before 31 December of Y; the observations are the 10-K
  filings of Y + 1 (date = filing date, the facts of that day, the price of the first trading day after it); the rank of
  P50 / price against the later price returns; the rivals (free cash flow, earnings and book value over the market value);
  the bands of `fa dcf pit`; the poison run; the placebo. One page (stdout and --out). No network, no agent.
  --cuts Y1..Y2      the cut years (for example 2017..2023); one year: Y
  --cache DIR        the data store (default <repo>/data/raw)
  --tickers-file F   the list of tickers of today (default: all tickers of the store). It is the universe until the universe
                     of each date (ticket M1) exists: the page says SURVIVOR BIAS and the total is FAIL
  --out PAGE         write the page to this file
  --limit N          the first N tickers only (a quick check)
  --placebo-seeds N  placebo runs for each placebo (seeds 1 to N; default 500, the number of the design; a smaller number is for a quick check)
  --placebo-csv F    write one CSV row a seed and a placebo (kind cut or persistent: mean, t in four forms, V2 and V3 forms)
  --counts-only      print the counts table only: no poison run, no B, H or V is computed or printed (for cuts that must stay unseen)
  --version6 --counts-only --cuts-file F   the float table of design version 6: the counts of each start year only (universe rule, model, proxy, the two
                     upper float thirds, the size floor line)
  --version6 --blind-read-of-record --placebo-runs N --cuts-file F   the one logged read of the float table (key: the version 6 design file):
                     V1 on the two upper float thirds with both exit bounds, S, P, H, B, the TOTAL. N (the placebo runs for the critical
                     values) is required and has no default. Any other use of --version6 is refused
  --blind-read-of-record  the one read of record of the blind table: logged in analysis/priors/blind_read_log.tsv, refused a second time
                     for the same cuts and design file. Without it or --counts-only, a blind cut (2014 or before, or scored after the
                     design date) is refused before any store read";

// ---------------------------------------------------------------------------------------------
// The universe (the hook of ticket M1)
// ---------------------------------------------------------------------------------------------

/// The companies of the test, by cut. The universe of each date with the companies that left plugs in here.
pub trait UniverseSource: Sync {
    /// A name for the page.
    fn label(&self) -> String;
    /// `true`: every cut has the companies that left (part S). `false`: the names of today.
    fn survivorship_free(&self) -> bool;
    /// The tickers that can be listed on 31 December of `cut`. A ticker with no facts filed by then is not counted.
    fn tickers_at(&self, cut: i32) -> Vec<String>;
    /// The companies that left after `cut`, by reason (`None`: no exit data).
    fn leavers_after(&self, _cut: i32) -> Option<Vec<(String, usize)>> {
        None
    }
}

/// The list of tickers of today for every cut. It has survivor bias on purpose.
pub struct TodayList {
    pub name: String,
    pub tickers: Vec<String>,
}

impl UniverseSource for TodayList {
    fn label(&self) -> String {
        format!("{} (tickers of today)", self.name)
    }
    fn survivorship_free(&self) -> bool {
        false
    }
    fn tickers_at(&self, _cut: i32) -> Vec<String> {
        self.tickers.clone()
    }
}

// ---------------------------------------------------------------------------------------------
// The inputs of one company (facts only; no price)
// ---------------------------------------------------------------------------------------------

/// One 10-K filing of a scored year: the fiscal years as the facts showed them on the filing day.
#[derive(Debug, Clone)]
pub struct ObsInput {
    pub cut: i32,
    pub filed: String,
    pub template: String,
    pub years: Vec<YearData>,
}

/// What the facts of one company give, for all cuts.
#[derive(Debug, Clone, Default)]
pub struct CompanyInput {
    pub ticker: String,
    /// The first annual filing date (`None`: none).
    pub first_filing: Option<String>,
    /// The facts have no us-gaap part (a foreign filer): the model does not read them.
    pub no_gaap: bool,
    /// The panel of the facts filed on or before 31 December of the cut, by cut.
    pub panels: BTreeMap<i32, CompanyPanel>,
    pub obs: Vec<ObsInput>,
    /// The fiscal years of the facts of today (the real values of the band test).
    pub final_years: Vec<YearData>,
}

/// The last day of a cut year.
pub fn cut_end(cut: i32) -> String {
    format!("{cut}-12-31")
}

/// A copy of the facts with every fact filed after `cutoff` times `factor` (the poison of the point-in-time test).
pub fn poisoned_after(f: &CompanyFacts, cutoff: &str, factor: f64) -> CompanyFacts {
    use mapcheck::facts::Concept;
    let facts = f
        .facts
        .iter()
        .map(|(ns, m)| {
            let m = m
                .iter()
                .map(|(name, c)| {
                    let units = c
                        .units
                        .iter()
                        .map(|(u, v)| {
                            let v = v
                                .iter()
                                .map(|fact| {
                                    let mut x = fact.clone();
                                    if x.filed.as_deref().and_then(|d| d.get(..10)).is_some_and(|d| d > cutoff) {
                                        x.val = x.val.map(|v| v * factor);
                                    }
                                    x
                                })
                                .collect();
                            (u.clone(), v)
                        })
                        .collect();
                    (name.clone(), Concept { units })
                })
                .collect();
            (ns.clone(), m)
        })
        .collect();
    CompanyFacts { cik: f.cik.clone(), entity_name: f.entity_name.clone(), facts }
}

/// The facts as of `cutoff`: the facts filed on or before it. With `poison`, the facts filed after it are changed first.
pub fn facts_as_of(facts: &CompanyFacts, cutoff: &str, poison: Option<f64>) -> CompanyFacts {
    match poison {
        None => facts.filed_up_to(cutoff),
        Some(factor) => poisoned_after(facts, cutoff, factor).filed_up_to(cutoff),
    }
}

/// The panel of a company for the table of cut `cut`: only the fiscal years whose facts were filed on or before 31 December of `cut`.
pub fn panel_at(registry: &Registry, ticker: &str, facts: &CompanyFacts, cut: i32, poison: Option<f64>) -> Option<CompanyPanel> {
    company_panel(registry, ticker, &facts_as_of(facts, &cut_end(cut), poison), &mut RuleCounts::default())
}

/// The observations of one company for one cut: each annual filing of the year `cut + 1` with a new last fiscal year. An amendment
/// of a year that an earlier filing already gave is not an observation.
pub fn observations_of(registry: &Registry, ticker: &str, facts: &CompanyFacts, cut: i32, splits: &[crate::market::splits::Split], to: &str, poison: Option<f64>) -> Vec<ObsInput> {
    let dates = facts.annual_filing_dates();
    let (lo, hi) = (format!("{}-01-01", cut + 1), format!("{}-12-31", cut + 1));
    let first = dates.partition_point(|d| d.as_str() < lo.as_str());
    let end_at = |d: &str| years_of_facts(registry, ticker, &facts_as_of(facts, d, poison), splits, to).last().map(|y| y.end.clone());
    let mut prev_end = first.checked_sub(1).and_then(|i| end_at(&dates[i]));
    let mut out = Vec::new();
    for d in dates.iter().filter(|d| d.as_str() >= lo.as_str() && d.as_str() <= hi.as_str()) {
        let view = facts_as_of(facts, d, poison);
        let years = years_of_facts(registry, ticker, &view, splits, to);
        let Some(base) = years.last().map(|y| y.end.clone()) else { continue };
        if prev_end.as_deref().is_some_and(|p| p >= base.as_str()) {
            continue; // an amendment: no new fiscal year
        }
        prev_end = Some(base.clone());
        let lag = mapcheck::dates::parse(d).zip(mapcheck::dates::parse(base.get(..10).unwrap_or(""))).map(|(f, e)| f - e);
        if lag.is_none_or(|l| !(0..=MAX_FILING_LAG).contains(&l)) {
            continue;
        }
        out.push(ObsInput { cut, filed: d.clone(), template: template_of_facts(registry, &view).unwrap_or_else(|| "standard".into()), years });
    }
    out
}

/// The inputs of one company from the store (`None`: no facts file).
pub fn load_company(registry: &Registry, cache: &Path, ticker: &str, cuts: &[i32], splits: &[crate::market::splits::Split], poison: Option<f64>) -> Option<CompanyInput> {
    let facts = mapcheck::run::read_facts(&mapcheck::run::facts_path(cache, ticker)?).ok()?;
    Some(company_of_facts(registry, cache, ticker, &facts, cuts, splits, poison))
}

/// The inputs of a company from a facts file that is not in a ticker folder (version 6: a company that left has no ticker; the store keeps
/// its facts in `_cik/<CIK10>/company_facts.json.gz`). `name` stands for the ticker (it keys the splits, so a name with no split row gets none).
pub fn load_company_file(registry: &Registry, cache: &Path, name: &str, file: &Path, cuts: &[i32], splits: &[crate::market::splits::Split], poison: Option<f64>) -> Option<CompanyInput> {
    let facts = mapcheck::run::read_facts(file).ok()?;
    Some(company_of_facts(registry, cache, name, &facts, cuts, splits, poison))
}

/// The inputs of a company from its facts (the body of `load_company`, shared with `load_company_file`).
pub fn company_of_facts(registry: &Registry, cache: &Path, ticker: &str, facts: &CompanyFacts, cuts: &[i32], splits: &[crate::market::splits::Split], poison: Option<f64>) -> CompanyInput {
    let mut c = CompanyInput { ticker: ticker.to_string(), first_filing: facts.annual_filing_dates().first().cloned(), ..Default::default() };
    if !facts.has_us_gaap() {
        c.no_gaap = true;
        return c;
    }
    let to = super::share_basis::to_for(cache, ticker, splits);
    for cut in cuts {
        if let Some(p) = panel_at(registry, ticker, facts, *cut, poison) {
            c.panels.insert(*cut, p);
        }
        c.obs.extend(observations_of(registry, ticker, facts, *cut, splits, &to, poison));
    }
    c.final_years = years_of_facts(registry, ticker, facts, splits, &to);
    c
}

// ---------------------------------------------------------------------------------------------
// The table of each cut and the model of each observation
// ---------------------------------------------------------------------------------------------

/// The parameter table of one cut.
#[derive(Debug, Clone)]
pub struct CutTable {
    pub table: ProcessTable,
    pub fade: Vec<FadeCell>,
    pub companies: usize,
}

impl CutTable {
    /// The text of the table and of the fade cells (to compare two runs).
    pub fn text(&self) -> String {
        format!("{}\n{}", self.table.to_toml().unwrap_or_default(), FadeFile { fade: self.fade.clone() }.to_toml().unwrap_or_default())
    }
}

/// The table of each cut from the panels of the inputs. Only the facts filed by the end of the cut enter; no price.
pub fn tables_of(inputs: &[CompanyInput], cuts: &[i32]) -> BTreeMap<i32, CutTable> {
    cuts.par_iter()
        .map(|cut| {
            let mut companies: Vec<CompanyPanel> = inputs.iter().filter_map(|c| c.panels.get(cut).cloned()).collect();
            companies.sort_by(|a, b| a.ticker.cmp(&b.ticker));
            let cells = estimate_table(&companies, 2);
            let fade = fade_cells(&companies, &cells);
            let meta = TableMeta { date: String::new(), command: format!("estimated from the facts filed on or before {}", cut_end(*cut)), companies: companies.len(), company_years: companies.iter().map(|c| c.rows.len()).sum(), growth_observations: 0, note: String::new() };
            (*cut, CutTable { table: ProcessTable { meta, cell: cells }, fade, companies: companies.len() })
        })
        .collect()
}

/// The value of one observation.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    pub dist: ModelDist,
    /// P50 over the price.
    pub ratio: f64,
    pub ratios: Ratios,
    pub size: usize,
    /// The price returns (no dividends) one and three years after the price day (`None`: no price then).
    pub r1: Option<f64>,
    pub r3: Option<f64>,
    /// The excess returns (design version 4): the return less the equal-weight return of all scored names of the same cut over the
    /// same window. Set by `add_excess`.
    pub x1: Option<f64>,
    pub x3: Option<f64>,
}

/// One observation: a 10-K filing of a scored year.
#[derive(Debug, Clone, PartialEq)]
pub struct ObsRow {
    pub ticker: String,
    pub cut: i32,
    pub filed: String,
    pub class: &'static str,
    /// The first trading day after the filing and its close.
    pub price: Option<(i64, f64)>,
    /// Why there is no value (`None` with a value).
    pub refusal: Option<&'static str>,
    pub value: Option<Value>,
    /// The band row of `fa dcf pit` (the real values are those of today).
    pub band: Option<PitObs>,
}

/// A price file: `(date, close)`.
pub type Series = Vec<(String, f64)>;
/// The prices of a ticker (`None`: no price file).
pub type PriceSource<'a> = &'a (dyn Fn(&str) -> Option<Series> + Sync);
/// A signal of a point: the P50 over the price, or a rival ratio.
type Pick = fn(&Pt) -> Option<f64>;

/// The class of a template for the page.
pub fn class_of(template: &str) -> &'static str {
    match template {
        "standard" => "standard",
        "bank" => "bank",
        "insurer" => "insurer",
        "utility" => "utility",
        "reit" => "real estate",
        "fund" => "fund",
        _ => "other",
    }
}

/// What the models need besides the inputs of a company.
pub struct Run<'a> {
    pub tables: &'a BTreeMap<i32, CutTable>,
    pub rules: &'a Rules,
    pub curves: Option<&'a crate::forwards::Dataset>,
    pub index: Option<&'a [(String, f64)]>,
    /// The poison run: the prices after the price day are multiplied (the model must not read them).
    pub poison_prices: Option<f64>,
}

fn poison_series(series: &[(String, f64)], after: &str, factor: f64) -> Vec<(String, f64)> {
    series.iter().map(|(d, c)| (d.clone(), if d.get(..10).unwrap_or("") > after { c * factor } else { *c })).collect()
}

/// The rows of one company. `series` is its price file, as `(date, close)`.
pub fn rows_of(c: &CompanyInput, series: Option<&[(String, f64)]>, run: &Run) -> Vec<ObsRow> {
    let days = series.map(days_of).unwrap_or_default();
    c.obs
        .iter()
        .filter_map(|o| {
            let tab = run.tables.get(&o.cut)?;
            let class = class_of(&o.template);
            let fday = mapcheck::dates::parse(&o.filed)?;
            let price = close_on_or_after(&days, fday + 1, 7);
            let mut row = ObsRow { ticker: c.ticker.clone(), cut: o.cut, filed: o.filed.clone(), class, price, refusal: None, value: None, band: None };
            let standard = o.template == "standard";
            if standard {
                row.band = band_row(c, o, tab, run);
            }
            let Some((d0, p0)) = price else {
                row.refusal = Some("no price after the filing");
                return Some(row);
            };
            if !standard {
                row.refusal = Some("class has no model in this test");
                return Some(row);
            }
            let as_of = mapcheck::dates::format(d0);
            let p = RetParams { table: &tab.table, fade: &tab.fade, rules: run.rules, curves: run.curves, index: None, lag: 0, paths: VALUE_PATHS, seed: SEED };
            let poisoned;
            let (stock, market): (&[(String, f64)], Option<Series>) = match (run.poison_prices, series) {
                (Some(f), Some(s)) => {
                    poisoned = poison_series(s, &as_of, f);
                    (&poisoned, run.index.map(|m| poison_series(m, &as_of, f)))
                }
                (_, s) => (s.unwrap_or(&[]), run.index.map(<[_]>::to_vec)),
            };
            let p = RetParams { index: market.as_deref(), ..p };
            let Some(dist) = model_dist(&c.ticker, &o.years, &as_of, p0, stock, &p) else {
                row.refusal = Some("the model refuses the company");
                return Some(row);
            };
            let ratio = dist.p50 / p0;
            if !(ratio.is_finite() && dist.p50 > 0.0) {
                row.refusal = Some("the model value is not above 0");
                return Some(row);
            }
            let later = |years_after: i64| close_on_or_after(&days, d0 + 365 * years_after + years_after / 4, 7).map(|(_, close)| close / p0 - 1.0);
            row.value = Some(Value { dist, ratio, ratios: ratios(o.years.last()?, p0, run.rules.shares_latest), size: bucket(dist.base_revenue), r1: later(1), r3: later(3), x1: None, x3: None });
            Some(row)
        })
        .collect()
}

/// The band row of one observation: the model of the vintage, the real values of the three fiscal years after it from the facts of
/// today. It reuses `fa dcf pit` (`company_observations`) on the years of the vintage followed by the later years of today.
pub fn band_row(c: &CompanyInput, o: &ObsInput, tab: &CutTable, run: &Run) -> Option<PitObs> {
    let base_end = o.years.last()?.end.clone();
    let mut syn = o.years.clone();
    syn.extend(c.final_years.iter().filter(|y| y.end > base_end).take(super::auto_pit::HORIZON).cloned());
    let label = base_years(&syn).into_iter().find(|(i, _, _)| *i == o.years.len() - 1)?.1;
    let p = PitParams { rules: run.rules, paths: BAND_PATHS, seed: SEED, min_year: Some(label), max_year: Some(label) };
    company_observations(&c.ticker, &syn, &tab.table, &tab.fade, &p).into_iter().next()
}

/// The rows of all companies, in parallel, sorted by (cut, ticker, filing date).
pub fn compute(inputs: &[CompanyInput], prices: PriceSource, run: &Run) -> Vec<ObsRow> {
    let mut rows: Vec<ObsRow> = inputs
        .par_iter()
        .flat_map(|c| {
            let series = prices(&c.ticker);
            rows_of(c, series.as_deref(), run)
        })
        .collect();
    rows.sort_by(|a, b| (a.cut, a.ticker.as_str(), a.filed.as_str()).cmp(&(b.cut, b.ticker.as_str(), b.filed.as_str())));
    add_excess(&mut rows, prices);
    rows
}

/// The days of the end of the return window: `d0 + 365 h + h / 4` (as `rows_of`).
fn window_end(d0: i64, h: i64) -> i64 {
    d0 + 365 * h + h / 4
}

/// The excess returns (design version 4). For each valued row and horizon `h` (1 and 3 years): the return of the company less the
/// equal-weight return of all scored (valued) names of the same cut over the SAME window, from the entry day of this company to its end
/// day (each name: the first close on or after each day, at most 7 days later; a name with no close is left out). `None` with fewer than
/// 10 names in the mean, or no return of the company.
pub fn add_excess(rows: &mut [ObsRow], prices: PriceSource) {
    let tickers: BTreeSet<&str> = rows.iter().filter(|r| r.value.is_some()).map(|r| r.ticker.as_str()).collect();
    let days: HashMap<String, Vec<(i64, f64)>> = tickers.par_iter().filter_map(|t| Some((t.to_string(), days_of(&prices(t)?)))).collect();
    let mut by_cut: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        if r.value.is_some() && days.contains_key(&r.ticker) {
            by_cut.entry(r.cut).or_default().push(i);
        }
    }
    let rows_ref: &[ObsRow] = rows;
    let out: Vec<(usize, Option<f64>, Option<f64>)> = by_cut
        .values()
        .flat_map(|idx| idx.iter().map(move |i| (idx, *i)))
        .collect::<Vec<_>>()
        .par_iter()
        .map(|(idx, i)| {
            let r = &rows_ref[*i];
            let (Some((d0, _)), Some(v)) = (r.price, r.value.as_ref()) else { return (*i, None, None) };
            let ex = |h: i64, own: Option<f64>| -> Option<f64> {
                let own = own?;
                let end = window_end(d0, h);
                let ews: Vec<f64> = idx
                    .iter()
                    .filter_map(|j| {
                        let d = &days[&rows_ref[*j].ticker];
                        let (_, c0) = close_on_or_after(d, d0, 7)?;
                        let (_, c1) = close_on_or_after(d, end, 7)?;
                        Some(c1 / c0 - 1.0)
                    })
                    .collect();
                (ews.len() >= 10).then(|| own - ews.iter().sum::<f64>() / ews.len() as f64)
            };
            (*i, ex(1, v.r1), ex(3, v.r3))
        })
        .collect();
    for (i, x1, x3) in out {
        if let Some(v) = rows[i].value.as_mut() {
            v.x1 = x1;
            v.x3 = x3;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Part P: the poison run
// ---------------------------------------------------------------------------------------------

/// The result of the poison run: the same rows and the same tables, or the list of the differences.
#[derive(Debug, Clone, PartialEq)]
pub struct PoisonResult {
    pub rows: usize,
    pub tables: usize,
    pub differences: Vec<String>,
}

impl PoisonResult {
    pub fn pass(&self) -> bool {
        self.differences.is_empty() && self.rows > 0
    }
}

/// Compare the run with the poison run: the tables of each cut and the rows (Debug text, so a NaN equals a NaN).
pub fn compare_poison(a_tables: &BTreeMap<i32, CutTable>, a: &[ObsRow], b_tables: &BTreeMap<i32, CutTable>, b: &[ObsRow]) -> PoisonResult {
    let mut differences = Vec::new();
    for (cut, t) in a_tables {
        if b_tables.get(cut).map(CutTable::text) != Some(t.text()) {
            differences.push(format!("table of cut {cut}"));
        }
    }
    if a.len() != b.len() {
        differences.push(format!("{} rows against {} rows", a.len(), b.len()));
    }
    for (x, y) in a.iter().zip(b) {
        if format!("{x:?}") != format!("{y:?}") {
            differences.push(format!("row {} {} filed {}", x.ticker, x.cut, x.filed));
        }
    }
    PoisonResult { rows: a.len(), tables: a_tables.len(), differences }
}

// ---------------------------------------------------------------------------------------------
// The parts V1, V2, V3, H and B
// ---------------------------------------------------------------------------------------------

/// A valued observation with the numbers that the parts use.
#[derive(Debug, Clone, PartialEq)]
pub struct Pt {
    pub cut: i32,
    pub company: usize,
    pub day: i64,
    pub ratio: f64,
    pub fcf_yield: Option<f64>,
    pub earnings_yield: Option<f64>,
    pub book_to_price: Option<f64>,
    pub r1: Option<f64>,
    pub r3: Option<f64>,
}

/// The valued observations as points. A company has one number for all cuts (a cluster of the company).
pub fn points(rows: &[ObsRow], excess: bool) -> Vec<Pt> {
    let mut ids: HashMap<&str, usize> = HashMap::new();
    rows.iter()
        .filter_map(|r| {
            let v = r.value.as_ref()?;
            let n = ids.len();
            let company = *ids.entry(r.ticker.as_str()).or_insert(n);
            Some(Pt {
                cut: r.cut,
                company,
                day: mapcheck::dates::parse(&r.filed)?,
                ratio: v.ratio,
                fcf_yield: v.ratios.fcf_yield,
                earnings_yield: v.ratios.earnings_yield,
                book_to_price: v.ratios.book_to_price,
                r1: if excess { v.x1 } else { v.r1 },
                r3: if excess { v.x3 } else { v.r3 },
            })
        })
        .collect()
}

/// The lags of the Newey-West error for a horizon of `h` years: `h` (the overlap needs `h - 1`; one more because the filings of a
/// cut year are spread over months).
pub fn nw_lags(h: usize) -> usize {
    h
}

/// The signal and the return of the points of one cut (both present), in the order of the points.
#[derive(Debug, Clone)]
pub struct CutVec {
    pub cut: i32,
    pub sig: Vec<f64>,
    pub ret: Vec<f64>,
    pub day: Vec<i64>,
    pub company: Vec<usize>,
}

/// The cuts with at least `MIN_YEAR_OBS` points that have both numbers.
pub fn cut_vecs(pts: &[Pt], cuts: &[i32], sig: &dyn Fn(&Pt) -> Option<f64>, ret: &dyn Fn(&Pt) -> Option<f64>) -> Vec<CutVec> {
    cuts.iter()
        .filter_map(|cut| {
            let mut v = CutVec { cut: *cut, sig: vec![], ret: vec![], day: vec![], company: vec![] };
            for p in pts.iter().filter(|p| p.cut == *cut) {
                if let (Some(s), Some(r)) = (sig(p), ret(p)) {
                    v.sig.push(s);
                    v.ret.push(r);
                    v.day.push(p.day);
                    v.company.push(p.company);
                }
            }
            (v.sig.len() >= MIN_YEAR_OBS).then_some(v)
        })
        .collect()
}

/// The rank correlation of a cut.
pub fn rho(v: &CutVec) -> Option<f64> {
    spearman(&v.sig, &v.ret)
}

/// Part V1: the mean rank correlation over the cuts with its error bars. The pass rule reads the placebo (see `evaluate`).
#[derive(Debug, Clone)]
pub struct V1 {
    pub per_cut: Vec<(i32, usize, f64)>,
    pub mean: f64,
    pub nw: Option<Nw>,
    pub cluster: Option<Slope>,
}

/// The two-way cluster slope of the z-ranks of the cut vectors: the mean of the rank correlations weighted by the points.
fn cluster_slope(cvs: &[CutVec]) -> Option<Slope> {
    let mut obs = Vec::new();
    for v in cvs {
        let (x, y) = (z_ranks(&v.sig), z_ranks(&v.ret));
        for i in 0..x.len() {
            obs.push(Clustered { x: x[i], y: y[i], year: v.cut as usize, company: v.company[i] });
        }
    }
    two_way_slope(&obs)
}

pub fn v1(cvs: &[CutVec], horizon: usize) -> V1 {
    let per_cut: Vec<(i32, usize, f64)> = cvs.iter().filter_map(|v| Some((v.cut, v.sig.len(), rho(v)?))).collect();
    let rhos: Vec<f64> = per_cut.iter().map(|x| x.2).collect();
    let mean = if rhos.is_empty() { f64::NAN } else { rhos.iter().sum::<f64>() / rhos.len() as f64 };
    V1 { per_cut, mean, nw: newey_west(&rhos, nw_lags(horizon)), cluster: cluster_slope(cvs) }
}

/// The plain t of the mean over `x` (sample standard deviation, n - 1).
pub fn plain_t(x: &[f64]) -> Option<f64> {
    let n = x.len();
    if n < 3 {
        return None;
    }
    let m = x.iter().sum::<f64>() / n as f64;
    let sd = (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n as f64 - 1.0)).sqrt();
    (sd > 0.0).then(|| m / (sd / (n as f64).sqrt()))
}

/// The number of placebo runs of each placebo (design version 5): seeds 1 to 500.
pub const PLACEBO_RUNS: usize = 500;
/// The seed of the permutation of the persistent placebo and of the swaps of the paired null of V3 (the run seed is added).
const PERSISTENT_SEED: u64 = 1_000_003;
const SWAP_SEED: u64 = 7_000_001;

/// One placebo run: the statistics that the conditions of V1, V2 and V3 read, and the reports.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceboRow {
    pub seed: u64,
    /// V1 form: mean rank correlation with the 3-year excess return over the cuts, and its t in four forms.
    pub mean: f64,
    pub nw3: Option<f64>,
    pub nw0: Option<f64>,
    pub plain: Option<f64>,
    pub cluster: Option<f64>,
    /// V2 form (1 year): share of cuts with a positive excess of the top quintile, mean excess, Newey-West t.
    pub v2_share: f64,
    pub v2_mean: f64,
    pub v2_t: Option<f64>,
    /// V3 form against each rival (paired null: the score and the rival swapped with probability 1/2): mean difference, Newey-West t.
    pub v3: [(f64, Option<f64>); 3],
}

/// The points with P50 / price permuted inside each cut, over the SAMPLE of the statistic under test only (`in_sample`: the points
/// with a 3-year return for H and V1, with a 1-year return for V2): the placebo of the cut. A point outside the sample keeps its
/// score, and never gives it to a point of the sample. The values are taken in point order, the order of `cut_vecs`, so the
/// permutation of a seed is the permutation of the v4 code (`shuffle_cut` of commit 07e436e) on the V1 sample.
pub fn shuffled_points(pts: &[Pt], cuts: &[i32], seed: u64, in_sample: &dyn Fn(&Pt) -> bool) -> Vec<Pt> {
    let mut out = pts.to_vec();
    for cut in cuts {
        let idx: Vec<usize> = (0..pts.len()).filter(|i| pts[*i].cut == *cut && in_sample(&pts[*i])).collect();
        let vals: Vec<f64> = idx.iter().map(|i| pts[*i].ratio).collect();
        let sh = shuffle_in_groups(&vals, &vec![i64::from(*cut); vals.len()], seed);
        for (k, i) in idx.iter().enumerate() {
            out[*i].ratio = sh[k];
        }
    }
    out
}

/// The persistent placebo (design version 5, condition 3): ONE permutation of the company identities for all cuts. The score of a
/// company in a cut is the score of its partner in that cut; a company whose partner has no point in the cut drops out of the cut.
/// The returns stay with the company. The score path of each company is kept (a persistent score stays persistent). Only the points of
/// the sample of the statistic under test (`in_sample`) take part: a company outside the sample, or whose partner is outside it,
/// drops out of that cut.
pub fn persistent_points(pts: &[Pt], cuts: &[i32], seed: u64, in_sample: &dyn Fn(&Pt) -> bool) -> Vec<Pt> {
    let ids: Vec<usize> = pts.iter().map(|p| p.company).collect::<BTreeSet<_>>().into_iter().collect();
    let order = shuffle_in_groups(&ids.iter().map(|i| *i as f64).collect::<Vec<_>>(), &vec![0; ids.len()], PERSISTENT_SEED + seed);
    let partner: HashMap<usize, usize> = ids.iter().zip(&order).map(|(c, q)| (*c, *q as usize)).collect();
    let score: HashMap<(i32, usize), f64> = pts.iter().filter(|p| in_sample(p)).map(|p| ((p.cut, p.company), p.ratio)).collect();
    pts.iter()
        .filter(|p| cuts.contains(&p.cut) && in_sample(p))
        .filter_map(|p| {
            let r = *score.get(&(p.cut, *partner.get(&p.company)?))?;
            Some(Pt { ratio: r, ..p.clone() })
        })
        .collect()
}

/// The rival signals of part V3 (name, picker).
pub fn rivals() -> [(&'static str, Pick); 3] {
    [("free cash flow yield", |p| p.fcf_yield), ("earnings yield", |p| p.earnings_yield), ("book to price", |p| p.book_to_price)]
}

/// The swap of the paired null of V3: `true` swaps the score and the rival of this point. Inside each cut a coin for each company
/// (the persistent placebo: one coin for each company, the same in all cuts).
fn swap_coin(seed: u64, rival: usize, p: &Pt, persistent: bool) -> bool {
    let key = if persistent { p.company as u64 } else { ((p.cut as u64) << 32) ^ p.company as u64 };
    crate::ratemodels::rng::Rng::for_path(SWAP_SEED + seed * 8 + rival as u64, key).next_u64() & 1 == 1
}

/// The placebo rows for the seeds 1 to `runs`. `persistent`: the persistent placebo (one permutation of the company identities for all
/// cuts), else the placebo of the cut (a shuffle inside each cut). V1 and V2 read the shuffled score. V3 reads the paired null: the
/// score and the rival swapped with probability 1/2 (no shuffle). Only the seed changes between runs; the models are not run again.
pub fn placebo_rows(pts: &[Pt], cuts: &[i32], runs: usize, persistent: bool) -> Vec<PlaceboRow> {
    placebo_rows_from(pts, cuts, 1, runs, persistent)
}

/// The placebo rows for the seeds `first_seed` to `first_seed + runs - 1` (`placebo_rows` is the case `first_seed` = 1). A second caller
/// that pools runs over several sets of points uses distinct seed ranges, so that no two runs share a permutation or a swap coin.
pub fn placebo_rows_from(pts: &[Pt], cuts: &[i32], first_seed: u64, runs: usize, persistent: bool) -> Vec<PlaceboRow> {
    (first_seed..first_seed + runs as u64)
        .into_par_iter()
        .map(|seed| {
            // the shuffle group is the sample of each statistic: the 3-year points for H and V1, the 1-year points for V2
            let r3s: &dyn Fn(&Pt) -> bool = &|p: &Pt| p.r3.is_some();
            let r1s: &dyn Fn(&Pt) -> bool = &|p: &Pt| p.r1.is_some();
            let place = |f: &dyn Fn(&Pt) -> bool| if persistent { persistent_points(pts, cuts, seed, f) } else { shuffled_points(pts, cuts, seed, f) };
            let sp3 = place(r3s);
            let sp1 = place(r1s);
            let cvs = cut_vecs(&sp3, cuts, &|p| Some(p.ratio), &|p| p.r3);
            let r: Vec<f64> = cvs.iter().filter_map(rho).collect();
            let mean = r.iter().sum::<f64>() / r.len().max(1) as f64;
            let two = v2(&sp1, cuts, 1);
            let rv = rivals();
            let mut v3r = [(f64::NAN, None); 3];
            for (k, (name, f)) in rv.iter().enumerate() {
                let x = v3_with(pts, cuts, name, f, 3, Some(&|p: &Pt| swap_coin(seed, k, p, persistent)));
                v3r[k] = (x.mean_diff, x.nw.map(|n| n.t));
            }
            PlaceboRow { seed, mean, nw3: newey_west(&r, 3).map(|n| n.t), nw0: newey_west(&r, 0).map(|n| n.t), plain: plain_t(&r), cluster: cluster_slope(&cvs).map(|c| c.t), v2_share: two.share_positive, v2_mean: two.mean_excess, v2_t: two.nw.map(|n| n.t), v3: v3r }
        })
        .collect()
}

/// The CSV of the placebo rows (one row a seed and a kind; an empty cell is a missing t).
pub fn placebo_csv(cut_rows: &[PlaceboRow], persistent_rows: &[PlaceboRow]) -> String {
    let f = |x: f64| if x.is_finite() { format!("{x:.6}") } else { String::new() };
    let o = |x: Option<f64>| x.map_or(String::new(), f);
    let mut out = String::from("kind,seed,mean_rank_corr,nw_t_lag3,nw_t_lag0,plain_t,cluster_t,v2_share_positive,v2_mean_excess,v2_nw_t,v3_fcf_diff,v3_fcf_nw_t,v3_earnings_diff,v3_earnings_nw_t,v3_book_diff,v3_book_nw_t\n");
    for (kind, rows) in [("cut", cut_rows), ("persistent", persistent_rows)] {
        for r in rows {
            let _ = writeln!(
                out,
                "{kind},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                r.seed, f(r.mean), o(r.nw3), o(r.nw0), o(r.plain), o(r.cluster), f(r.v2_share), f(r.v2_mean), o(r.v2_t), f(r.v3[0].0), o(r.v3[0].1), f(r.v3[1].0), o(r.v3[1].1), f(r.v3[2].0), o(r.v3[2].1)
            );
        }
    }
    out
}

/// A placebo statistic of one run.
type RunStat = fn(&PlaceboRow) -> Option<f64>;

/// One statistic with its placebo distributions and the critical value (design version 5): the larger of the two 95th percentiles.
#[derive(Debug, Clone, PartialEq)]
pub struct StatRow {
    pub name: String,
    /// The real value (`None`: no value).
    pub real: Option<f64>,
    /// 5th, 50th and 95th percentile of the placebo of the cut and of the persistent placebo.
    pub cut_q: [f64; 3],
    pub pers_q: [f64; 3],
    /// The larger of the two 95th percentiles.
    pub crit: f64,
    /// A condition of a pass rule (`false`: a report).
    pub condition: bool,
}

impl StatRow {
    /// The real value is above the critical value.
    pub fn above(&self) -> bool {
        self.real.is_some_and(|r| self.crit.is_finite() && r > self.crit)
    }
}

fn quantiles(x: &[f64]) -> [f64; 3] {
    if x.is_empty() {
        [f64::NAN; 3]
    } else {
        [percentile_of(x, 5.0), percentile_of(x, 50.0), percentile_of(x, 95.0)]
    }
}

pub fn stat_row(name: &str, real: Option<f64>, cut: &[PlaceboRow], pers: &[PlaceboRow], get: RunStat, condition: bool) -> StatRow {
    let col = |rows: &[PlaceboRow]| rows.iter().filter_map(get).filter(|v| v.is_finite()).collect::<Vec<f64>>();
    let (cut_q, pers_q) = (quantiles(&col(cut)), quantiles(&col(pers)));
    let crit = if cut_q[2].is_nan() || pers_q[2].is_nan() { f64::NAN } else { cut_q[2].max(pers_q[2]) };
    StatRow { name: name.to_string(), real, cut_q, pers_q, crit, condition }
}

/// Part H (design version 5): the centre of the placebo of the cut over the runs.
#[derive(Debug, Clone, PartialEq)]
pub struct HResult {
    pub runs: usize,
    /// The mean of the placebo means, their standard deviation, and the standard error (sd over the square root of the runs).
    pub mean: f64,
    pub sd: f64,
    pub se: f64,
    pub pass: bool,
    /// The run of seed 7, a report row: the mean and the Newey-West t.
    pub seed7: Option<(f64, Option<f64>)>,
}

/// H: the mean of the placebo means is inside 2 standard errors of 0.
pub fn h_result(rows: &[PlaceboRow]) -> HResult {
    let m: Vec<f64> = rows.iter().map(|r| r.mean).filter(|x| x.is_finite()).collect();
    let n = m.len();
    let mean = m.iter().sum::<f64>() / n.max(1) as f64;
    let sd = (m.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n.saturating_sub(1).max(1) as f64).sqrt();
    let se = sd / (n.max(1) as f64).sqrt();
    HResult { runs: n, mean, sd, se, pass: n >= 2 && mean.abs() <= 2.0 * se, seed7: rows.iter().find(|r| r.seed == SEED).map(|r| (r.mean, r.nw3)) }
}

/// The parts V1, V2 and V3 and H with the placebo critical values for a set of cuts (design version 5).
#[derive(Debug, Clone)]
pub struct Evaluation {
    pub cuts: Vec<i32>,
    pub runs: usize,
    pub h: HResult,
    pub v1: V1,
    pub v2: V2,
    pub v3: Vec<V3>,
    /// The statistics: V1 mean, V1 Newey-West t, V1 cluster t, V2 t, V3 t for each rival (conditions), then reports.
    pub stats: Vec<StatRow>,
    pub cut_rows: Vec<PlaceboRow>,
    pub pers_rows: Vec<PlaceboRow>,
}

impl Evaluation {
    pub fn v1_pass(&self) -> bool {
        self.v1.mean > 0.0 && self.stats[0].above() && self.stats[1].above() && self.stats[2].above()
    }
    pub fn v2_pass(&self) -> bool {
        self.v2.share_positive >= V2_CUTS_MIN && self.v2.mean_excess > 0.0 && self.stats[3].above()
    }
    /// For each rival: the mean difference is above 0 and the paired t is above the critical value.
    pub fn v3_beaten(&self) -> Vec<bool> {
        self.v3.iter().enumerate().map(|(k, v)| v.mean_diff > 0.0 && self.stats[4 + k].above()).collect()
    }
    pub fn v3_pass(&self) -> bool {
        self.v3_beaten().iter().all(|b| *b)
    }
}

/// Evaluate the cuts: the real statistics on `pts`, the two placebos of `runs` runs each, the critical values, H. The cost is the placebo
/// runs only (no model run).
pub fn evaluate(pts: &[Pt], cuts: &[i32], runs: usize) -> Evaluation {
    #[cfg(test)]
    EVAL_CALLS.with(|c| c.set(c.get() + 1));
    let cv3 = cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r3);
    let (r1, r2) = (v1(&cv3, 3), v2(pts, cuts, 1));
    let r3: Vec<V3> = rivals().iter().map(|(n, f)| v3(pts, cuts, n, f, 3)).collect();
    let cut_rows = placebo_rows(pts, cuts, runs, false);
    let pers_rows = placebo_rows(pts, cuts, runs, true);
    let (c, p) = (&cut_rows[..], &pers_rows[..]);
    let mut stats = vec![
        stat_row("V1 mean rank correlation", Some(r1.mean), c, p, |r| Some(r.mean), true),
        stat_row("V1 Newey-West t (3 lags)", r1.nw.map(|n| n.t), c, p, |r| r.nw3, true),
        stat_row("V1 two-way cluster t", r1.cluster.map(|x| x.t), c, p, |r| r.cluster, true),
        stat_row("V2 Newey-West t (1 lag)", r2.nw.map(|n| n.t), c, p, |r| r.v2_t, true),
    ];
    let v3_get: [RunStat; 3] = [|r| r.v3[0].1, |r| r.v3[1].1, |r| r.v3[2].1];
    for (k, v) in r3.iter().enumerate() {
        stats.push(stat_row(&format!("V3 paired Newey-West t, {}", v.rival), v.nw.map(|n| n.t), c, p, v3_get[k], true));
    }
    stats.push(stat_row("V1 Newey-West t (0 lags), a report", None, c, p, |r| r.nw0, false));
    stats.push(stat_row("V1 plain t over the cuts, a report", None, c, p, |r| r.plain, false));
    Evaluation { cuts: cuts.to_vec(), runs, h: h_result(c), v1: r1, v2: r2, v3: r3, stats, cut_rows, pers_rows }
}

/// Part V2: the top quintile of P50 / price against the equal weight of the scored names of the same cut, at one year.
#[derive(Debug, Clone)]
pub struct V2 {
    /// (cut, points, mean return of the top quintile, mean return of all, excess)
    pub per_cut: Vec<(i32, usize, f64, f64, f64)>,
    pub share_positive: f64,
    pub mean_excess: f64,
    pub nw: Option<Nw>,
}

pub fn v2(pts: &[Pt], cuts: &[i32], horizon: usize) -> V2 {
    let ret = |p: &Pt| if horizon == 1 { p.r1 } else { p.r3 };
    let mut per_cut = Vec::new();
    for cut in cuts {
        let set: Vec<&Pt> = pts.iter().filter(|p| p.cut == *cut && ret(p).is_some()).collect();
        if set.len() < MIN_YEAR_OBS {
            continue;
        }
        let r = super::auto_returns::ranks(&set.iter().map(|p| p.ratio).collect::<Vec<_>>());
        let n = set.len() as f64;
        let top: Vec<f64> = set.iter().zip(&r).filter(|(_, rk)| ((**rk - 0.5) / n * 5.0).floor() as usize >= 4).filter_map(|(p, _)| ret(p)).collect();
        let all: Vec<f64> = set.iter().filter_map(|p| ret(p)).collect();
        if top.is_empty() {
            continue;
        }
        let (t, a) = (top.iter().sum::<f64>() / top.len() as f64, all.iter().sum::<f64>() / all.len() as f64);
        per_cut.push((*cut, set.len(), t, a, t - a));
    }
    let ex: Vec<f64> = per_cut.iter().map(|x| x.4).collect();
    let mean_excess = if ex.is_empty() { f64::NAN } else { ex.iter().sum::<f64>() / ex.len() as f64 };
    let share_positive = if ex.is_empty() { f64::NAN } else { ex.iter().filter(|x| **x > 0.0).count() as f64 / ex.len() as f64 };
    let nw = newey_west(&ex, nw_lags(horizon));
    V2 { per_cut, share_positive, mean_excess, nw }
}

/// Part V3: P50 / price against one rival, on the same names and dates, cut by cut.
#[derive(Debug, Clone)]
pub struct V3 {
    pub rival: &'static str,
    /// (cut, points, rho of P50 / price, rho of the rival, difference)
    pub per_cut: Vec<(i32, usize, f64, f64, f64)>,
    pub mean_diff: f64,
    pub nw: Option<Nw>,
}

pub fn v3(pts: &[Pt], cuts: &[i32], rival: &'static str, pick: &dyn Fn(&Pt) -> Option<f64>, horizon: usize) -> V3 {
    v3_with(pts, cuts, rival, pick, horizon, None)
}

/// V3 with the paired null: `swap` says for each point whether the score and the rival swap places (`None`: the real statistic).
pub fn v3_with(pts: &[Pt], cuts: &[i32], rival: &'static str, pick: &dyn Fn(&Pt) -> Option<f64>, horizon: usize, swap: Option<&dyn Fn(&Pt) -> bool>) -> V3 {
    let ret = |p: &Pt| if horizon == 1 { p.r1 } else { p.r3 };
    let mut per_cut = Vec::new();
    for cut in cuts {
        let set: Vec<(&Pt, f64, f64)> = pts.iter().filter(|p| p.cut == *cut).filter_map(|p| Some((p, pick(p)?, ret(p)?))).collect();
        if set.len() < MIN_YEAR_OBS {
            continue;
        }
        let r: Vec<f64> = set.iter().map(|x| x.2).collect();
        let sw: Vec<bool> = set.iter().map(|x| swap.is_some_and(|f| f(x.0))).collect();
        let score: Vec<f64> = set.iter().zip(&sw).map(|(x, s)| if *s { x.1 } else { x.0.ratio }).collect();
        let other: Vec<f64> = set.iter().zip(&sw).map(|(x, s)| if *s { x.0.ratio } else { x.1 }).collect();
        let (Some(a), Some(b)) = (spearman(&score, &r), spearman(&other, &r)) else { continue };
        per_cut.push((*cut, set.len(), a, b, a - b));
    }
    let d: Vec<f64> = per_cut.iter().map(|x| x.4).collect();
    let mean_diff = if d.is_empty() { f64::NAN } else { d.iter().sum::<f64>() / d.len() as f64 };
    let nw = newey_west(&d, nw_lags(horizon));
    V3 { rival, per_cut, mean_diff, nw }
}

/// A report with no pass rule: V1 with the signal and the return ranked inside each filing month of each cut (the part of the
/// rank correlation that comes from the date of the filing goes out). Per cut: the mean of the products of the z-ranks of the
/// points of the groups with 5 or more points. Returns (cut, points, correlation) and the mean over the cuts with its Newey-West t.
pub fn v1_month_neutral(pts: &[Pt], cuts: &[i32], horizon: usize) -> (Vec<(i32, usize, f64)>, f64, Option<Nw>) {
    let mut per_cut = Vec::new();
    for cut in cuts {
        let mut groups: BTreeMap<String, Vec<&Pt>> = BTreeMap::new();
        for p in pts.iter().filter(|p| p.cut == *cut && if horizon == 1 { p.r1.is_some() } else { p.r3.is_some() }) {
            groups.entry(mapcheck::dates::format(p.day).get(..7).unwrap_or("").to_string()).or_default().push(p);
        }
        let (mut sum, mut n) = (0.0, 0usize);
        for g in groups.values().filter(|g| g.len() >= 5) {
            let x = z_ranks(&g.iter().map(|p| p.ratio).collect::<Vec<_>>());
            let y = z_ranks(&g.iter().map(|p| if horizon == 1 { p.r1 } else { p.r3 }.unwrap_or(0.0)).collect::<Vec<_>>());
            sum += x.iter().zip(&y).map(|(a, b)| a * b).sum::<f64>();
            n += g.len();
        }
        if n >= MIN_YEAR_OBS {
            per_cut.push((*cut, n, sum / n as f64));
        }
    }
    let r: Vec<f64> = per_cut.iter().map(|x| x.2).collect();
    let mean = if r.is_empty() { f64::NAN } else { r.iter().sum::<f64>() / r.len() as f64 };
    (per_cut, mean, newey_west(&r, nw_lags(horizon)))
}

/// One cell of part B: cut by series by horizon.
#[derive(Debug, Clone, PartialEq)]
pub struct BandCell {
    pub cut: i32,
    pub series: &'static str,
    pub horizon: usize,
    pub n: usize,
    /// Below P10, inside P10 to P90, above P90, in percent.
    pub shares: [f64; 3],
    pub ok: bool,
}

/// The T1 band rule: inside 75% to 85%, each tail 5% to 15%.
pub fn band_ok(s: &[f64; 3]) -> bool {
    (75.0..=85.0).contains(&s[1]) && (5.0..=15.0).contains(&s[0]) && (5.0..=15.0).contains(&s[2])
}

/// The cells of part B: the rows of record (revenue, and free cash flow of the model definition, all companies of the standard
/// template) for each cut that has at least `MIN_YEAR_OBS` band rows.
pub fn band_cells(rows: &[ObsRow], cuts: &[i32]) -> Vec<BandCell> {
    let mut out = Vec::new();
    for cut in cuts {
        let obs: Vec<PitObs> = rows.iter().filter(|r| r.cut == *cut).filter_map(|r| r.band.clone()).collect();
        for (s, name) in [(PitSeries::Revenue, "revenue"), (PitSeries::Fcff, "free cash flow")] {
            for h in 0..super::auto_pit::HORIZON {
                let c = coverage(&obs, s, h, &|_| true);
                if c.n >= MIN_YEAR_OBS {
                    let shares = c.shares();
                    out.push(BandCell { cut: *cut, series: name, horizon: h + 1, n: c.n, shares, ok: band_ok(&shares) });
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The evaluation and the page
// ---------------------------------------------------------------------------------------------

/// The report rows of V1, V2 and V3 for a set of cuts: statistics only, no verdict (a subset has no critical value of its own).
pub struct Parts {
    pub v1: V1,
    pub v1_1y: V1,
    pub v2: V2,
    pub v2_3y: V2,
    pub v3: Vec<V3>,
    /// (cuts, mean, Newey-West) of V1 at 3 years inside each filing month.
    pub month: (Vec<(i32, usize, f64)>, f64, Option<Nw>),
}

/// The report statistics for the cuts in `cuts` (the 3-year horizon for V1 and V3; the 1-year horizon for V2).
pub fn parts(pts: &[Pt], cuts: &[i32]) -> Parts {
    let cv3 = cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r3);
    let cv1 = cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r1);
    Parts {
        v1: v1(&cv3, 3),
        v1_1y: v1(&cv1, 1),
        v2: v2(pts, cuts, 1),
        v2_3y: v2(pts, cuts, 3),
        v3: rivals().iter().map(|(n, f)| v3(pts, cuts, n, f, 3)).collect(),
        month: v1_month_neutral(pts, cuts, 3),
    }
}

fn f3(x: f64) -> String {
    if x.is_finite() {
        format!("{x:+.3}")
    } else {
        "n/a".into()
    }
}

fn t1(x: Option<f64>) -> String {
    x.map_or("n/a".into(), |t| format!("{t:.2}"))
}

fn pct(x: f64) -> String {
    if x.is_finite() {
        format!("{:+.1}%", 100.0 * x)
    } else {
        "n/a".into()
    }
}

/// The verdict word.
fn word(pass: bool) -> &'static str {
    if pass {
        "PASS"
    } else {
        "FAIL"
    }
}

/// The lines of one set of V1, V2 and V3 statistics (a report: no verdict, no critical value).
fn render_parts(out: &mut String, p: &Parts, label: &str) {
    let _ = writeln!(out, "{label}");
    let _ = writeln!(out, "- V1 (3-year return): mean rank correlation {} over {} cuts; Newey-West t {}; two-way cluster t {}.", f3(p.v1.mean), p.v1.per_cut.len(), t1(p.v1.nw.map(|n| n.t)), t1(p.v1.cluster.map(|c| c.t)));
    let _ = writeln!(out, "- V1 inside each filing month (the part from the date of the filing goes out): mean rank correlation {} over {} cuts; Newey-West t {}.", f3(p.month.1), p.month.0.len(), t1(p.month.2.map(|n| n.t)));
    let _ = writeln!(out, "- V1 at 1 year: mean rank correlation {} over {} cuts; Newey-West t {}.", f3(p.v1_1y.mean), p.v1_1y.per_cut.len(), t1(p.v1_1y.nw.map(|n| n.t)));
    let _ = writeln!(
        out,
        "- V2 (top quintile less equal weight, 1 year): positive in {} of {} cuts; mean excess {}; Newey-West t {}. At 3 years: mean excess {}, t {}.",
        (p.v2.share_positive * p.v2.per_cut.len() as f64).round(),
        p.v2.per_cut.len(),
        pct(p.v2.mean_excess),
        t1(p.v2.nw.map(|n| n.t)),
        pct(p.v2_3y.mean_excess),
        t1(p.v2_3y.nw.map(|n| n.t))
    );
    for r in &p.v3 {
        let _ = writeln!(out, "- V3 against {}: mean difference of the rank correlations {} over {} cuts; Newey-West t {}.", r.rival, f3(r.mean_diff), r.per_cut.len(), t1(r.nw.map(|n| n.t)));
    }
}

/// What the page needs from the run (the inputs, the rows, the poison run and the facts of the run).
pub struct Report<'a> {
    pub args: String,
    pub cuts: Vec<i32>,
    pub universe: &'a dyn UniverseSource,
    pub inputs: &'a [CompanyInput],
    pub rows: &'a [ObsRow],
    pub tables: &'a BTreeMap<i32, CutTable>,
    pub poison: PoisonResult,
    pub store_commit: String,
    pub code_commit: String,
    pub design_commit: String,
    pub price_range: String,
    pub seconds: f64,
    pub beta_line: Option<String>,
    /// The evaluation of the seen cuts (the placebo runs and the critical values).
    pub eval: Evaluation,
    /// The evaluation of the blind cuts, with their own placebo runs (`None`: no blind cut).
    pub blind: Option<Evaluation>,
}

/// A cut is blind when a scored filing is on or after the date of the design.
pub fn not_blind(cut: i32) -> bool {
    format!("{}-12-31", cut + 1).as_str() < DESIGN_DATE
}

/// A cut of the blind table: the cuts that score a blind start year of version 6 (2012 to 2015; before this guard, "before 2014", M3) and the years scored after the date of the design. Under version 4 the seen
/// cuts are "design changed after a seen result; not blind" and cannot make a PASS of record.
pub fn blind_cut(cut: i32) -> bool {
    cut < *BLIND_YEARS.end() || format!("{}-01-01", cut + 1).as_str() > DESIGN_DATE
}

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

/// The label of a cut on the page.
pub fn cut_label(cut: i32) -> &'static str {
    if blind_cut(cut) {
        "blind"
    } else {
        "design changed after a seen result; not blind"
    }
}

/// The rows of the version 4 run (stopped at H), as that page printed them. Its V rows were not read.
pub const RUN4_ROWS: [(&str, &str, &str); 8] = [
    ("S", "SURVIVOR BIAS (names of today)", "FAIL"),
    ("P", "3328 rows and 7 tables compared, 0 differences", "PASS"),
    ("H", "mean rank correlation -0.041, Newey-West t -2.76 (seed 7)", "FAIL"),
    ("B", "11 of 36 cells (31%)", "FAIL"),
    ("V1", "not read: H failed first", "FAIL (not read)"),
    ("V2", "not read: H failed first", "FAIL (not read)"),
    ("V3", "not read: H failed first", "FAIL (not read)"),
    ("TOTAL", "S FAIL, P PASS, H FAIL, B FAIL, V1 FAIL, V2 FAIL, V3 FAIL", "FAIL"),
];

/// The rows of run 1 (design version 3, PR 382), as that page printed them (the record). Version 4 prints them beside its own.
pub const RUN1_ROWS: [(&str, &str, &str); 8] = [
    ("S", "SURVIVOR BIAS (names of today)", "FAIL"),
    ("P", "3328 rows and 7 tables compared, 0 differences", "PASS"),
    ("H", "mean rank correlation +0.035, Newey-West t 2.59", "FAIL"),
    ("B", "11 of 36 cells (31%)", "FAIL"),
    ("V1", "mean +0.044, Newey-West t 2.36, cluster t 1.16, 95th percentile +0.045", "FAIL"),
    ("V2", "positive in 43% of 7 cuts, mean excess +0.1%, t 0.08", "FAIL"),
    ("V3", "free cash flow yield t 4.44; earnings yield t 3.49; book to price t 4.06", "PASS"),
    ("TOTAL", "S FAIL, P PASS, H FAIL, B FAIL, V1 FAIL, V2 FAIL, V3 PASS", "FAIL"),
];

/// The page.
/// The counts of each cut (the table of the page). `--counts-only` prints this table and nothing of B, H or V.
pub fn counts_table(cuts: &[i32], universe_list: &dyn UniverseSource, inputs: &[CompanyInput], rows_all: &[ObsRow], tables: &BTreeMap<i32, CutTable>) -> String {
    let mut o = String::new();
    let o = &mut o;
    let _ = writeln!(o, "Counts for each base year (cut Y: the 10-K filings of Y + 1; the table uses the facts filed by 31 December of Y):");
    let _ = writeln!(o, "| cut | blind | universe | table companies | 10-K filings | with a price | with a model | with 1-year return | with 3-year return | left (by reason) |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|---|");
    for cut in cuts {
        let listed: BTreeSet<String> = universe_list.tickers_at(*cut).into_iter().collect();
        let end = cut_end(*cut);
        let universe = inputs.iter().filter(|c| listed.contains(&c.ticker) && c.first_filing.as_deref().is_some_and(|f| f <= end.as_str())).count();
        let rows: Vec<&ObsRow> = rows_all.iter().filter(|x| x.cut == *cut).collect();
        let valued: Vec<&Value> = rows.iter().filter_map(|x| x.value.as_ref()).collect();
        let left = universe_list.leavers_after(*cut).map_or("not available until M1".to_string(), |l| l.iter().map(|(why, n)| format!("{why} {n}")).collect::<Vec<_>>().join(", "));
        let _ = writeln!(
            o,
            "| {cut} | {} | {universe} | {} | {} | {} | {} | {} | {} | {left} |",
            cut_label(*cut),
            tables.get(cut).map_or(0, |t| t.companies),
            rows.len(),
            rows.iter().filter(|x| x.price.is_some()).count(),
            valued.len(),
            valued.iter().filter(|v| v.r1.is_some()).count(),
            valued.iter().filter(|v| v.r3.is_some()).count()
        );
    }
    std::mem::take(o)
}

pub fn render(r: &Report) -> String {
    let pts = points(r.rows, true);
    let raw_pts = points(r.rows, false);
    let survivor = !r.universe.survivorship_free();
    let e = &r.eval;
    let cells = band_cells(r.rows, &r.cuts);
    let b_share = if cells.is_empty() { 0.0 } else { cells.iter().filter(|c| c.ok).count() as f64 / cells.len() as f64 };
    let b_pass = !cells.is_empty() && b_share >= BAND_CELLS_MIN;
    let s_pass = !survivor;
    // H first: if the placebo is not centred, no V row is read as a result
    let stopped = !e.h.pass;
    let beaten = e.v3_beaten();
    let verdicts = [("S", s_pass), ("P", r.poison.pass()), ("H", e.h.pass), ("B", b_pass), ("V1", !stopped && e.v1_pass()), ("V2", !stopped && e.v2_pass()), ("V3", !stopped && e.v3_pass())];
    let total = verdicts.iter().all(|(_, p)| *p);
    let of_record = r.cuts.iter().any(|c| blind_cut(*c));
    let total_word = if total && !of_record { "PASS (not of record: the cuts are seen)" } else { word(total) };
    let vres = |text: String| if stopped { "not read: H failed first".to_string() } else { text };
    let vword = |ok: bool| if stopped { "FAIL (not read)" } else { word(ok) };
    // a condition: the real value against the critical value, with the two 95th percentiles
    let cond = |k: usize| {
        let x = &e.stats[k];
        format!("{} {} against {:.3} (cut {:.3}, persistent {:.3})", x.name, x.real.map_or("n/a".to_string(), |v| format!("{v:.3}")), x.crit, x.cut_q[2], x.pers_q[2])
    };
    let mut o = String::new();
    let _ = writeln!(o, "# Walk-forward test of the automatic model (M2, phase 1)");
    let _ = writeln!(o, "Store commit: {}. Code commit: {}.", r.store_commit, r.code_commit);
    if survivor {
        let _ = writeln!(o, "SURVIVOR BIAS: the universe is {}. The companies that failed or were bought are not in it. S = FAIL, so the total cannot pass. The universe of each date with the companies that left needs ticket M1 (no data yet).", r.universe.label());
    } else {
        let _ = writeln!(o, "Survivorship: the universe is {} with the companies that left.", r.universe.label());
    }
    let _ = writeln!(o, "DESIGN VERSION 5: third change after a seen result (version 5). Run 1 is the record of design version 3 (TOTAL FAIL); this run is the record of design version 5; both stay. Version 4 changed H, the shuffle group and the return measure after run 1 (run 1 shuffled inside each filing date, which kept the timing; the excess return is the return less the equal weight of the scored names of the same cut over the same window); its run stopped at H (seed 7, Newey-West t -2.76). Version 5 changes the rule of H (the centre of {} placebo runs) and the critical value of each t condition (the larger of the 95th percentiles of the same statistic over {} placebo runs of the cut and {} persistent placebo runs; V3 with a paired swap null). The cuts below are \"design changed after a seen result; not blind\" and cannot make a PASS of record. The rows of run 1 and of version 4 are in the pass table.", e.runs, e.runs, e.runs);
    let _ = writeln!(o, "Disclosure (2026-12-01): a test run of the first v5 build (commit bc3d7b5, with the wrong shuffle group: all points of the cut) on the seen cuts 2017-2023 reported its TOTAL line: FAIL on S, B and the V rows; no V value was reported. H passed in it (mean of the placebo means +0.0003, se 0.0010). The design was frozen after that (Quality and Risk, RECORD.md 6afed2f).");
    let first_year = r.inputs.iter().filter_map(|c| c.first_filing.as_deref()?.get(..4)?.parse::<i32>().ok()).min().map_or("n/a".to_string(), |y| y.to_string());
    let (c0, c1) = (r.cuts.first().copied().unwrap_or(0), r.cuts.last().copied().unwrap_or(0));
    let _ = writeln!(o, "Years of data: facts filed from {first_year}; prices {}; cuts {c0} to {c1} (filings of {} to {}). Returns are price returns (no dividends): the store has no dividends.", r.price_range, c0 + 1, c1 + 1);
    o.push_str(&counts_table(&r.cuts, r.universe, r.inputs, r.rows, r.tables));
    let _ = writeln!(o, "Share of the 10-K filings that the model can value, by class (all cuts). A class other than standard has no model in this test; the utility and the bank have their own models outside it. A miner has no template of its own: it is in the class standard.");
    let _ = writeln!(o, "| class | filings | valued | cannot value | share valued | main reason of the refusals |");
    let _ = writeln!(o, "|---|---|---|---|---|---|");
    for class in CLASSES {
        let set: Vec<&ObsRow> = r.rows.iter().filter(|x| x.class == class).collect();
        let valued = set.iter().filter(|x| x.value.is_some()).count();
        let mut why: BTreeMap<&str, usize> = BTreeMap::new();
        for x in set.iter().filter(|x| x.value.is_none()) {
            *why.entry(x.refusal.unwrap_or("?")).or_insert(0) += 1;
        }
        let main = why.iter().max_by_key(|(_, n)| **n).map_or("-".to_string(), |(w, n)| format!("{w} ({n})"));
        let share = if set.is_empty() { "n/a".to_string() } else { format!("{:.0}%", 100.0 * valued as f64 / set.len() as f64) };
        let _ = writeln!(o, "| {class} | {} | {valued} | {} | {share} | {main} |", set.len(), set.len() - valued);
    }
    let _ = writeln!(o, "Run time: {:.0} s (both runs: the test and the poison run; the placebo runs are included). Token cost: 0 (a scheduled run has no agent). Variants of the family: 3 (design version 3 run 1, version 4, and this run of version 5; the deflated measures use 3; this run: the default model, {VALUE_PATHS} value paths, {BAND_PATHS} band paths, seed {SEED}; a changed option is a new variant; the ladder L1 to L4 of phase 2 is not run).", r.seconds);
    if let Some(w) = &r.beta_line {
        let _ = writeln!(o, "{}", w.trim());
    }
    let _ = writeln!(o, "\n## Pass table");
    let _ = writeln!(o, "Design: `{DESIGN_FILE}`, {}. The pass rules are those of its section 4 (version 5) and are not tuned in this run. A PASS is \"consistent with\" an edge, not a proof. The cuts are labelled \"design changed after a seen result; not blind\": their scored years are before {DESIGN_DATE}.", r.design_commit);
    let _ = writeln!(o, "Command: `{}`", r.args);
    let _ = writeln!(o, "| part | rule (design section 4, version 5) | result | verdict |");
    let _ = writeln!(o, "|---|---|---|---|");
    let _ = writeln!(o, "| S survivorship | every cut has the universe of its date with the companies that left | {} | {} |", if survivor { "SURVIVOR BIAS (names of today)" } else { "universe of each date" }, word(s_pass));
    let _ = writeln!(o, "| P point in time | the poison run gives the same rows | {} rows and {} tables compared, {} differences{} | {} |", r.poison.rows, r.poison.tables, r.poison.differences.len(), if r.poison.differences.is_empty() { String::new() } else { format!(" (first: {})", r.poison.differences[0]) }, word(r.poison.pass()));
    let _ = writeln!(
        o,
        "| H placebo | the mean of the {} placebo means (shuffle inside each cut, seeds 1 to {}) is inside 2 standard errors of 0 | mean {:+.4}, standard deviation {:.4}, standard error {:.4} (2 se = {:.4}); seed 7: mean {}, Newey-West t {} (a report row) | {} |",
        e.h.runs,
        e.runs,
        e.h.mean,
        e.h.sd,
        e.h.se,
        2.0 * e.h.se,
        e.h.seed7.map_or("n/a".to_string(), |x| f3(x.0)),
        e.h.seed7.map_or("n/a".to_string(), |x| t1(x.1)),
        word(e.h.pass)
    );
    let _ = writeln!(o, "| B bands | the T1 rule (inside 75% to 85%, each tail 5% to 15%) in at least 80% of the cells | {} of {} cells ({:.0}%) | {} |", cells.iter().filter(|c| c.ok).count(), cells.len(), 100.0 * b_share, word(b_pass));
    let _ = writeln!(o, "| V1 rank | the mean rank correlation is above 0 and above the 95th percentile of the placebo means; the Newey-West t and the two-way cluster t are each above the 95th percentile of the same t over the placebo runs (the larger of the two placebos) | {} | {} |", vres(format!("mean {}; {}; {}; {}", f3(e.v1.mean), cond(0), cond(1), cond(2))), vword(e.v1_pass()));
    let _ = writeln!(o, "| V2 spread | the top quintile beats the equal weight in 60% of the cuts at 1 year, the mean excess is above 0, and its Newey-West t is above the 95th percentile of the same t over the placebo runs | {} | {} |", vres(format!("positive in {:.0}% of {} cuts, mean excess {}; {}", 100.0 * e.v2.share_positive, e.v2.per_cut.len(), pct(e.v2.mean_excess), cond(3))), vword(e.v2_pass()));
    let _ = writeln!(o, "| V3 rivals | P50 / price beats each rival: the mean paired difference is above 0 and its t is above the 95th percentile of the paired t over the placebo runs (swap null) | {} | {} |", vres(e.v3.iter().enumerate().map(|(k, v)| format!("{} {} ({}; {})", v.rival, f3(v.mean_diff), cond(4 + k), if beaten[k] { "beaten" } else { "not beaten" })).collect::<Vec<_>>().join("; ")), vword(e.v3_pass()));
    let _ = writeln!(o, "| TOTAL | S, P, H, B, V1, V2 and V3 all pass | {} | {} |", verdicts.iter().map(|(n, p)| format!("{n} {}", word(*p))).collect::<Vec<_>>().join(", "), total_word);
    // the scope of the TOTAL (validation of the run of record, 2026-12-01): the seen cuts only, when no cut is blind
    if !of_record {
        let (first, last) = (r.cuts.iter().min().copied().unwrap_or(0), r.cuts.iter().max().copied().unwrap_or(0));
        let _ = writeln!(o, "TOTAL of the seen cuts {first}-{last} only; no blind cut in this run; not blind (design changed after a seen result).");
    }
    let _ = writeln!(o, "The group rows of the design (index members and others, size, sector; the companies that left, by reason) come with the M1 universe, in a report page with no pass rule.");
    let _ = writeln!(o, "\nRun 1 (design version 3, the record), as that page printed it:");
    let _ = writeln!(o, "| part | run 1 result | run 1 verdict |");
    let _ = writeln!(o, "|---|---|---|");
    for (part, res, verdict) in RUN1_ROWS {
        let _ = writeln!(o, "| {part} | {res} | {verdict} |");
    }
    let _ = writeln!(o, "\nVersion 4 run (stopped at H), as that page printed it:");
    let _ = writeln!(o, "| part | version 4 result | version 4 verdict |");
    let _ = writeln!(o, "|---|---|---|");
    for (part, res, verdict) in RUN4_ROWS {
        let _ = writeln!(o, "| {part} | {res} | {verdict} |");
    }
    if stopped {
        let _ = writeln!(o, "\nSTOPPED AFTER H (design version 5): the mean of the placebo means is outside 2 standard errors of 0. No V row is read as a result. The harness is corrected before any V reading.");
    }
    if survivor {
        let _ = writeln!(o, "TOTAL = FAIL: SURVIVOR BIAS. The rows of the other parts show what the engine does on the names of today; they cannot pass the total.");
    }
    render_placebo(&mut o, e, stopped, "Placebo distributions");
    let _ = writeln!(o, "\n### Cells of part B (revenue and free cash flow, row of record, T+1 to T+3)");
    let _ = writeln!(o, "| cut | series | horizon | n | below P10 | inside | above P90 | rule |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|");
    for c in &cells {
        let _ = writeln!(o, "| {} | {} | T+{} | {} | {:.1}% | {:.1}% | {:.1}% | {} |", c.cut, c.series, c.horizon, c.n, c.shares[0], c.shares[1], c.shares[2], if c.ok { "ok" } else { "FAILS" });
    }
    let _ = writeln!(o, "A cut has band rows only when the three fiscal years after its base year are filed. A cell with fewer than {MIN_YEAR_OBS} rows is not listed.");
    let _ = writeln!(o, "\n### Rank correlation of each cut (P50 / price with the 3-year excess return)");
    for (cut, n, rho) in e.v1.per_cut.iter().filter(|_| !stopped) {
        let _ = writeln!(o, "- cut {cut} ({}): n {n}, rank correlation {}", cut_label(*cut), f3(*rho));
    }
    let _ = writeln!(o, "\n## Reported with no pass rule");
    if stopped {
        let _ = writeln!(o, "Not read: H failed first. The V rows, with and without the years 2020 to 2022, are not printed.");
    } else {
        let _ = writeln!(o, "A subset of the cuts has no critical value of its own: these rows are statistics only, with no verdict.");
        let calm: Vec<i32> = r.cuts.iter().copied().filter(|c| !(2020..=2022).contains(&(c + 1))).collect();
        let only: Vec<i32> = r.cuts.iter().copied().filter(|c| (2020..=2022).contains(&(c + 1))).collect();
        let list = |v: &[i32]| v.iter().map(i32::to_string).collect::<Vec<_>>().join(", ");
        for (set, name) in [(&pts, "excess return"), (&raw_pts, "raw total price return")] {
            render_parts(&mut o, &parts(set, &r.cuts), &format!("### All cuts, {name}"));
            render_parts(&mut o, &parts(set, &calm), &format!("### Without the scored years 2020 to 2022 (cuts {}), {name}", list(&calm)));
            if !only.is_empty() {
                render_parts(&mut o, &parts(set, &only), &format!("### Only the scored years 2020 to 2022 (cuts {}), {name}", list(&only)));
            }
        }
    }
    if let Some(b) = &r.blind {
        let _ = writeln!(o, "\n## BLIND TABLE (cuts {}; read one time under version 5, with its own {} placebo runs of seeds 1 to {})", b.cuts.iter().map(i32::to_string).collect::<Vec<_>>().join(", "), b.runs, b.runs);
        let bs = !b.h.pass;
        let bb = b.v3_beaten();
        let _ = writeln!(o, "| part | result | verdict |");
        let _ = writeln!(o, "|---|---|---|");
        let _ = writeln!(o, "| H | mean {:+.4}, standard error {:.4} | {} |", b.h.mean, b.h.se, word(b.h.pass));
        let bc = |k: usize| format!("{} {} against {:.3}", b.stats[k].name, b.stats[k].real.map_or("n/a".to_string(), |v| format!("{v:.3}")), b.stats[k].crit);
        let _ = writeln!(o, "| V1 | {} | {} |", if bs { "not read".to_string() } else { format!("mean {}; {}; {}; {}", f3(b.v1.mean), bc(0), bc(1), bc(2)) }, if bs { "FAIL (not read)" } else { word(b.v1_pass()) });
        let _ = writeln!(o, "| V2 | {} | {} |", if bs { "not read".to_string() } else { format!("mean excess {}; {}", pct(b.v2.mean_excess), bc(3)) }, if bs { "FAIL (not read)" } else { word(b.v2_pass()) });
        let _ = writeln!(o, "| V3 | {} | {} |", if bs { "not read".to_string() } else { b.v3.iter().enumerate().map(|(k, v)| format!("{} {} ({}; {})", v.rival, f3(v.mean_diff), bc(4 + k), if bb[k] { "beaten" } else { "not beaten" })).collect::<Vec<_>>().join("; ") }, if bs { "FAIL (not read)" } else { word(b.v3_pass()) });
        render_placebo(&mut o, b, bs, "Placebo distributions of the blind table");
    }
    let _ = writeln!(o, "### Exit rows (design step 7)");
    for rule in ["performance exits at the last price, then -30% (the primary rule)", "performance exits at -42% (severe)", "performance exits at -100% (the worst bound)", "all exits at the last price only (the old rule)"] {
        let _ = writeln!(o, "- V1, V2, V3 with {rule}: not available until M1 (no exit data, no number).");
    }
    let _ = writeln!(o, "\n## Limits");
    if survivor {
        let _ = writeln!(o, "- The universe is the list of today: companies that failed, were bought or left the index are missing (SURVIVOR BIAS). The cut tables are estimated on the same list.");
    } else {
        let _ = writeln!(o, "- The universe of each date comes from {}. The cut tables are estimated on the same universe.", r.universe.label());
    }
    let _ = writeln!(o, "- The returns are price returns with no dividends. A company with no price 1 or 3 years after the date has no return at that horizon.");
    let _ = writeln!(o, "- The facts are the SEC company facts of the store: the vintage of a filing day has the facts filed on or before that day, so a restatement filed later does not enter. The filing date of a fact can come from a later filing (trap 4 of `docs/HIDDEN-ASSUMPTIONS.md`): the cut is safe, not exact.");
    let _ = writeln!(o, "- The price is the close of the first trading day after the filing. The cuts are overlapping 3-year windows: the Newey-West lags are the horizon in years ({} lags at 3 years). A cut has {MIN_YEAR_OBS} or more points to count.", nw_lags(3));
    let _ = writeln!(o, "- The placebo of the cut permutes P50 / price inside each cut; the persistent placebo uses one permutation of the company identities for all cuts (a name with no partner in a cut drops out of it); the paired null of V3 swaps the score and the rival of each company with probability 1/2 (inside each cut, and with one coin for each company in the persistent placebo). The returns are excess returns: the company return less the equal weight of the scored names of the cut over the same window; the raw returns are report rows.");
    let _ = writeln!(o, "- Phase 2 of the design (calibration change, failure rows, factor exposure, ladder) is not in this page.");
    o
}

/// The placebo statistics: 5th, 50th and 95th percentile of each statistic for the two placebos, the critical value, and the real value
/// (hidden when H stopped the page).
fn render_placebo(o: &mut String, e: &Evaluation, stopped: bool, title: &str) {
    let _ = writeln!(o, "\n### {title} ({} runs of the placebo of the cut and {} of the persistent placebo; seeds 1 to {})", e.runs, e.runs, e.runs);
    let _ = writeln!(o, "Shuffle group: version 4 permuted P50 / price inside each cut over the points with a 3-year return (the sample of V1). Version 5 as first committed (bc3d7b5) permuted over all points of the cut: that was a deviation from the design, whose shuffle group is the points that enter the statistic, as in version 4. Version 5 now permutes over the points of the sample of the statistic that it tests: the points with a 3-year return for V1 and H, with a 1-year return for V2, and the points of the pair for V3 (the swap). The persistent placebo keeps one permutation of the company identities for all cuts, and a name outside the sample of a cut drops out of that cut.");
    let _ = writeln!(o, "H: mean of the placebo means {:+.4}, standard deviation {:.4}, standard error {:.4}. The critical value is the larger of the two 95th percentiles.", e.h.mean, e.h.sd, e.h.se);
    let _ = writeln!(o, "| statistic | real | cut: 5th, 50th, 95th | persistent: 5th, 50th, 95th | critical value |");
    let _ = writeln!(o, "|---|---|---|---|---|");
    for x in &e.stats {
        let q = |q: &[f64; 3]| format!("{:.3}, {:.3}, {:.3}", q[0], q[1], q[2]);
        let real = if stopped || x.real.is_none() { "not read".to_string() } else { format!("{:.3}", x.real.unwrap_or(f64::NAN)) };
        let _ = writeln!(o, "| {} | {} | {} | {} | {:.3}{} |", x.name, real, q(&x.cut_q), q(&x.pers_q), x.crit, if x.condition { "" } else { " (a report)" });
    }
}

// ---------------------------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------------------------

pub fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str)
}

/// `Y1..Y2` or `Y`.
pub fn parse_cuts(text: &str) -> R<Vec<i32>> {
    let bad = || DcfError(format!("--cuts '{text}': write Y1..Y2 (for example 2017..2023) or one year"));
    let (a, b) = match text.split_once("..") {
        Some((a, b)) => (a.parse::<i32>().map_err(|_| bad())?, b.parse::<i32>().map_err(|_| bad())?),
        None => {
            let y = text.parse::<i32>().map_err(|_| bad())?;
            (y, y)
        }
    };
    if a > b || !(1990..=2100).contains(&a) || !(1990..=2100).contains(&b) {
        return Err(bad());
    }
    Ok((a..=b).collect())
}

pub fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// The pre-registration of the design: the file commit (the last commit that changed the design file) and the merge commit that brought it
/// to main (the first merge on the way from the file commit to HEAD).
pub fn design_commit(repo: &Path) -> String {
    let Some(file) = git(repo, &["log", "-1", "--format=%H", "--", DESIGN_FILE]) else { return "not committed".into() };
    let merge = git(repo, &["log", "--merges", "--ancestry-path", &format!("{file}..HEAD"), "--format=%H"]).and_then(|t| t.lines().last().map(str::to_string));
    match merge {
        Some(m) => format!("design {} (merge of PR 394), file commit {}", &m[..7.min(m.len())], &file[..7.min(file.len())]),
        None => format!("file commit {}", &file[..7.min(file.len())]),
    }
}

pub fn price_file(cache: &Path, ticker: &str) -> Option<Vec<(String, f64)>> {
    let pr = crate::market::prices::read_cache(&crate::market::prices::cache_path(cache, ticker)).ok()?;
    Some(pr.into_iter().map(|x| (x.date, x.close)).collect())
}

/// `fa dcf walkforward`. Returns the exit code.
pub fn command(repo: &Path, args: &[String]) -> u8 {
    match command_inner(repo, args) {
        Ok(()) => 0,
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}

fn command_inner(repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    if args.iter().any(|a| a == "--version6") {
        return super::wf_float::run_v6(repo, args);
    }
    let known = ["--cuts", "--cache", "--tickers-file", "--out", "--limit", "--placebo-seeds", "--placebo-csv"];
    let counts_only = args.iter().any(|a| a == "--counts-only");
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--counts-only" || args[i] == "--blind-read-of-record" {
            i += 1;
            continue;
        }
        if !known.contains(&args[i].as_str()) {
            return Err(DcfError(format!("unknown option '{}'", args[i])));
        }
        i += 2;
    }
    if counts_only && (opt(args, "--placebo-csv").is_some() || opt(args, "--placebo-seeds").is_some()) {
        return Err(DcfError("--counts-only computes no placebo: --placebo-csv and --placebo-seeds are refused with it".into()));
    }
    let cuts = parse_cuts(opt(args, "--cuts").ok_or_else(|| DcfError("--cuts Y1..Y2 is required".into()))?)?;
    // The guard of the blind table (Quality and Risk, 2026-12-02): before any store read, a blind cut needs --counts-only or the one
    // declared read of record.
    let blind_in: Vec<i32> = cuts.iter().copied().filter(|c| blind_cut(*c)).collect();
    let of_record = args.iter().any(|a| a == "--blind-read-of-record");
    if of_record && counts_only {
        return Err(DcfError("--blind-read-of-record and --counts-only exclude each other".into()));
    }
    if of_record && blind_in.is_empty() {
        return Err(DcfError("--blind-read-of-record needs a cut of the blind table (2014 or before, or scored after the design date)".into()));
    }
    if !blind_in.is_empty() && !counts_only && !of_record {
        return Err(DcfError(format!(
            "the cuts {blind_in:?} belong to the blind table (a cut of 2014 or before, or a cut scored after the design date {DESIGN_DATE}): give --counts-only to see the counts only, or --blind-read-of-record for the one read of record (it is logged in {BLIND_READ_LOG} and refused a second time)"
        )));
    }
    if of_record {
        record_blind_read(repo, &cuts)?;
    }
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let limit: usize = opt(args, "--limit").map_or(Ok(0), |v| v.parse().map_err(|_| DcfError(format!("bad --limit '{v}'"))))?;
    let (name, mut tickers) = match opt(args, "--tickers-file") {
        Some(f) => {
            let text = std::fs::read_to_string(f).map_err(|e| DcfError(format!("{f}: {e}")))?;
            (Path::new(f).file_name().map_or(f.to_string(), |n| n.to_string_lossy().to_string()), crate::portfolio::cli::read_tickers(&text))
        }
        None => ("all tickers of the store".to_string(), super::panel::cache_tickers(&cache).map_err(DcfError)?),
    };
    tickers.retain(|t| t != "SPY");
    if limit > 0 {
        tickers.truncate(limit);
    }
    let placebo_seeds: usize = opt(args, "--placebo-seeds").map_or(Ok(PLACEBO_RUNS), |v| v.parse().map_err(|_| DcfError(format!("bad --placebo-seeds '{v}'"))))?;
    let universe = TodayList { name, tickers };
    let t0 = std::time::Instant::now();
    let registry = Registry::embedded().map_err(DcfError)?;
    let splits = crate::market::splits::load_splits(&cache).map_err(DcfError)?;
    let curves = std::fs::read_to_string(cache.join("rates").join("gsw_feds200628.csv")).ok().and_then(|t| crate::forwards::parse_gsw(&t).ok());
    let index = index_from_cache(&cache);
    let all: Vec<String> = cuts.iter().flat_map(|c| universe.tickers_at(*c)).collect::<BTreeSet<_>>().into_iter().collect();
    let prices = |t: &str| price_file(&cache, t);
    let rules = Rules::default();

    beta_reset();
    let inputs: Vec<CompanyInput> = all.par_iter().filter_map(|t| load_company(&registry, &cache, t, &cuts, &splits, None)).collect();
    let tables = tables_of(&inputs, &cuts);
    let run = Run { tables: &tables, rules: &rules, curves: curves.as_ref(), index: index.as_deref(), poison_prices: None };
    let rows = compute(&inputs, &prices, &run);
    let beta_line = beta_warning(index.is_none());
    if counts_only {
        // Counts only (a look at cuts that must stay unseen): no poison run, no points, no B, H or V is computed or printed.
        let page = format!(
            "# Walk-forward counts only (no B, H or V computed)\nStore commit: {}. Code commit: {}.\n{}",
            git(&cache, &["rev-parse", "HEAD"]).unwrap_or_else(|| "not a git repository".into()),
            git(repo, &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into()),
            counts_table(&cuts, &universe, &inputs, &rows, &tables)
        );
        print!("{page}");
        if let Some(path) = opt(args, "--out") {
            std::fs::write(path, &page).map_err(|x| DcfError(format!("{path}: {x}")))?;
        }
        return Ok(());
    }

    // part P: every fact filed after the date times 1,000 and every price after the date times 3
    let inputs_p: Vec<CompanyInput> = all.par_iter().filter_map(|t| load_company(&registry, &cache, t, &cuts, &splits, Some(POISON_FACTS)).map(|mut c| {
        c.final_years = inputs.iter().find(|x| x.ticker == c.ticker).map(|x| x.final_years.clone()).unwrap_or_default();
        c
    })).collect();
    let tables_p = tables_of(&inputs_p, &cuts);
    let run_p = Run { tables: &tables_p, rules: &rules, curves: curves.as_ref(), index: index.as_deref(), poison_prices: Some(POISON_PRICES) };
    let rows_p = compute(&inputs_p, &prices, &run_p);
    let poison = compare_poison(&tables, &rows, &tables_p, &rows_p);

    let price_range = index.as_deref().and_then(|m| Some(format!("{} to {} (SPY file)", m.first()?.0.get(..10)?, m.last()?.0.get(..10)?))).unwrap_or_else(|| "n/a".into());
    // the placebo runs reuse the computed points: no model run
    let pts = points(&rows, true);
    let seen: Vec<i32> = cuts.iter().copied().filter(|c| !blind_cut(*c)).collect();
    let blind_cuts: Vec<i32> = cuts.iter().copied().filter(|c| blind_cut(*c)).collect();
    let main_cuts = if seen.is_empty() { blind_cuts.clone() } else { seen };
    let eval = evaluate(&pts, &main_cuts, placebo_seeds);
    let blind = (!blind_cuts.is_empty() && blind_cuts != main_cuts).then(|| evaluate(&pts, &blind_cuts, placebo_seeds));
    if let Some(path) = opt(args, "--placebo-csv") {
        std::fs::write(path, placebo_csv(&eval.cut_rows, &eval.pers_rows)).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    let report = Report {
        args: format!("fa dcf walkforward {}", args.iter().map(|a| if a.contains('/') { Path::new(a).file_name().map_or(a.clone(), |n| n.to_string_lossy().to_string()) } else { a.clone() }).collect::<Vec<_>>().join(" ")),
        cuts: cuts.clone(),
        universe: &universe,
        inputs: &inputs,
        rows: &rows,
        tables: &tables,
        poison,
        store_commit: git(&cache, &["rev-parse", "HEAD"]).map_or("not a git repository".into(), |c| format!("{c} (store, {})", if git(&cache, &["status", "--porcelain"]).is_some() { "uncommitted changes" } else { "clean" })),
        code_commit: git(repo, &["rev-parse", "HEAD"]).map_or("unknown".into(), |c| format!("{c} ({})", if git(repo, &["status", "--porcelain"]).is_some() { "uncommitted changes" } else { "clean" })),
        design_commit: design_commit(repo),
        price_range,
        seconds: t0.elapsed().as_secs_f64(),
        beta_line,
        eval,
        blind,
    };
    let page = render(&report);
    print!("{page}");
    if let Some(path) = opt(args, "--out") {
        std::fs::write(path, &page).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dcf::panel::clean_series;

    /// Facts with one revenue fact for each fiscal year. `(year, value, filed, form)`.
    fn facts(items: &[(i32, f64, &str, &str)]) -> CompanyFacts {
        let list: Vec<String> = items
            .iter()
            .map(|(y, v, filed, form)| format!(r#"{{"start":"{y}-01-01","end":"{y}-12-31","val":{v},"form":"{form}","filed":"{filed}","accn":"a-{y}-{filed}"}}"#))
            .collect();
        serde_json::from_str(&format!(r#"{{"cik":1,"entityName":"X","facts":{{"us-gaap":{{"Revenues":{{"units":{{"USD":[{}]}}}}}}}}}}"#, list.join(","))).unwrap()
    }

    fn registry() -> Registry {
        Registry::embedded().unwrap()
    }

    /// Six fiscal years; FY2019 is filed on the last day of 2020, FY2020 one day after it.
    fn six_years() -> CompanyFacts {
        facts(&[
            (2015, 100.0, "2016-02-20", "10-K"),
            (2016, 110.0, "2017-02-20", "10-K"),
            (2017, 120.0, "2018-02-20", "10-K"),
            (2018, 130.0, "2019-02-20", "10-K"),
            (2019, 140.0, "2020-12-31", "10-K"),
            (2020, 150.0, "2021-01-01", "10-K"),
            // a restatement of FY2019, filed later: the vintage of the cut 2020 must not read it
            (2019, 999.0, "2021-03-01", "10-K/A"),
        ])
    }

    fn last_revenue(p: &CompanyPanel) -> (String, f64) {
        let r = p.rows.last().unwrap();
        (r.end.clone(), r.revenue)
    }

    #[test]
    fn a_fiscal_year_filed_one_day_after_the_end_of_the_cut_year_is_not_in_the_table() {
        let f = six_years();
        let reg = registry();
        // cut 2020: FY2019 (filed 2020-12-31) is in, with its first value; FY2020 (filed 2021-01-01) is out
        let p = panel_at(&reg, "X", &f, 2020, None).unwrap();
        assert_eq!(last_revenue(&p), ("2019-12-31".to_string(), 140.0));
        assert_eq!(p.rows.len(), 5);
        // cut 2021: FY2020 is in; the restatement of FY2019 filed on 2021-03-01 is now known, so it is in (999), and it was not in the cut 2020 (140)
        let p = panel_at(&reg, "X", &f, 2021, None).unwrap();
        assert_eq!(p.rows.len(), 6);
        assert_eq!(p.rows[4].revenue, 999.0);
        // cut 2015: the first 10-K is filed in 2016, so there is no panel
        assert!(panel_at(&reg, "X", &f, 2015, None).is_none());
    }

    #[test]
    fn the_poison_changes_the_facts_after_the_date_and_not_the_panel_or_the_observations() {
        let f = six_years();
        let reg = registry();
        // control: the poisoned copy has other values after the date (the test can fail)
        let later = poisoned_after(&f, "2020-12-31", POISON_FACTS).filed_up_to("2021-12-31");
        let p = company_panel(&reg, "X", &later, &mut RuleCounts::default()).unwrap();
        assert_eq!(p.rows.last().unwrap().revenue, 150.0 * POISON_FACTS);
        // the cut keeps only the facts filed by its end: the same panel with and without the poison
        for cut in 2016..=2021 {
            let (a, b) = (panel_at(&reg, "X", &f, cut, None), panel_at(&reg, "X", &f, cut, Some(POISON_FACTS)));
            assert_eq!(format!("{a:?}"), format!("{b:?}"), "cut {cut}");
        }
        // the observations of a company: the vintage of the filing day is the same
        for cut in 2016..=2020 {
            let (a, b) = (observations_of(&reg, "X", &f, cut, &[], "", None), observations_of(&reg, "X", &f, cut, &[], "", Some(POISON_FACTS)));
            assert_eq!(format!("{a:?}"), format!("{b:?}"), "cut {cut}");
        }
    }

    #[test]
    fn the_observation_date_is_the_filing_date_and_an_amendment_is_not_an_observation() {
        let f = six_years();
        let reg = registry();
        // the 10-K of FY2018 is filed on 2019-02-20: cut 2018
        let o = observations_of(&reg, "X", &f, 2018, &[], "", None);
        assert_eq!(o.len(), 1);
        assert_eq!((o[0].filed.as_str(), o[0].years.last().unwrap().end.as_str(), o[0].years.last().unwrap().revenue), ("2019-02-20", "2018-12-31", Some(130.0)));
        // FY2019 is filed on 2020-12-31 (cut 2019 has no filing in 2020 before it) and FY2020 on 2021-01-01
        let o = observations_of(&reg, "X", &f, 2019, &[], "", None);
        assert_eq!(o.iter().map(|x| x.filed.as_str()).collect::<Vec<_>>(), ["2020-12-31"]);
        // 2021: the amendment of 2021-03-01 gives the same last fiscal year (FY2020): not a second observation; the 10-K of 2021-01-01 is one
        let o = observations_of(&reg, "X", &f, 2020, &[], "", None);
        assert_eq!(o.iter().map(|x| x.filed.as_str()).collect::<Vec<_>>(), ["2021-01-01", ]);
        // the vintage of the 10-K of 2021-01-01 has the first value of FY2019
        assert_eq!(o[0].years.iter().find(|y| y.end == "2019-12-31").unwrap().revenue, Some(140.0));
    }

    /// G1: a filing after f, at f+1 or f+40 days (a 10-K/A of the same year, or the 10-K of the next year), is not in the observation of f.
    #[test]
    fn a_filing_one_or_forty_days_after_f_does_not_enter_the_observation_of_f() {
        let reg = registry();
        for (later, label) in [("2019-02-21", "f+1"), ("2019-03-31", "f+40")] {
            for (extra, what) in [((2018, 777.0, later, "10-K/A"), "10-K/A of the same year"), ((2019, 888.0, later, "10-K"), "10-K of the next year")] {
                let f = facts(&[(2016, 110.0, "2017-02-20", "10-K"), (2017, 120.0, "2018-02-20", "10-K"), (2018, 130.0, "2019-02-20", "10-K"), extra]);
                for poison in [None, Some(POISON_FACTS)] {
                    let o = observations_of(&reg, "X", &f, 2018, &[], "", poison);
                    let at_f = o.iter().find(|x| x.filed == "2019-02-20").unwrap_or_else(|| panic!("{label} {what}: no observation of f"));
                    let last = at_f.years.last().unwrap();
                    assert_eq!((last.end.as_str(), last.revenue), ("2018-12-31", Some(130.0)), "{label} {what} {poison:?}");
                    assert!(at_f.years.iter().all(|y| y.end.as_str() <= "2018-12-31"), "{label} {what}: a year after f is in the vintage");
                }
            }
        }
    }

    /// G4: the one guard of the blind years. The table cuts 2011 to 2014 feed the blind start years 2012 to 2015 (cut 2014: start year 2015).
    #[test]
    fn the_shared_guard_of_the_blind_years_has_fixed_answers() {
        assert_eq!(blind_years_in(Some(2013), None), [2013, 2014, 2015]);
        assert_eq!(blind_years_in(None, Some(2012)), [2012]);
        assert!(blind_years_in(Some(2016), None).is_empty() && blind_years_in(None, Some(2011)).is_empty() && blind_years_in(Some(2016), Some(2018)).is_empty());
        assert!(guard_scored_years("x", Some(2015), Some(2015)).is_err());
        assert!(guard_scored_years("x", Some(2016), None).is_ok());
        let e = guard_scored_years("fa dcf pit", Some(2013), None).unwrap_err().to_string();
        assert!(e.contains("[2013, 2014, 2015]") && e.contains("fa dcf pit"), "{e}");
        // the table cuts: 2014 was "not blind" before this guard; the cut 2015 scores the start year 2016, which is not a blind year
        assert!(blind_cut(2011) && blind_cut(2013) && blind_cut(2014) && !blind_cut(2015) && !blind_cut(2020));
    }

    /// QA part 2, item 1: V1 passes only when all four conditions hold; each one fails alone, the other three pass.
    #[test]
    fn v1_pass_needs_each_of_its_four_conditions() {
        let sr = |real: f64| StatRow { name: "x".into(), real: Some(real), cut_q: [0.0; 3], pers_q: [0.0; 3], crit: 1.0, condition: true };
        let eval = |mean: f64, above: [bool; 3]| {
            let st = |b: bool| sr(if b { 2.0 } else { 0.5 });
            Evaluation {
                cuts: vec![2017],
                runs: 2,
                h: HResult { runs: 2, mean: 0.0, sd: 0.0, se: 0.0, pass: true, seed7: None },
                v1: V1 { per_cut: vec![], mean, nw: None, cluster: None },
                v2: V2 { per_cut: vec![], share_positive: 0.0, mean_excess: 0.0, nw: None },
                v3: vec![],
                stats: vec![st(above[0]), st(above[1]), st(above[2])],
                cut_rows: vec![],
                pers_rows: vec![],
            }
        };
        assert!(eval(0.1, [true, true, true]).v1_pass());
        assert!(!eval(-0.1, [true, true, true]).v1_pass(), "the mean is not above 0");
        assert!(!eval(0.1, [false, true, true]).v1_pass(), "the mean is not above its critical value");
        assert!(!eval(0.1, [true, false, true]).v1_pass(), "the Newey-West t is not above its critical value");
        assert!(!eval(0.1, [true, true, false]).v1_pass(), "the cluster t is not above its critical value");
    }

    #[test]
    fn the_cut_years_are_parsed() {
        assert_eq!(parse_cuts("2017..2019").unwrap(), vec![2017, 2018, 2019]);
        assert_eq!(parse_cuts("2020").unwrap(), vec![2020]);
        assert!(parse_cuts("2019..2017").is_err());
        assert!(parse_cuts("x").is_err());
    }

    #[test]
    fn the_band_rule_is_the_t1_rule() {
        assert!(band_ok(&[10.0, 80.0, 10.0]));
        assert!(band_ok(&[5.0, 85.0, 10.0]));
        assert!(!band_ok(&[4.9, 85.1, 10.0]));
        assert!(!band_ok(&[20.0, 70.0, 10.0]));
        assert!(!band_ok(&[10.0, 74.0, 16.0]));
    }

    // ---- design version 5: the placebo, the critical values, H on the centre, the fixture tests of the code gate ----

    /// A random number in (-0.5, 0.5) from a state (a fixed generator, so the fixtures have fixed answers).
    fn lcg(state: &mut u64) -> f64 {
        *state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((*state >> 33) as f64 / (1u64 << 31) as f64) - 0.5
    }

    /// `cuts` cuts of `n` companies. The score is random in each cut. The 3-year and the 1-year excess returns have the company effect
    /// (it persists from cut to cut), `planted` times the score, and noise. The rivals are random signals.
    fn synth_pts(cuts: usize, n: usize, seed: u64, planted: f64) -> Vec<Pt> {
        let mut st = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let effect: Vec<f64> = (0..n).map(|_| lcg(&mut st)).collect();
        let mut out = Vec::new();
        for c in 0..cuts {
            for (i, eff) in effect.iter().enumerate() {
                let score = lcg(&mut st);
                let r = 0.3 * eff + planted * score + 0.5 * lcg(&mut st);
                out.push(Pt { cut: 2017 + c as i32, company: i, day: (100 * c + i % 10) as i64, ratio: score, fcf_yield: Some(lcg(&mut st)), earnings_yield: Some(lcg(&mut st)), book_to_price: Some(lcg(&mut st)), r1: Some(r), r3: Some(r) });
            }
        }
        out
    }

    fn cut_list(n: usize) -> Vec<i32> {
        (0..n as i32).map(|c| 2017 + c).collect()
    }

    #[test]
    fn a_planted_positive_score_passes_v1() {
        let pts = synth_pts(6, 80, 11, 1.0);
        let e = evaluate(&pts, &cut_list(6), 100);
        assert!(e.v1.mean > 0.3, "{}", e.v1.mean);
        assert!(e.v1_pass(), "{:?}", e.stats.iter().map(|x| (x.name.clone(), x.real, x.crit)).collect::<Vec<_>>());
        assert_eq!(e.runs, 100);
        assert_eq!((e.cut_rows.len(), e.pers_rows.len()), (100, 100));
    }

    #[test]
    fn a_random_score_passes_v1_in_a_few_percent_of_200_seeds() {
        let passes: usize = (0..200u64)
            .into_par_iter()
            .filter(|seed| {
                let pts = synth_pts(6, 60, 1000 + seed, 0.0);
                evaluate(&pts, &cut_list(6), 300).v1_pass()
            })
            .count();
        let share = passes as f64 / 200.0;
        // Condition 8, amended by the gate 2026-12-01: 1% to 9% (the gate first asked for 2% to 9%). The four conditions of V1 together, with the larger of two critical values, are conservative: over 1,000
        // fixture seeds the rate is 1.9% (19 of 1,000), so 200 seeds can land at 1.5%. The test asks for 1% to 9%: a rate near 0 would mean
        // that V1 cannot pass, a rate above 5% would mean that the critical values are too low.
        assert!((0.01..=0.09).contains(&share), "{passes} of 200");
    }

    #[test]
    fn a_score_equal_to_the_rival_fails_v3() {
        let mut pts = synth_pts(6, 80, 21, 1.0);
        for p in &mut pts {
            p.fcf_yield = Some(p.ratio);
            p.earnings_yield = Some(p.ratio);
            p.book_to_price = Some(p.ratio);
        }
        let e = evaluate(&pts, &cut_list(6), 60);
        assert!(e.v3.iter().all(|v| v.mean_diff == 0.0));
        assert_eq!(e.v3_beaten(), vec![false, false, false]);
        assert!(!e.v3_pass());
        // a rival that is pure noise is beaten by a planted score
        let mut pts = synth_pts(6, 80, 21, 1.0);
        for p in &mut pts {
            p.fcf_yield = p.fcf_yield.map(|x| x * 0.001 + 0.0);
        }
        let e = evaluate(&pts, &cut_list(6), 100);
        assert!(e.v3[0].mean_diff > 0.3, "{}", e.v3[0].mean_diff);
        assert!(e.v3_beaten()[0]);
    }

    #[test]
    fn the_swap_of_v3_negates_the_paired_difference() {
        let pts = synth_pts(5, 40, 5, 1.0);
        let real = v3(&pts, &cut_list(5), "r", &|p| p.fcf_yield, 3);
        let swapped = v3_with(&pts, &cut_list(5), "r", &|p| p.fcf_yield, 3, Some(&|_| true));
        assert!((real.mean_diff + swapped.mean_diff).abs() < 1e-12);
        let none = v3_with(&pts, &cut_list(5), "r", &|p| p.fcf_yield, 3, Some(&|_| false));
        assert_eq!(real.mean_diff, none.mean_diff);
    }

    #[test]
    fn h_reads_the_centre_of_the_placebo_runs() {
        let row = |seed: u64, mean: f64| PlaceboRow { seed, mean, nw3: None, nw0: None, plain: None, cluster: None, v2_share: 0.0, v2_mean: 0.0, v2_t: None, v3: [(0.0, None); 3] };
        // means -1, +1 repeated: mean 0, sd about 1, se about 1 / sqrt(n)
        let centred: Vec<PlaceboRow> = (1..=500u64).map(|k| row(k, if k % 2 == 0 { 0.02 } else { -0.02 })).collect();
        let h = h_result(&centred);
        assert!(h.pass && h.mean.abs() < 1e-12);
        assert!((h.se - h.sd / 500f64.sqrt()).abs() < 1e-15);
        assert_eq!(h.seed7, Some((-0.02, None)));
        // a shifted centre: mean 0.01 with sd 0.02 over 500 runs: 0.01 / (0.02 / sqrt(500)) = 11 se
        let shifted: Vec<PlaceboRow> = (1..=500u64).map(|k| row(k, 0.01 + if k % 2 == 0 { 0.02 } else { -0.02 })).collect();
        assert!(!h_result(&shifted).pass);
        // the real shuffle code is centred
        let pts = synth_pts(6, 80, 3, 0.0);
        let h = h_result(&placebo_rows(&pts, &cut_list(6), 200, false));
        assert!(h.mean.abs() < 0.02, "{}", h.mean);
    }

    #[test]
    fn the_persistent_placebo_keeps_one_partner_for_all_cuts_and_drops_a_name_with_no_partner() {
        // the score encodes the cut and the company: cut * 100 + company
        let mut pts = Vec::new();
        for cut in 2017..2020 {
            for c in 0..8usize {
                if c == 7 && cut > 2017 {
                    continue; // company 7 has a point in the first cut only
                }
                pts.push(Pt { cut, company: c, day: 1, ratio: f64::from(cut) * 100.0 + c as f64, fcf_yield: None, earnings_yield: None, book_to_price: None, r1: Some(0.0), r3: Some(0.0) });
            }
        }
        let cuts = [2017, 2018, 2019];
        let all = |_: &Pt| true;
        let out = persistent_points(&pts, &cuts, 7, &all);
        assert_eq!(out, persistent_points(&pts, &cuts, 7, &all), "same seed, same permutation");
        assert_ne!(out, persistent_points(&pts, &cuts, 8, &all));
        let mut partner: HashMap<usize, usize> = HashMap::new();
        for p in &out {
            let (cut, who) = ((p.ratio / 100.0).floor() as i32, (p.ratio % 100.0) as usize);
            assert_eq!(cut, p.cut, "the score comes from the same cut");
            assert_eq!(*partner.entry(p.company).or_insert(who), who, "one partner for all cuts");
        }
        // company 7 is the partner of one company: that company has a point in the first cut only
        let owner = partner.iter().find(|(_, w)| **w == 7).map(|(c, _)| *c);
        if let Some(c) = owner {
            assert_eq!(out.iter().filter(|p| p.company == c).count(), 1);
        }
        // a company with no point in the later cuts has no point there
        assert!(out.iter().all(|p| p.cut == 2017 || p.company != 7));
        // the placebo of the cut keeps the set of scores of each cut
        let sh = shuffled_points(&pts, &cuts, 7, &|_: &Pt| true);
        for cut in cuts {
            let mut a: Vec<f64> = pts.iter().filter(|p| p.cut == cut).map(|p| p.ratio).collect();
            let mut b: Vec<f64> = sh.iter().filter(|p| p.cut == cut).map(|p| p.ratio).collect();
            a.sort_by(|x, y| x.total_cmp(y));
            b.sort_by(|x, y| x.total_cmp(y));
            assert_eq!(a, b);
        }
    }

    #[test]
    fn the_v3_placebo_is_the_paired_swap_centred_at_zero_not_a_shuffle_of_the_score_alone() {
        // MIN-1 of the code gate: a random score and a rival with a known positive rank correlation with the return. Under the
        // paired swap (the design) the placebo difference of V3 is centred near 0. A placebo that shuffles the score alone would
        // keep the rival's correlation on one side and be centred well below 0 (about minus the rival's correlation).
        let cuts = cut_list(6);
        let mut st = 777u64;
        let mut pts = synth_pts(6, 80, 31, 0.0);
        for p in pts.iter_mut() {
            p.fcf_yield = p.r3.map(|r| r + 0.2 * lcg(&mut st));
        }
        let rows = placebo_rows(&pts, &cuts, 200, false);
        let mean_fcf = rows.iter().map(|r| r.v3[0].0).sum::<f64>() / rows.len() as f64;
        assert!(mean_fcf.abs() < 0.05, "the paired-swap placebo of V3 is centred: mean difference {mean_fcf}");
        // the control: the score shuffled alone, the rival kept, is far below 0 on the same data
        let shuffled = shuffled_points(&pts, &cuts, 1, &|p: &Pt| p.r3.is_some());
        let alone = v3_with(&shuffled, &cuts, "fcf", &|p| p.fcf_yield, 3, None);
        assert!(alone.mean_diff < -0.3, "control: a score-only shuffle is centred below 0 ({})", alone.mean_diff);
        // the persistent placebo is centred too
        let rows = placebo_rows(&pts, &cuts, 200, true);
        let mean_p = rows.iter().map(|r| r.v3[0].0).sum::<f64>() / rows.len() as f64;
        assert!(mean_p.abs() < 0.05, "the persistent paired-swap placebo of V3 is centred: {mean_p}");
    }

    /// The fixture with missing 3-year returns: every third point of a cut has no 3-year return.
    fn pts_with_gaps() -> (Vec<Pt>, Vec<i32>) {
        let cuts = cut_list(6);
        let mut pts = synth_pts(6, 60, 4242, 0.0);
        for (k, p) in pts.iter_mut().enumerate() {
            if k % 3 == 0 {
                p.r3 = None;
            }
        }
        (pts, cuts)
    }

    #[test]
    fn the_seed_7_placebo_of_the_cut_is_the_v4_shuffle_of_the_v1_sample() {
        // v4 (commit 07e436e, `shuffle_cut`): the signal of the V1 sample of a cut (points with a score and a 3-year return, in
        // point order) permuted with `shuffle_in_groups`, one group for the cut. v5 must give the same permutation, the same mean
        // and the same Newey-West t for seed 7.
        let (pts, cuts) = pts_with_gaps();
        let v4: Vec<CutVec> = cut_vecs(&pts, &cuts, &|p| Some(p.ratio), &|p| p.r3)
            .into_iter()
            .map(|v| CutVec { sig: shuffle_in_groups(&v.sig, &vec![i64::from(v.cut); v.sig.len()], 7), ..v })
            .collect();
        let v5 = cut_vecs(&shuffled_points(&pts, &cuts, 7, &|p: &Pt| p.r3.is_some()), &cuts, &|p| Some(p.ratio), &|p| p.r3);
        assert_eq!(v4.len(), v5.len());
        for (a, b) in v4.iter().zip(&v5) {
            assert_eq!(a.cut, b.cut);
            assert_eq!(a.sig, b.sig, "the same permutation of the V1 sample in cut {}", a.cut);
            assert_eq!(a.ret, b.ret);
        }
        let r4: Vec<f64> = v4.iter().filter_map(rho).collect();
        let row = placebo_rows(&pts, &cuts, 7, false).into_iter().find(|r| r.seed == 7).unwrap();
        let mean4 = r4.iter().sum::<f64>() / r4.len() as f64;
        assert!((row.mean - mean4).abs() < 1e-12, "the same mean: {} against {}", row.mean, mean4);
        assert_eq!(row.nw3, newey_west(&r4, 3).map(|n| n.t), "the same Newey-West t");
    }

    #[test]
    fn a_point_without_a_3_year_return_never_gives_its_score_to_a_point_with_one() {
        let (pts, cuts) = pts_with_gaps();
        for seed in 1..=50 {
            for persistent in [false, true] {
                let f = |p: &Pt| p.r3.is_some();
                let sh = if persistent { persistent_points(&pts, &cuts, seed, &f) } else { shuffled_points(&pts, &cuts, seed, &f) };
                for cut in &cuts {
                    // the scores that the 3-year points hold after the shuffle come only from 3-year points of the same cut
                    let mut from: Vec<f64> = pts.iter().filter(|p| p.cut == *cut && p.r3.is_some()).map(|p| p.ratio).collect();
                    let got: Vec<f64> = sh.iter().filter(|p| p.cut == *cut && p.r3.is_some()).map(|p| p.ratio).collect();
                    from.sort_by(|a, b| a.total_cmp(b));
                    for v in &got {
                        assert!(from.binary_search_by(|x| x.total_cmp(v)).is_ok(), "seed {seed}, cut {cut}: a 3-year point got the score of a point without one");
                    }
                    if !persistent {
                        // the placebo of the cut keeps the set of scores of the sample, and a point outside the sample keeps its score
                        let mut g = got.clone();
                        g.sort_by(|a, b| a.total_cmp(b));
                        assert_eq!(g, from);
                        for (a, b) in pts.iter().zip(&sh).filter(|(a, _)| a.cut == *cut && a.r3.is_none()) {
                            assert_eq!(a.ratio, b.ratio);
                        }
                    } else {
                        // the persistent placebo holds only points of the sample
                        assert!(sh.iter().all(|p| p.r3.is_some()));
                    }
                }
            }
        }
    }

    /// For each of 1,000 fixture seeds with a random score: whether each V1 condition ALONE is met (the Newey-West t, the two-way cluster
    /// t, the mean above the 95th percentile of the placebo means). Made once for the three tests.
    fn single_condition_counts() -> &'static [usize; 3] {
        static COUNTS: std::sync::OnceLock<[usize; 3]> = std::sync::OnceLock::new();
        COUNTS.get_or_init(|| {
            (0..1000u64)
                .into_par_iter()
                .map(|seed| {
                    let e = evaluate(&synth_pts(6, 60, 5000 + seed, 0.0), &cut_list(6), 200);
                    [e.stats[1].above(), e.stats[2].above(), e.stats[0].above()].map(usize::from)
                })
                .reduce(|| [0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]])
        })
    }

    #[test]
    fn the_newey_west_t_alone_passes_a_random_score_in_2_to_8_percent_of_1000_seeds() {
        let n = single_condition_counts()[0];
        assert!((20..=80).contains(&n), "{n} of 1000");
    }

    #[test]
    fn the_cluster_t_alone_passes_a_random_score_in_2_to_8_percent_of_1000_seeds() {
        let n = single_condition_counts()[1];
        assert!((20..=80).contains(&n), "{n} of 1000");
    }

    #[test]
    fn the_placebo_mean_condition_alone_passes_a_random_score_in_2_to_8_percent_of_1000_seeds() {
        let n = single_condition_counts()[2];
        assert!((20..=80).contains(&n), "{n} of 1000");
    }

    #[test]
    fn the_placebo_rows_have_no_random_part_beyond_the_seed_and_the_csv_has_both_kinds() {
        let pts = synth_pts(5, 40, 9, 0.5);
        let cuts = cut_list(5);
        let (a, b) = (placebo_rows(&pts, &cuts, 20, false), placebo_rows(&pts, &cuts, 20, true));
        assert_eq!(a, placebo_rows(&pts, &cuts, 20, false));
        assert_ne!(a, b);
        let csv = placebo_csv(&a, &b);
        assert_eq!(csv.lines().count(), 41);
        assert!(csv.lines().all(|l| l.split(',').count() == 16));
        assert!(csv.lines().nth(1).unwrap().starts_with("cut,1,") && csv.lines().nth(21).unwrap().starts_with("persistent,1,"));
        // the plain t of 1 2 3 4 5: mean 3, sd sqrt(2.5), t = 3 / (sqrt(2.5) / sqrt(5)) = 3 / sqrt(0.5)
        assert!((plain_t(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap() - 3.0 / 0.5f64.sqrt()).abs() < 1e-12);
        assert!(plain_t(&[1.0, 1.0, 1.0]).is_none());
    }

    #[test]
    fn the_critical_value_is_the_larger_of_the_two_95th_percentiles() {
        let row = |mean: f64| PlaceboRow { seed: 1, mean, nw3: Some(mean), nw0: None, plain: None, cluster: None, v2_share: 0.0, v2_mean: 0.0, v2_t: None, v3: [(0.0, None); 3] };
        let cut: Vec<PlaceboRow> = (0..101).map(|k| row(f64::from(k) / 100.0)).collect(); // 0.00 to 1.00: 95th percentile 0.95
        let pers: Vec<PlaceboRow> = (0..101).map(|k| row(2.0 * f64::from(k) / 100.0)).collect(); // 95th percentile 1.90
        let x = stat_row("t", Some(1.5), &cut, &pers, |r| r.nw3, true);
        assert!((x.cut_q[2] - 0.95).abs() < 1e-9 && (x.pers_q[2] - 1.90).abs() < 1e-9 && (x.crit - 1.90).abs() < 1e-9);
        assert!(!x.above());
        assert!(stat_row("t", Some(1.95), &cut, &pers, |r| r.nw3, true).above());
        assert!(!stat_row("t", None, &cut, &pers, |r| r.nw3, true).above());
    }

    fn row(ticker: &str, cut: i32, filed: &str, value: Option<f64>) -> ObsRow {
        ObsRow {
            ticker: ticker.into(),
            cut,
            filed: filed.into(),
            class: "standard",
            price: Some((0, 10.0)),
            refusal: None,
            value: value.map(|p50| Value {
                dist: ModelDist { p10: p50, p25: p50, p50, p75: p50, p90: p50, mean: p50, base_revenue: 1e9 },
                ratio: p50 / 10.0,
                ratios: Ratios::default(),
                size: 1,
                r1: Some(0.1),
                r3: Some(0.3),
                x1: Some(0.01),
                x3: Some(0.03),
            }),
            band: None,
        }
    }

    #[test]
    fn the_poison_comparison_lists_the_row_that_moved() {
        let tables = BTreeMap::new();
        let a = vec![row("A", 2018, "2019-02-20", Some(12.0)), row("B", 2018, "2019-02-21", Some(8.0))];
        let same = compare_poison(&tables, &a, &tables, &a.clone());
        assert!(same.pass() && same.rows == 2);
        let mut b = a.clone();
        b[1].value.as_mut().unwrap().dist.p50 = 8.0001;
        let moved = compare_poison(&tables, &a, &tables, &b);
        assert!(!moved.pass());
        assert_eq!(moved.differences, vec!["row B 2018 filed 2019-02-21".to_string()]);
        // a different row count fails too
        assert!(!compare_poison(&tables, &a, &tables, &a[..1]).pass());
        // no rows at all is not a pass
        assert!(!compare_poison(&tables, &[], &tables, &[]).pass());
    }

    // ---- a tiny end to end: synthetic companies, the table of each cut, the models, the page ----

    const COMPANIES: usize = 45;

    /// Fiscal years 2008 to 2021 of company `k`: the revenue follows a growth that varies by company and year.
    fn synthetic_years(k: usize) -> Vec<YearData> {
        let mut rev = 1.5e9 * (1.0 + 0.05 * k as f64);
        let mut state = 12345u64 + k as u64 * 7919;
        let mut next = move || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) as f64 / (1u64 << 31) as f64) - 0.5
        };
        (0..14)
            .map(|i| {
                rev *= 1.0 + 0.06 + 0.2 * next();
                YearData {
                    end: format!("{}-12-31", 2008 + i),
                    filed: format!("{}-02-20", 2009 + i),
                    revenue: Some(rev),
                    operating_cash_flow: Some((0.14 + 0.02 * next()) * rev),
                    capex: Some(0.04 * rev),
                    sbc: Some(0.01 * rev),
                    income_tax: Some(0.03 * rev),
                    pretax_income: Some(0.12 * rev),
                    total_debt: Some(0.3 * rev),
                    cash: Some(0.1 * rev),
                    shares: Some(100e6),
                    shares_outstanding: Some(100e6),
                    net_income_common: Some(0.09 * rev),
                    equity_common: Some(0.5 * rev),
                    ..Default::default()
                }
            })
            .collect()
    }

    fn panel_of(k: usize, years: &[YearData]) -> CompanyPanel {
        let rows = clean_series(super::super::auto::raw_years(years), &mut RuleCounts::default());
        CompanyPanel { ticker: format!("T{k:02}"), name: String::new(), template: "standard".into(), rows }
    }

    fn company(k: usize, cuts: &[i32]) -> CompanyInput {
        let all = synthetic_years(k);
        let mut c = CompanyInput { ticker: format!("T{k:02}"), first_filing: Some("2009-02-20".into()), final_years: all.clone(), ..Default::default() };
        for cut in cuts {
            let upto: Vec<YearData> = all.iter().filter(|y| y.end.as_str() <= cut_end(*cut).as_str()).cloned().collect();
            c.panels.insert(*cut, panel_of(k, &upto));
            c.obs.push(ObsInput { cut: *cut, filed: format!("{}-02-20", cut + 1), template: "standard".into(), years: upto });
        }
        c
    }

    /// Daily closes from 2009-01-01: a trend that differs by company.
    fn close(k: usize, day: i64) -> f64 {
        let a = mapcheck::dates::parse("2009-01-01").unwrap();
        20.0 + 0.3 * k as f64 + 0.004 * (day - a) as f64 * (1.0 + 0.02 * (k % 5) as f64) + 2.0 * ((day - a) as f64 * 0.05 + k as f64).sin()
    }

    fn series(k: usize) -> Vec<(String, f64)> {
        let (a, z) = (mapcheck::dates::parse("2009-01-01").unwrap(), mapcheck::dates::parse("2023-12-31").unwrap());
        (a..=z).map(|d| (mapcheck::dates::format(d), close(k, d))).collect()
    }

    struct Free(Vec<String>);
    impl UniverseSource for Free {
        fn label(&self) -> String {
            "a fixture with the companies that left".into()
        }
        fn survivorship_free(&self) -> bool {
            true
        }
        fn tickers_at(&self, _cut: i32) -> Vec<String> {
            self.0.clone()
        }
        fn leavers_after(&self, _cut: i32) -> Option<Vec<(String, usize)>> {
            Some(vec![("merger".into(), 2)])
        }
    }

    fn report<'a>(u: &'a dyn UniverseSource, poison: PoisonResult, inputs: &'a [CompanyInput], rows: &'a [ObsRow], tables: &'a BTreeMap<i32, CutTable>, cuts: &[i32]) -> Report<'a> {
        Report {
            args: "fa dcf walkforward --cuts 2016..2017".into(),
            cuts: cuts.to_vec(),
            universe: u,
            inputs,
            rows,
            tables,
            poison,
            store_commit: "STORE".into(),
            code_commit: "CODE".into(),
            design_commit: "DESIGN".into(),
            price_range: "2009 to 2023".into(),
            seconds: 1.0,
            beta_line: None,
            eval: evaluate(&points(rows, true), cuts, 30),
            blind: None,
        }
    }

    #[test]
    fn a_tiny_end_to_end_gives_rows_with_the_dates_prices_and_returns_of_the_rules_and_a_page() {
        let cuts = [2016, 2017, 2018, 2019];
        let inputs: Vec<CompanyInput> = (0..COMPANIES).map(|k| company(k, &cuts)).collect();
        let tables = tables_of(&inputs, &cuts);
        assert_eq!(tables.len(), 4);
        assert!(tables[&2016].companies == COMPANIES && !tables[&2016].table.cell.is_empty());
        let prices = |t: &str| t.strip_prefix('T').and_then(|n| n.parse::<usize>().ok()).map(series);
        let rules = Rules::default();
        let run = Run { tables: &tables, rules: &rules, curves: None, index: None, poison_prices: None };
        let rows = compute(&inputs, &prices, &run);
        assert_eq!(rows.len(), COMPANIES * 4);
        let r = rows.iter().find(|r| r.ticker == "T03" && r.cut == 2016).unwrap();
        // the filing is on 2017-02-20; the price is the close of the next day
        let (d0, p0) = r.price.unwrap();
        assert_eq!(mapcheck::dates::format(d0), "2017-02-21");
        assert!((p0 - close(3, d0)).abs() < 1e-12);
        let v = r.value.as_ref().expect("a value");
        assert!((v.ratio - v.dist.p50 / p0).abs() < 1e-12);
        // the returns: the price one year (365 days) and three years (1095 days, as `fa dcf returns`) later
        assert!((v.r1.unwrap() - (close(3, d0 + 365) / p0 - 1.0)).abs() < 1e-12);
        assert!((v.r3.unwrap() - (close(3, d0 + 1095) / p0 - 1.0)).abs() < 1e-12);
        // the excess return: the return less the equal weight of all valued names of the cut over the same window
        let names: Vec<usize> = rows.iter().filter(|x| x.cut == 2016 && x.value.is_some()).map(|x| x.ticker[1..].parse().unwrap()).collect();
        let ew1 = names.iter().map(|k| close(*k, d0 + 365) / close(*k, d0) - 1.0).sum::<f64>() / names.len() as f64;
        let ew3 = names.iter().map(|k| close(*k, d0 + 1095) / close(*k, d0) - 1.0).sum::<f64>() / names.len() as f64;
        assert!((v.x1.unwrap() - (v.r1.unwrap() - ew1)).abs() < 1e-9);
        assert!((v.x3.unwrap() - (v.r3.unwrap() - ew3)).abs() < 1e-9);
        // the mean excess of the cut over the names is 0 for the names that share the entry day (same window)
        // the rival ratios come from the last fiscal year of the vintage (FY2016): equity / market cap
        let rev16 = synthetic_years(3)[8].revenue.unwrap();
        assert!((v.ratios.book_to_price.unwrap() - 0.5 * rev16 / (100e6 * p0)).abs() < 1e-9);
        assert!((v.ratios.earnings_yield.unwrap() - 0.09 * rev16 / (100e6 * p0)).abs() < 1e-9);
        // the band row: the model of the vintage against the real FY2017 to FY2019
        let b = r.band.as_ref().expect("a band row");
        assert_eq!(b.year, 2016);
        assert!((b.rev_act[0] - synthetic_years(3)[9].revenue.unwrap()).abs() < 1e-6);

        // part P: the poison run gives the same rows and tables
        let inputs_p: Vec<CompanyInput> = inputs.clone();
        let tables_p = tables_of(&inputs_p, &cuts);
        let run_p = Run { tables: &tables_p, rules: &rules, curves: None, index: None, poison_prices: Some(POISON_PRICES) };
        let rows_p = compute(&inputs_p, &prices, &run_p);
        let poison = compare_poison(&tables, &rows, &tables_p, &rows_p);
        assert!(poison.pass(), "{:?}", poison.differences);

        // the page on the list of today: SURVIVOR BIAS in the first lines, S = FAIL, the total cannot pass
        let universe = TodayList { name: "fixture".into(), tickers: inputs.iter().map(|c| c.ticker.clone()).collect() };
        let page = render(&report(&universe, poison.clone(), &inputs, &rows, &tables, &cuts));
        let lines: Vec<&str> = page.lines().collect();
        assert!(lines[1].starts_with("Store commit: STORE. Code commit: CODE."));
        assert!(lines[2].starts_with("SURVIVOR BIAS") && lines[2].contains("S = FAIL"));
        assert!(lines[3].starts_with("DESIGN VERSION 5: third change after a seen result (version 5)") && lines[4].starts_with("Disclosure (2026-12-01)") && lines[5].starts_with("Years of data") && lines[5].contains("Returns are price returns (no dividends)"));
        assert!(page.contains("| TOTAL |") && page.contains("TOTAL = FAIL: SURVIVOR BIAS"));
        // the scope of the TOTAL and the group rows (validation of the run of record, 2026-12-01)
        assert!(page.contains("TOTAL of the seen cuts 2016-2019 only; no blind cut in this run; not blind (design changed after a seen result)."));
        assert!(page.contains("Run 1 is the record of design version 3 (TOTAL FAIL); this run is the record of design version 5; both stay."));
        assert!(page.contains("come with the M1 universe, in a report page with no pass rule"));
        assert!(page.contains(", DESIGN. The pass rules") && page.contains("Token cost: 0") && page.contains("Variants of the family: 3"));
        assert!(page.contains("design changed after a seen result; not blind") && page.contains("DESIGN VERSION 5"));
        assert!(page.contains("| S | SURVIVOR BIAS (names of today) | FAIL |") && page.contains("| H | mean rank correlation +0.035, Newey-West t 2.59 | FAIL |") && page.contains("| TOTAL | S FAIL, P PASS, H FAIL, B FAIL, V1 FAIL, V2 FAIL, V3 PASS | FAIL |"), "the run 1 rows");
        assert!(page.contains("| H | mean rank correlation -0.041, Newey-West t -2.76 (seed 7) | FAIL |"), "the version 4 rows");
        assert!(page.contains("standard error") && page.contains("2 se =") && page.contains("Placebo distributions (30 runs"));
        assert!(page.contains("not available until M1 (no exit data, no number)"));
        // the order of the first lines
        let at = |s: &str| page.find(s).unwrap_or_else(|| panic!("{s}"));
        assert!(at("Store commit") < at("SURVIVOR BIAS") && at("SURVIVOR BIAS") < at("Years of data") && at("Years of data") < at("Counts for each base year") && at("Counts for each base year") < at("Share of the 10-K filings") && at("Share of the 10-K filings") < at("Run time") && at("Run time") < at("## Pass table"));
        // H first: with a placebo t of 2.0 or more (or no t) the page stops and prints no V row as a result
        let stopped = page.contains("STOPPED AFTER H");
        let v1_line = page.lines().find(|l| l.starts_with("| V1 rank |")).unwrap();
        assert_eq!(stopped, v1_line.contains("not read: H failed first"));
        assert_eq!(stopped, !page.contains("- V1 (3-year return):"));
        // MIN-2 of the code gate: with H forced to FAIL the page stops and prints no V row as a result; with H forced to PASS it does
        let mut failed = report(&universe, poison.clone(), &inputs, &rows, &tables, &cuts);
        failed.eval.h.pass = false;
        let page = render(&failed);
        assert!(page.contains("STOPPED AFTER H"), "an H FAIL stops the page");
        for part in ["| V1 rank |", "| V2 spread |", "| V3 rivals |"] {
            let line = page.lines().find(|l| l.starts_with(part)).unwrap();
            assert!(line.contains("not read: H failed first") && line.ends_with("FAIL (not read) |"), "{part} after an H FAIL: {line}");
        }
        assert!(!page.contains("- V1 (3-year return):"), "no V detail row after an H FAIL");
        let mut passed = report(&universe, poison.clone(), &inputs, &rows, &tables, &cuts);
        passed.eval.h.pass = true;
        let page = render(&passed);
        assert!(!page.contains("STOPPED AFTER H"));
        assert!(!page.lines().find(|l| l.starts_with("| V1 rank |")).unwrap().contains("not read"));
        // the hook: a universe with the companies that left prints no SURVIVOR BIAS and S passes
        let free = Free(inputs.iter().map(|c| c.ticker.clone()).collect());
        let page = render(&report(&free, poison.clone(), &inputs, &rows, &tables, &cuts));
        assert!(!page.contains("SURVIVOR BIAS:") && !page.contains("TOTAL = FAIL: SURVIVOR BIAS"));
        assert!(page.contains("| S survivorship |") && page.contains("universe of each date | PASS"));
        assert!(page.contains("merger 2"));
        // a poison run that moved a row fails the part P
        let moved = PoisonResult { rows: 5, tables: 2, differences: vec!["row A 2016 filed x".into()] };
        assert!(render(&report(&universe, moved, &inputs, &rows, &tables, &cuts)).contains("| FAIL |"));
    }

    /// `--counts-only` refuses the placebo options (it computes no placebo), before any store read.
    #[test]
    fn counts_only_refuses_the_placebo_options() {
        let a = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        for extra in [["--placebo-csv", "x.csv"], ["--placebo-seeds", "5"]] {
            let mut args = a(&["--cuts", "2009..2013", "--counts-only", "--cache", "/nonexistent"]);
            args.extend(a(&extra));
            let e = command_inner(Path::new("/nonexistent"), &args).unwrap_err().to_string();
            assert!(e.contains("--counts-only computes no placebo"), "{e}");
        }
    }

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// The guard: a blind cut with neither --counts-only nor --blind-read-of-record is refused before any store read.
    #[test]
    fn a_blind_cut_without_the_flag_is_refused_before_the_store() {
        for cuts in ["2010", "2009..2013", "2012..2018"] {
            let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", cuts, "--cache", "/nonexistent"])).unwrap_err().to_string();
            assert!(e.contains("belong to the blind table"), "{cuts}: {e}");
        }
        // a seen cut passes the guard (and then fails on the missing store, which shows that the guard came first above)
        let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", "2017", "--cache", "/nonexistent"])).unwrap_err().to_string();
        assert!(!e.contains("blind table"), "{e}");
        let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", "2017", "--blind-read-of-record"])).unwrap_err().to_string();
        assert!(e.contains("needs a cut of the blind table"), "{e}");
        let e = command_inner(Path::new("/nonexistent"), &a(&["--cuts", "2010", "--counts-only", "--blind-read-of-record"])).unwrap_err().to_string();
        assert!(e.contains("exclude each other"), "{e}");
    }

    /// --counts-only on a blind cut runs the real command on an empty store: it passes the guard, it never calls `evaluate`, and the page
    /// has no B, H or V line.
    #[test]
    fn counts_only_on_a_blind_cut_calls_no_evaluation_and_prints_no_b_h_or_v() {
        let dir = std::env::temp_dir().join(format!("fa-wf-counts-only-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("_corporate")).unwrap();
        std::fs::write(dir.join("_corporate").join("splits.csv"), "ticker,ex_date,old_rate,new_rate,factor,kind,sec_check,source,status,ex_date_estimated\n").unwrap();
        let tickers = dir.join("tickers.txt");
        std::fs::write(&tickers, "# none\n").unwrap();
        let out = dir.join("page.md");
        let before = EVAL_CALLS.with(|c| c.get());
        command_inner(&dir, &a(&["--cuts", "2010..2011", "--cache", &dir.to_string_lossy(), "--tickers-file", &tickers.to_string_lossy(), "--counts-only", "--out", &out.to_string_lossy()])).unwrap();
        assert_eq!(EVAL_CALLS.with(|c| c.get()), before, "--counts-only called evaluate");
        let page = std::fs::read_to_string(&out).unwrap();
        assert!(page.contains("| 2010 | blind |") && page.contains("| 2011 | blind |"), "{page}");
        for word in ["V1", "V2", "V3", "placebo", "poison", "Pass table", "| B ", "H placebo", "TOTAL"] {
            assert!(!page.contains(word), "the counts-only page has '{word}':\n{page}");
        }
        // the counter works: one direct call of evaluate moves it
        let _ = evaluate(&[], &[2010], 2);
        assert_eq!(EVAL_CALLS.with(|c| c.get()), before + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// --blind-read-of-record is logged before any store read, and a second read of the same cuts under the same design file is refused.
    #[test]
    fn the_blind_read_of_record_is_refused_a_second_time() {
        let repo = std::env::temp_dir().join(format!("fa-wf-blind-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join("analysis/priors")).unwrap();
        std::fs::write(repo.join(DESIGN_FILE), "design text\n").unwrap();
        let args = a(&["--cuts", "2009..2013", "--cache", "/nonexistent", "--blind-read-of-record"]);
        // the first read passes the guard and is logged; it then fails on the missing store
        let e = command_inner(&repo, &args).unwrap_err().to_string();
        assert!(!e.contains("second read"), "{e}");
        let log = std::fs::read_to_string(repo.join(BLIND_READ_LOG)).unwrap();
        assert_eq!(log.lines().count(), 2, "{log}");
        assert!(log.lines().nth(1).unwrap().contains("\t2009,2010,2011,2012,2013\t"), "{log}");
        // the second read is refused
        let e = command_inner(&repo, &args).unwrap_err().to_string();
        assert!(e.contains("a second read is refused"), "{e}");
        // cuts that share a start year with the logged read are refused too (guard of any shared year); disjoint cuts, or a changed design file, are a new read
        assert!(command_inner(&repo, &a(&["--cuts", "2010..2013", "--cache", "/nonexistent", "--blind-read-of-record"])).unwrap_err().to_string().contains("second read"));
        assert!(!command_inner(&repo, &a(&["--cuts", "2015..2016", "--cache", "/nonexistent", "--blind-read-of-record"])).unwrap_err().to_string().contains("second read"));
        std::fs::write(repo.join(DESIGN_FILE), "design text, changed\n").unwrap();
        assert!(!command_inner(&repo, &args).unwrap_err().to_string().contains("second read"));
        let _ = std::fs::remove_dir_all(&repo);
    }
}
