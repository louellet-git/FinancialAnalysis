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
/// Paths of the value model of each observation (as `fa dcf returns`) and of the band model (as `fa dcf pit`).
pub const VALUE_PATHS: usize = 1000;
pub const BAND_PATHS: usize = 2000;
/// The seed of the models and of the placebo (design, part H).
pub const SEED: u64 = 7;
/// Shuffles of part V1 (design: 1,000, inside each cut). The seed of shuffle `k` is `SHUFFLE_SEED_BASE + k`.
pub const SHUFFLES: usize = 1000;
pub const SHUFFLE_SEED_BASE: u64 = 10_000;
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
  --placebo-seeds N  add a report-only section: the placebo of part H for the seeds 1 to N (the distribution of the mean and of t; default 0 = off)
  --placebo-csv F    with --placebo-seeds: write one CSV row a seed (mean, t in four forms, V2 and V3 forms under the placebo)";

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
    let mut c = CompanyInput { ticker: ticker.to_string(), first_filing: facts.annual_filing_dates().first().cloned(), ..Default::default() };
    if !facts.has_us_gaap() {
        c.no_gaap = true;
        return Some(c);
    }
    let to = super::share_basis::to_for(cache, ticker, splits);
    for cut in cuts {
        if let Some(p) = panel_at(registry, ticker, &facts, *cut, poison) {
            c.panels.insert(*cut, p);
        }
        c.obs.extend(observations_of(registry, ticker, &facts, *cut, splits, &to, poison));
    }
    c.final_years = years_of_facts(registry, ticker, &facts, splits, &to);
    Some(c)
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
fn band_row(c: &CompanyInput, o: &ObsInput, tab: &CutTable, run: &Run) -> Option<PitObs> {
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
#[derive(Debug, Clone)]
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

/// The signal of a cut with its values permuted inside the cut (design version 4: the shuffle group is the cut, not the filing date).
pub fn shuffle_cut(v: &CutVec, seed: u64) -> Vec<f64> {
    shuffle_in_groups(&v.sig, &vec![i64::from(v.cut); v.sig.len()], seed)
}

/// The rank correlation of a cut, with the signal shuffled inside the cut when `seed` is given.
pub fn rho(v: &CutVec, seed: Option<u64>) -> Option<f64> {
    match seed {
        None => spearman(&v.sig, &v.ret),
        Some(s) => spearman(&shuffle_cut(v, s), &v.ret),
    }
}

/// Part V1: the mean rank correlation over the cuts with its error bars.
#[derive(Debug, Clone)]
pub struct V1 {
    pub per_cut: Vec<(i32, usize, f64)>,
    pub mean: f64,
    pub nw: Option<Nw>,
    pub cluster: Option<Slope>,
    /// The 95th percentile of the mean over the cuts of the shuffles, and the share of shuffles at or above the real mean.
    pub p95: f64,
    pub share_above: f64,
    pub shuffles: usize,
    pub pass: bool,
}

pub fn v1(cvs: &[CutVec], horizon: usize, shuffles: usize) -> V1 {
    let per_cut: Vec<(i32, usize, f64)> = cvs.iter().filter_map(|v| Some((v.cut, v.sig.len(), rho(v, None)?))).collect();
    let rhos: Vec<f64> = per_cut.iter().map(|x| x.2).collect();
    let mean = if rhos.is_empty() { f64::NAN } else { rhos.iter().sum::<f64>() / rhos.len() as f64 };
    let nw = newey_west(&rhos, nw_lags(horizon));
    // the pooled slope of the z-ranks (mean of the rank correlations, weighted by the number of points), two-way clusters
    let mut obs = Vec::new();
    for v in cvs {
        let (x, y) = (z_ranks(&v.sig), z_ranks(&v.ret));
        for i in 0..x.len() {
            obs.push(Clustered { x: x[i], y: y[i], year: v.cut as usize, company: v.company[i] });
        }
    }
    let cluster = two_way_slope(&obs);
    let null: Vec<f64> = (0..shuffles)
        .into_par_iter()
        .map(|k| {
            let r: Vec<f64> = cvs.iter().filter_map(|v| rho(v, Some(SHUFFLE_SEED_BASE + k as u64))).collect();
            r.iter().sum::<f64>() / r.len().max(1) as f64
        })
        .collect();
    let (p95, share_above) = if null.is_empty() { (f64::NAN, f64::NAN) } else { (percentile_of(&null, 95.0), null.iter().filter(|x| **x >= mean).count() as f64 / null.len() as f64) };
    let pass = mean > 0.0 && nw.is_some_and(|n| n.t >= T_MIN) && cluster.is_some_and(|c| c.t >= T_MIN) && mean > p95;
    V1 { per_cut, mean, nw, cluster, p95, share_above, shuffles, pass }
}

/// Part H: the placebo. The same test with P50 / price shuffled inside each cut (seed 7; version 4): the t must be below 2.0 in size.
#[derive(Debug, Clone)]
pub struct Placebo {
    pub mean: f64,
    pub nw: Option<Nw>,
    pub pass: bool,
}

pub fn placebo(cvs: &[CutVec], horizon: usize) -> Placebo {
    let r: Vec<f64> = cvs.iter().filter_map(|v| rho(v, Some(SEED))).collect();
    let mean = if r.is_empty() { f64::NAN } else { r.iter().sum::<f64>() / r.len() as f64 };
    let nw = newey_west(&r, nw_lags(horizon));
    // no t (too few cuts, or no variance) is not a pass: the harness is not shown to be right
    let pass = nw.is_some_and(|n| n.t.abs() < T_MIN);
    Placebo { mean, nw, pass }
}

/// A report with no verdict: the placebo of part H for the seeds 1 to `seeds` (only the shuffle changes). It shows the rate at which a
/// correct harness gives |t| of 2.0 or more, for three forms of the t.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceboSeeds {
    pub seeds: usize,
    pub cuts: usize,
    /// Percentiles 5, 50, 95 of the mean rank correlation over the cuts.
    pub mean_q: [f64; 3],
    pub mean_sd: f64,
    /// For each t form (Newey-West 3 lags, Newey-West 0 lags, plain t over the cuts): the percentiles 5, 50, 95 of t, the share of
    /// seeds with |t| >= 2, and the share with a mean above 0 and t >= 2 (the t part of a false V1 pass).
    pub forms: Vec<(&'static str, [f64; 3], f64, f64)>,
    /// The seeds with no t (no variance) are left out of the shares.
    pub seed7: Option<(f64, f64)>,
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

/// One seed of the placebo (design version 4: P50 / price shuffled inside each cut; the returns are the excess returns).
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
    /// V3 form against each rival (the score shuffled, the rival not): mean paired difference and its Newey-West t.
    pub v3: [(f64, Option<f64>); 3],
}

/// The points with P50 / price permuted inside each cut (all points of the cut that have a score).
pub fn shuffled_points(pts: &[Pt], cuts: &[i32], seed: u64) -> Vec<Pt> {
    let mut out = pts.to_vec();
    for cut in cuts {
        let idx: Vec<usize> = (0..pts.len()).filter(|i| pts[*i].cut == *cut).collect();
        let vals: Vec<f64> = idx.iter().map(|i| pts[*i].ratio).collect();
        let sh = shuffle_in_groups(&vals, &vec![i64::from(*cut); vals.len()], seed);
        for (k, i) in idx.iter().enumerate() {
            out[*i].ratio = sh[k];
        }
    }
    out
}

/// The rival signals of part V3 (name, picker).
pub fn rivals() -> [(&'static str, Pick); 3] {
    [("free cash flow yield", |p| p.fcf_yield), ("earnings yield", |p| p.earnings_yield), ("book to price", |p| p.book_to_price)]
}

/// The placebo rows for the seeds 1 to `seeds` (only the shuffle changes). The V1 columns use the cut vectors of the score and the
/// excess 3-year return (the shuffle of `rho`, so the seed 7 row equals part H). The V2 and V3 columns shuffle P50 / price inside each cut
/// over all its points; the rivals are not shuffled.
pub fn placebo_rows(pts: &[Pt], cuts: &[i32], seeds: usize) -> Vec<PlaceboRow> {
    let cvs = cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r3);
    (1..=seeds as u64)
        .into_par_iter()
        .map(|seed| {
            let r: Vec<f64> = cvs.iter().filter_map(|v| rho(v, Some(seed))).collect();
            let mean = r.iter().sum::<f64>() / r.len().max(1) as f64;
            let mut obs = Vec::new();
            for v in &cvs {
                let (x, y) = (z_ranks(&shuffle_cut(v, seed)), z_ranks(&v.ret));
                for i in 0..x.len() {
                    obs.push(Clustered { x: x[i], y: y[i], year: v.cut as usize, company: v.company[i] });
                }
            }
            let sp = shuffled_points(pts, cuts, seed);
            let two = v2(&sp, cuts, 1);
            let rv = rivals();
            let v3r: Vec<(f64, Option<f64>)> = rv.iter().map(|(n, f)| {
                let x = v3(&sp, cuts, n, f, 3);
                (x.mean_diff, x.nw.map(|n| n.t))
            }).collect();
            PlaceboRow {
                seed,
                mean,
                nw3: newey_west(&r, 3).map(|n| n.t),
                nw0: newey_west(&r, 0).map(|n| n.t),
                plain: plain_t(&r),
                cluster: two_way_slope(&obs).map(|c| c.t),
                v2_share: two.share_positive,
                v2_mean: two.mean_excess,
                v2_t: two.nw.map(|n| n.t),
                v3: [v3r[0], v3r[1], v3r[2]],
            }
        })
        .collect()
}

/// The CSV of the placebo rows (one row a seed; an empty cell is a missing t).
pub fn placebo_csv(rows: &[PlaceboRow]) -> String {
    let f = |x: f64| if x.is_finite() { format!("{x:.6}") } else { String::new() };
    let o = |x: Option<f64>| x.map_or(String::new(), f);
    let mut out = String::from("seed,mean_rank_corr,nw_t_lag3,nw_t_lag0,plain_t,cluster_t,v2_share_positive,v2_mean_excess,v2_nw_t,v3_fcf_diff,v3_fcf_nw_t,v3_earnings_diff,v3_earnings_nw_t,v3_book_diff,v3_book_nw_t\n");
    for r in rows {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            r.seed, f(r.mean), o(r.nw3), o(r.nw0), o(r.plain), o(r.cluster), f(r.v2_share), f(r.v2_mean), o(r.v2_t), f(r.v3[0].0), o(r.v3[0].1), f(r.v3[1].0), o(r.v3[1].1), f(r.v3[2].0), o(r.v3[2].1)
        );
    }
    out
}

/// The summary of the placebo rows.
pub fn placebo_seeds(rows: &[PlaceboRow], cuts: usize) -> PlaceboSeeds {
    let per_seed: Vec<(f64, [Option<f64>; 3])> = rows.iter().map(|r| (r.mean, [r.nw3, r.nw0, r.plain])).collect();
    let seeds = rows.len();
    let means: Vec<f64> = per_seed.iter().map(|x| x.0).collect();
    let m = means.iter().sum::<f64>() / means.len().max(1) as f64;
    let mean_sd = (means.iter().map(|x| (x - m).powi(2)).sum::<f64>() / means.len().max(2).saturating_sub(1) as f64).sqrt();
    let q = |x: &[f64]| if x.is_empty() { [f64::NAN; 3] } else { [percentile_of(x, 5.0), percentile_of(x, 50.0), percentile_of(x, 95.0)] };
    let forms = ["Newey-West, 3 lags (as H)", "Newey-West, 0 lags", "plain t over the cuts"]
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let t: Vec<f64> = per_seed.iter().filter_map(|x| x.1[k]).collect();
            let n = t.len().max(1) as f64;
            let big = t.iter().filter(|v| v.abs() >= T_MIN).count() as f64 / n;
            let pos = per_seed.iter().filter(|x| x.0 > 0.0 && x.1[k].is_some_and(|v| v >= T_MIN)).count() as f64 / n;
            (*name, q(&t), big, pos)
        })
        .collect();
    let seed7 = per_seed.get(6).map(|x| (x.0, x.1[0].unwrap_or(f64::NAN)));
    PlaceboSeeds { seeds, cuts, mean_q: q(&means), mean_sd, forms, seed7 }
}

/// Part V2: the top quintile of P50 / price against the equal weight of the scored names of the same cut, at one year.
#[derive(Debug, Clone)]
pub struct V2 {
    /// (cut, points, mean return of the top quintile, mean return of all, excess)
    pub per_cut: Vec<(i32, usize, f64, f64, f64)>,
    pub share_positive: f64,
    pub mean_excess: f64,
    pub nw: Option<Nw>,
    pub pass: bool,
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
    let pass = horizon == 1 && share_positive >= V2_CUTS_MIN && mean_excess > 0.0 && nw.is_some_and(|n| n.t >= T_MIN);
    V2 { per_cut, share_positive, mean_excess, nw, pass }
}

/// Part V3: P50 / price against one rival, on the same names and dates, cut by cut.
#[derive(Debug, Clone)]
pub struct V3 {
    pub rival: &'static str,
    /// (cut, points, rho of P50 / price, rho of the rival, difference)
    pub per_cut: Vec<(i32, usize, f64, f64, f64)>,
    pub mean_diff: f64,
    pub nw: Option<Nw>,
    pub beaten: bool,
}

pub fn v3(pts: &[Pt], cuts: &[i32], rival: &'static str, pick: &dyn Fn(&Pt) -> Option<f64>, horizon: usize) -> V3 {
    let ret = |p: &Pt| if horizon == 1 { p.r1 } else { p.r3 };
    let mut per_cut = Vec::new();
    for cut in cuts {
        let set: Vec<(&Pt, f64, f64)> = pts.iter().filter(|p| p.cut == *cut).filter_map(|p| Some((p, pick(p)?, ret(p)?))).collect();
        if set.len() < MIN_YEAR_OBS {
            continue;
        }
        let r: Vec<f64> = set.iter().map(|x| x.2).collect();
        let (Some(a), Some(b)) = (spearman(&set.iter().map(|x| x.0.ratio).collect::<Vec<_>>(), &r), spearman(&set.iter().map(|x| x.1).collect::<Vec<_>>(), &r)) else { continue };
        per_cut.push((*cut, set.len(), a, b, a - b));
    }
    let d: Vec<f64> = per_cut.iter().map(|x| x.4).collect();
    let mean_diff = if d.is_empty() { f64::NAN } else { d.iter().sum::<f64>() / d.len() as f64 };
    let nw = newey_west(&d, nw_lags(horizon));
    let beaten = mean_diff > 0.0 && nw.is_some_and(|n| n.t >= T_MIN);
    V3 { rival, per_cut, mean_diff, nw, beaten }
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

/// The verdicts of all parts for a set of cuts.
pub struct Parts {
    pub v1: V1,
    pub v1_1y: V1,
    pub placebo: Placebo,
    pub v2: V2,
    pub v2_3y: V2,
    pub v3: Vec<V3>,
    /// (cuts, mean, Newey-West) of V1 at 3 years inside each filing month.
    pub month: (Vec<(i32, usize, f64)>, f64, Option<Nw>),
}

/// V1 to V3 and H for the cuts in `cuts` (the 3-year horizon for V1, H and V3; the 1-year horizon for V2).
pub fn parts(pts: &[Pt], cuts: &[i32], shuffles: usize) -> Parts {
    let cv3 = cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r3);
    let cv1 = cut_vecs(pts, cuts, &|p| Some(p.ratio), &|p| p.r1);
    let rivals = rivals();
    Parts {
        v1: v1(&cv3, 3, shuffles),
        v1_1y: v1(&cv1, 1, 0),
        placebo: placebo(&cv3, 3),
        v2: v2(pts, cuts, 1),
        v2_3y: v2(pts, cuts, 3),
        v3: rivals.iter().map(|(n, f)| v3(pts, cuts, n, f, 3)).collect(),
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

/// The lines of one set of V1, V2 and V3 results.
fn render_parts(out: &mut String, p: &Parts, label: &str) {
    let _ = writeln!(out, "{label}");
    let nw = p.v1.nw;
    let cl = p.v1.cluster;
    let _ = writeln!(
        out,
        "- V1 (3-year return): mean rank correlation {} over {} cuts; Newey-West t {}; two-way cluster t {}; 95th percentile of {} shuffles {}; share of shuffles at or above the real mean {:.3}. Rule met: {}.",
        f3(p.v1.mean),
        p.v1.per_cut.len(),
        t1(nw.map(|n| n.t)),
        t1(cl.map(|c| c.t)),
        p.v1.shuffles,
        f3(p.v1.p95),
        p.v1.share_above,
        word(p.v1.pass)
    );
    let _ = writeln!(out, "- V1 inside each filing month (a report; the part from the date of the filing goes out): mean rank correlation {} over {} cuts; Newey-West t {}.", f3(p.month.1), p.month.0.len(), t1(p.month.2.map(|n| n.t)));
    let _ = writeln!(out, "- V1 at 1 year (a report): mean rank correlation {} over {} cuts; Newey-West t {}.", f3(p.v1_1y.mean), p.v1_1y.per_cut.len(), t1(p.v1_1y.nw.map(|n| n.t)));
    let _ = writeln!(
        out,
        "- V2 (top quintile less equal weight, 1 year): positive in {} of {} cuts; mean excess {}; Newey-West t {}. Rule met: {}. At 3 years (a report): mean excess {}, t {}.",
        (p.v2.share_positive * p.v2.per_cut.len() as f64).round(),
        p.v2.per_cut.len(),
        pct(p.v2.mean_excess),
        t1(p.v2.nw.map(|n| n.t)),
        word(p.v2.pass),
        pct(p.v2_3y.mean_excess),
        t1(p.v2_3y.nw.map(|n| n.t))
    );
    for r in &p.v3 {
        let _ = writeln!(out, "- V3 against {}: mean difference of the rank correlations {} over {} cuts; Newey-West t {}. Beaten: {}.", r.rival, f3(r.mean_diff), r.per_cut.len(), t1(r.nw.map(|n| n.t)), if r.beaten { "yes" } else { "no" });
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
    pub shuffles: usize,
    /// `--placebo-seeds N` (0: off): the report-only section on the placebo of part H for N seeds.
    pub placebo_seeds: usize,
    /// The placebo rows of `--placebo-seeds` (made by the command; empty: off).
    pub placebo_rows: Vec<PlaceboRow>,
}

/// A cut is blind when a scored filing is on or after the date of the design.
pub fn not_blind(cut: i32) -> bool {
    format!("{}-12-31", cut + 1).as_str() < DESIGN_DATE
}

/// A cut of the blind table: the years before 2014 (M3) and the years scored after the date of the design. Under version 4 the seen
/// cuts are "design changed after a seen result; not blind" and cannot make a PASS of record.
pub fn blind_cut(cut: i32) -> bool {
    cut < 2014 || format!("{}-01-01", cut + 1).as_str() > DESIGN_DATE
}

/// The label of a cut on the page.
pub fn cut_label(cut: i32) -> &'static str {
    if blind_cut(cut) {
        "blind"
    } else {
        "design changed after a seen result; not blind"
    }
}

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
pub fn render(r: &Report) -> String {
    let pts = points(r.rows, true);
    let raw_pts = points(r.rows, false);
    let survivor = !r.universe.survivorship_free();
    let all = parts(&pts, &r.cuts, r.shuffles);
    let cells = band_cells(r.rows, &r.cuts);
    let b_share = if cells.is_empty() { 0.0 } else { cells.iter().filter(|c| c.ok).count() as f64 / cells.len() as f64 };
    let b_pass = !cells.is_empty() && b_share >= BAND_CELLS_MIN;
    let s_pass = !survivor;
    // H first (design version 4): with a placebo t of 2.0 or more in size (or no t), no V row is read as a result
    let stopped = !all.placebo.pass;
    let v3_pass = all.v3.iter().all(|v| v.beaten);
    let verdicts = [("S", s_pass), ("P", r.poison.pass()), ("H", all.placebo.pass), ("B", b_pass), ("V1", !stopped && all.v1.pass), ("V2", !stopped && all.v2.pass), ("V3", !stopped && v3_pass)];
    let total = verdicts.iter().all(|(_, p)| *p);
    let of_record = r.cuts.iter().any(|c| blind_cut(*c));
    let total_word = if total && !of_record { "PASS (not of record: the cuts are seen)" } else { word(total) };
    let vres = |text: String| if stopped { "not read: H failed first (design version 4)".to_string() } else { text };
    let mut o = String::new();
    let _ = writeln!(o, "# Walk-forward test of the automatic model (M2, phase 1)");
    let _ = writeln!(o, "Store commit: {}. Code commit: {}.", r.store_commit, r.code_commit);
    if survivor {
        let _ = writeln!(o, "SURVIVOR BIAS: the universe is {}. The companies that failed or were bought are not in it. S = FAIL, so the total cannot pass. The universe of each date with the companies that left needs ticket M1 (no data yet).", r.universe.label());
    } else {
        let _ = writeln!(o, "Survivorship: the universe is {} with the companies that left.", r.universe.label());
    }
    let _ = writeln!(o, "DESIGN VERSION 4: H, the shuffle group and the return measure changed after run 1 (design version 3, PR 382). Run 1 shuffled the P50 / price inside each filing date, which kept the timing of the filings, and H failed (placebo t 2.59). Version 4 shuffles inside each cut and uses the excess return (the return less the equal weight of the scored names of the same cut over the same window). The cuts below are \"design changed after a seen result; not blind\" and cannot make a PASS of record. The rows of run 1 are in the pass table.");
    let first_year = r.inputs.iter().filter_map(|c| c.first_filing.as_deref()?.get(..4)?.parse::<i32>().ok()).min().map_or("n/a".to_string(), |y| y.to_string());
    let (c0, c1) = (r.cuts.first().copied().unwrap_or(0), r.cuts.last().copied().unwrap_or(0));
    let _ = writeln!(o, "Years of data: facts filed from {first_year}; prices {}; cuts {c0} to {c1} (filings of {} to {}). Returns are price returns (no dividends): the store has no dividends.", r.price_range, c0 + 1, c1 + 1);
    let _ = writeln!(o, "Counts for each base year (cut Y: the 10-K filings of Y + 1; the table uses the facts filed by 31 December of Y):");
    let _ = writeln!(o, "| cut | blind | universe | table companies | 10-K filings | with a price | with a model | with 1-year return | with 3-year return | left (by reason) |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|---|---|");
    for cut in &r.cuts {
        let listed: BTreeSet<String> = r.universe.tickers_at(*cut).into_iter().collect();
        let end = cut_end(*cut);
        let universe = r.inputs.iter().filter(|c| listed.contains(&c.ticker) && c.first_filing.as_deref().is_some_and(|f| f <= end.as_str())).count();
        let rows: Vec<&ObsRow> = r.rows.iter().filter(|x| x.cut == *cut).collect();
        let valued: Vec<&Value> = rows.iter().filter_map(|x| x.value.as_ref()).collect();
        let left = r.universe.leavers_after(*cut).map_or("not available until M1".to_string(), |l| l.iter().map(|(why, n)| format!("{why} {n}")).collect::<Vec<_>>().join(", "));
        let _ = writeln!(
            o,
            "| {cut} | {} | {universe} | {} | {} | {} | {} | {} | {} | {left} |",
            cut_label(*cut),
            r.tables.get(cut).map_or(0, |t| t.companies),
            rows.len(),
            rows.iter().filter(|x| x.price.is_some()).count(),
            valued.len(),
            valued.iter().filter(|v| v.r1.is_some()).count(),
            valued.iter().filter(|v| v.r3.is_some()).count()
        );
    }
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
    let _ = writeln!(o, "Run time: {:.0} s (both runs: the test and the poison run). Token cost: 0 (a scheduled run has no agent). Variants of the family: 2 (design version 3 run 1, and this run of version 4; the deflated measures use 2; this run: the default model, {VALUE_PATHS} value paths, {BAND_PATHS} band paths, seed {SEED}; a changed option is a new variant; the ladder L1 to L4 of phase 2 is not run).", r.seconds);
    if let Some(w) = &r.beta_line {
        let _ = writeln!(o, "{}", w.trim());
    }
    let _ = writeln!(o, "\n## Pass table");
    let _ = writeln!(o, "Design: `{DESIGN_FILE}`, commit {}. The pass rules are those of its section 4 and are not tuned in this run. A PASS is \"consistent with\" an edge, not a proof. The cuts are labelled \"design changed after a seen result; not blind\": their scored years are before {DESIGN_DATE}.", r.design_commit);
    let _ = writeln!(o, "Command: `{}`", r.args);
    let _ = writeln!(o, "| part | rule (design section 4) | result | verdict |");
    let _ = writeln!(o, "|---|---|---|---|");
    let _ = writeln!(o, "| S survivorship | every cut has the universe of its date with the companies that left | {} | {} |", if survivor { "SURVIVOR BIAS (names of today)" } else { "universe of each date" }, word(s_pass));
    let _ = writeln!(o, "| P point in time | the poison run gives the same rows | {} rows and {} tables compared, {} differences{} | {} |", r.poison.rows, r.poison.tables, r.poison.differences.len(), if r.poison.differences.is_empty() { String::new() } else { format!(" (first: {})", r.poison.differences[0]) }, word(r.poison.pass()));
    let _ = writeln!(o, "| H placebo | P50 / price shuffled inside each cut, seed {SEED}, excess returns: t below {T_MIN} in size | mean rank correlation {}, Newey-West t {} | {} |", f3(all.placebo.mean), t1(all.placebo.nw.map(|n| n.t)), word(all.placebo.pass));
    let _ = writeln!(o, "| B bands | the T1 rule (inside 75% to 85%, each tail 5% to 15%) in at least 80% of the cells | {} of {} cells ({:.0}%) | {} |", cells.iter().filter(|c| c.ok).count(), cells.len(), 100.0 * b_share, word(b_pass));
    let _ = writeln!(o, "| V1 rank | mean rank correlation above 0, t of {T_MIN} or more by Newey-West and by two-way clusters, above the 95th percentile of {} shuffles | {} | {} |", r.shuffles, vres(format!("mean {}, Newey-West t {}, cluster t {}, 95th percentile {}", f3(all.v1.mean), t1(all.v1.nw.map(|n| n.t)), t1(all.v1.cluster.map(|c| c.t)), f3(all.v1.p95))), if stopped { "FAIL (not read)" } else { word(all.v1.pass) });
    let _ = writeln!(o, "| V2 spread | top quintile beats the equal weight in 60% of the cuts at 1 year and the mean excess has t of {T_MIN} or more | {} | {} |", vres(format!("positive in {:.0}% of {} cuts, mean excess {}, t {}", 100.0 * all.v2.share_positive, all.v2.per_cut.len(), pct(all.v2.mean_excess), t1(all.v2.nw.map(|n| n.t)))), if stopped { "FAIL (not read)" } else { word(all.v2.pass) });
    let _ = writeln!(o, "| V3 rivals | P50 / price beats each rival, paired t of {T_MIN} or more | {} | {} |", vres(all.v3.iter().map(|v| format!("{} {} (t {})", v.rival, f3(v.mean_diff), t1(v.nw.map(|n| n.t)))).collect::<Vec<_>>().join("; ")), if stopped { "FAIL (not read)" } else { word(v3_pass) });
    let _ = writeln!(o, "| TOTAL | S, P, H, B, V1, V2 and V3 all pass | {} | {} |", verdicts.iter().map(|(n, p)| format!("{n} {}", word(*p))).collect::<Vec<_>>().join(", "), total_word);
    let _ = writeln!(o, "\nRun 1 (design version 3, the record), as that page printed it, beside the version 4 rows above:");
    let _ = writeln!(o, "| part | run 1 result | run 1 verdict |");
    let _ = writeln!(o, "|---|---|---|");
    for (part, res, verdict) in RUN1_ROWS {
        let _ = writeln!(o, "| {part} | {res} | {verdict} |");
    }
    if stopped {
        let _ = writeln!(o, "\nSTOPPED AFTER H (design version 4, condition 3): the placebo has a t of {} (2.0 or more in size, or no t). No V row is read as a result. The harness is corrected before any V reading.", t1(all.placebo.nw.map(|n| n.t)));
    }
    if survivor {
        let _ = writeln!(o, "TOTAL = FAIL: SURVIVOR BIAS. The rows of the other parts show what the engine does on the names of today; they cannot pass the total.");
    }
    if r.placebo_seeds > 0 {
        let ps = placebo_seeds(&r.placebo_rows, cut_vecs(&pts, &r.cuts, &|p| Some(p.ratio), &|p| p.r3).len());
        let _ = writeln!(o, "\n### Placebo of part H for the seeds 1 to {} (a report; no verdict changes)", ps.seeds);
        let _ = writeln!(o, "Only the shuffle changes (inside each cut, on the excess returns of this run, {} cuts). The harness is correct by construction here, so a share of |t| of 2.0 or more above 5% is the false-fail rate of the H rule as written.", ps.cuts);
        let _ = writeln!(o, "Mean rank correlation over the cuts: 5th percentile {}, median {}, 95th percentile {}, standard deviation {:.3}. Seed 7 (the seed of H): mean {}, Newey-West t {}.", f3(ps.mean_q[0]), f3(ps.mean_q[1]), f3(ps.mean_q[2]), ps.mean_sd, ps.seed7.map_or("n/a".into(), |x| f3(x.0)), ps.seed7.map_or("n/a".into(), |x| format!("{:.2}", x.1)));
        let _ = writeln!(o, "| form of t | t at 5th, 50th, 95th percentile | share of seeds with abs t of 2.0 or more | share with mean above 0 and t of 2.0 or more |");
        let _ = writeln!(o, "|---|---|---|---|");
        for (name, q, big, pos) in &ps.forms {
            let _ = writeln!(o, "| {name} | {:.2}, {:.2}, {:.2} | {:.1}% | {:.1}% |", q[0], q[1], q[2], 100.0 * big, 100.0 * pos);
        }
    }
    let _ = writeln!(o, "\n### Cells of part B (revenue and free cash flow, row of record, T+1 to T+3)");
    let _ = writeln!(o, "| cut | series | horizon | n | below P10 | inside | above P90 | rule |");
    let _ = writeln!(o, "|---|---|---|---|---|---|---|---|");
    for c in &cells {
        let _ = writeln!(o, "| {} | {} | T+{} | {} | {:.1}% | {:.1}% | {:.1}% | {} |", c.cut, c.series, c.horizon, c.n, c.shares[0], c.shares[1], c.shares[2], if c.ok { "ok" } else { "FAILS" });
    }
    let _ = writeln!(o, "A cut has band rows only when the three fiscal years after its base year are filed. A cell with fewer than {MIN_YEAR_OBS} rows is not listed.");
    let _ = writeln!(o, "\n### Rank correlation of each cut (P50 / price with the 3-year excess return)");
    for (cut, n, rho) in all.v1.per_cut.iter().filter(|_| !stopped) {
        let _ = writeln!(o, "- cut {cut} ({}): n {n}, rank correlation {}", cut_label(*cut), f3(*rho));
    }
    let _ = writeln!(o, "\n## Reported with no pass rule");
    if stopped {
        let _ = writeln!(o, "Not read: H failed first (design version 4). The V rows, with and without the years 2020 to 2022, are not printed.");
    } else {
        let calm: Vec<i32> = r.cuts.iter().copied().filter(|c| !(2020..=2022).contains(&(c + 1))).collect();
        let only: Vec<i32> = r.cuts.iter().copied().filter(|c| (2020..=2022).contains(&(c + 1))).collect();
        let list = |v: &[i32]| v.iter().map(i32::to_string).collect::<Vec<_>>().join(", ");
        for (set, name) in [(&pts, "excess return (version 4)"), (&raw_pts, "raw total price return (a report row)")] {
            render_parts(&mut o, &parts(set, &r.cuts, r.shuffles), &format!("### All cuts, {name}"));
            render_parts(&mut o, &parts(set, &calm, r.shuffles), &format!("### Without the scored years 2020 to 2022 (cuts {}), {name}", list(&calm)));
            if !only.is_empty() {
                render_parts(&mut o, &parts(set, &only, r.shuffles), &format!("### Only the scored years 2020 to 2022 (cuts {}), {name}", list(&only)));
            }
        }
    }
    if r.cuts.iter().any(|c| blind_cut(*c)) {
        let blind: Vec<i32> = r.cuts.iter().copied().filter(|c| blind_cut(*c)).collect();
        if !stopped {
            render_parts(&mut o, &parts(&pts, &blind, r.shuffles), &format!("### BLIND TABLE (cuts {}; read one time under version 4)", blind.iter().map(i32::to_string).collect::<Vec<_>>().join(", ")));
        }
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
    let _ = writeln!(o, "- The shuffles permute the signal inside each cut (design version 4). The returns of V1, V2, V3 and H are excess returns: the company return less the equal weight of the scored names of the cut over the same window; the raw returns are report rows.");
    let _ = writeln!(o, "- Phase 2 of the design (calibration change, failure rows, factor exposure, ladder) is not in this page.");
    o
}

// ---------------------------------------------------------------------------------------------
// The command
// ---------------------------------------------------------------------------------------------

fn opt<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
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

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new("git").arg("-C").arg(dir).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// The pre-registration of the design: the file commit (the last commit that changed the design file) and the merge commit that brought it
/// to main (the first merge on the way from the file commit to HEAD).
pub fn design_commit(repo: &Path) -> String {
    let Some(file) = git(repo, &["log", "-1", "--format=%H", "--", DESIGN_FILE]) else { return "not committed".into() };
    let merge = git(repo, &["log", "--merges", "--ancestry-path", &format!("{file}..HEAD"), "--format=%H"]).and_then(|t| t.lines().last().map(str::to_string));
    match merge {
        Some(m) => format!("design {} (merge of PR 384), file commit {}", &m[..7.min(m.len())], &file[..7.min(file.len())]),
        None => format!("file commit {}", &file[..7.min(file.len())]),
    }
}

fn price_file(cache: &Path, ticker: &str) -> Option<Vec<(String, f64)>> {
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
    let known = ["--cuts", "--cache", "--tickers-file", "--out", "--limit", "--placebo-seeds", "--placebo-csv"];
    let mut i = 0;
    while i < args.len() {
        if !known.contains(&args[i].as_str()) {
            return Err(DcfError(format!("unknown option '{}'", args[i])));
        }
        i += 2;
    }
    let cuts = parse_cuts(opt(args, "--cuts").ok_or_else(|| DcfError("--cuts Y1..Y2 is required".into()))?)?;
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
    let placebo_seeds: usize = opt(args, "--placebo-seeds").map_or(Ok(0), |v| v.parse().map_err(|_| DcfError(format!("bad --placebo-seeds '{v}'"))))?;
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
    let placebo_rows = if placebo_seeds > 0 { placebo_rows(&points(&rows, true), &cuts, placebo_seeds) } else { Vec::new() };
    if let Some(path) = opt(args, "--placebo-csv") {
        if placebo_seeds == 0 {
            return Err(DcfError("--placebo-csv needs --placebo-seeds N".into()));
        }
        std::fs::write(path, placebo_csv(&placebo_rows)).map_err(|x| DcfError(format!("{path}: {x}")))?;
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
        shuffles: SHUFFLES,
        placebo_seeds,
        placebo_rows,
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

    /// 4 filing dates with 50 points each: the signal is the return (rank correlation 1 with no shuffle).
    fn informative() -> Vec<CutVec> {
        let (mut sig, mut ret, mut day, mut company) = (vec![], vec![], vec![], vec![]);
        for i in 0..200usize {
            let x = ((i * 37) % 200) as f64;
            sig.push(x);
            ret.push(x);
            day.push(100 + (i / 50) as i64);
            company.push(i);
        }
        vec![CutVec { cut: 2018, sig, ret, day, company }]
    }

    #[test]
    fn the_placebo_shuffle_is_inside_the_cut_with_a_fixed_seed() {
        let cv = informative();
        assert!((rho(&cv[0], None).unwrap() - 1.0).abs() < 1e-12);
        let a = rho(&cv[0], Some(SEED)).unwrap();
        assert_eq!(a, rho(&cv[0], Some(SEED)).unwrap(), "the same seed gives the same number");
        assert_ne!(a, rho(&cv[0], Some(SEED + 1)).unwrap());
        // the group is the cut, not the filing date: the signal moves across the 4 filing dates, and the set of values of the cut stays
        let s = shuffle_cut(&cv[0], SEED);
        let mut x = s.clone();
        let mut y = cv[0].sig.clone();
        x.sort_by(|p, q| p.total_cmp(q));
        y.sort_by(|p, q| p.total_cmp(q));
        assert_eq!(x, y);
        let by_date = shuffle_in_groups(&cv[0].sig, &cv[0].day, SEED);
        assert_ne!(s, by_date, "a cut shuffle is not a date shuffle");
        let mut first_date: Vec<f64> = s[..50].to_vec();
        let mut orig: Vec<f64> = cv[0].sig[..50].to_vec();
        first_date.sort_by(|p, q| p.total_cmp(q));
        orig.sort_by(|p, q| p.total_cmp(q));
        assert_ne!(first_date, orig, "values leave their filing date");
        // no part of the date level is left: the placebo correlation is noise
        assert!(a.abs() < 0.3, "{a}");
        // recorded output: the placebo correlation of this fixture with seed 7
        assert!((a - recorded_placebo()).abs() < 1e-12, "{a}");
    }

    /// The placebo correlation of `informative()` with seed 7, as the code gave it when the test was written (the stream of
    /// `Rng::for_path` and the Fisher-Yates loop are fixed).
    fn recorded_placebo() -> f64 {
        RECORDED_PLACEBO
    }
    const RECORDED_PLACEBO: f64 = 0.011893797344933623;

    #[test]
    fn the_placebo_seeds_report_has_fixed_answers() {
        // the plain t of 1 2 3 4 5: mean 3, sd sqrt(2.5), t = 3 / (sqrt(2.5) / sqrt(5)) = 3 / sqrt(0.5)
        assert!((plain_t(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap() - 3.0 / 0.5f64.sqrt()).abs() < 1e-12);
        assert!(plain_t(&[1.0, 1.0, 1.0]).is_none());
        let cvs: Vec<CutVec> = (0..5).map(|c| CutVec { cut: 2017 + c, ..informative().remove(0) }).collect();
        let pts: Vec<Pt> = cvs
            .iter()
            .flat_map(|v| (0..v.sig.len()).map(move |i| Pt { cut: v.cut, company: v.company[i], day: v.day[i], ratio: v.sig[i], fcf_yield: Some(v.ret[i]), earnings_yield: Some(-v.ret[i]), book_to_price: Some(v.sig[i]), r1: Some(v.ret[i]), r3: Some(v.ret[i]) }))
            .collect();
        let cuts: Vec<i32> = cvs.iter().map(|v| v.cut).collect();
        let rows = placebo_rows(&pts, &cuts, 40);
        let a = placebo_seeds(&rows, cuts.len());
        assert_eq!((a.seeds, a.cuts, a.forms.len()), (40, 5, 3));
        assert_eq!(rows, placebo_rows(&pts, &cuts, 40), "no random part beyond the seeds");
        // seed 7 of the report is the placebo of part H
        let h = placebo(&cvs, 3);
        assert!((a.seed7.unwrap().0 - h.mean).abs() < 1e-12 && (a.seed7.unwrap().1 - h.nw.unwrap().t).abs() < 1e-9);
        // the rival that is the true signal (book_to_price = sig, unshuffled): the paired difference (shuffled score less rival) is below 0:
        // the score is noise, the rival is the signal
        assert!(rows.iter().all(|r| r.v3[2].0 < 0.0 + 1e-9));
        // the CSV: a header with 15 columns and one row for each seed
        let csv = placebo_csv(&rows);
        assert_eq!(csv.lines().count(), 41);
        assert!(csv.lines().all(|l| l.split(',').count() == 15));
        assert!(csv.lines().nth(7).unwrap().starts_with("7,"));
        // a share is a share
        assert!(a.forms.iter().all(|f| (0.0..=1.0).contains(&f.2) && f.3 <= f.2 + 1e-12));
    }

    #[test]
    fn v1_needs_the_shuffles_the_newey_west_t_and_the_cluster_t() {
        // 6 cuts; the signal is the return plus noise that differs by cut: the rank correlation is high and stable
        let mut cvs = Vec::new();
        for c in 0..6usize {
            let n = 60;
            let ret: Vec<f64> = (0..n).map(|i| ((i * 17 + c * 5) % n) as f64).collect();
            let sig: Vec<f64> = ret.iter().enumerate().map(|(i, r)| r + ((i * 7 + c) % 13) as f64).collect();
            cvs.push(CutVec { cut: 2017 + c as i32, sig, ret, day: (0..n).map(|i| (i / 6) as i64).collect(), company: (0..n).collect() });
        }
        let r = v1(&cvs, 3, 200);
        assert!(r.mean > 0.5, "{}", r.mean);
        assert!(r.p95 < 0.2, "{}", r.p95);
        assert_eq!(r.per_cut.len(), 6);
        // Newey-West needs variance: the rank correlations differ by cut
        assert!(r.nw.is_some() && r.cluster.is_some());
        // a signal with no information fails the rule
        let mut bad = cvs.clone();
        for v in &mut bad {
            v.sig = (0..v.sig.len()).map(|i| ((i * 31) % v.sig.len()) as f64).collect();
        }
        assert!(!v1(&bad, 3, 200).pass);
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
            shuffles: 50,
            placebo_seeds: 0,
            placebo_rows: vec![],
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
        assert!(lines[3].starts_with("DESIGN VERSION 4") && lines[4].starts_with("Years of data") && lines[4].contains("Returns are price returns (no dividends)"));
        assert!(page.contains("| TOTAL |") && page.contains("TOTAL = FAIL: SURVIVOR BIAS"));
        assert!(page.contains("commit DESIGN") && page.contains("Token cost: 0") && page.contains("Variants of the family: 2"));
        assert!(page.contains("design changed after a seen result; not blind") && page.contains("DESIGN VERSION 4"));
        assert!(page.contains("| S | SURVIVOR BIAS (names of today) | FAIL |") && page.contains("| H | mean rank correlation +0.035, Newey-West t 2.59 | FAIL |") && page.contains("| TOTAL | S FAIL, P PASS, H FAIL, B FAIL, V1 FAIL, V2 FAIL, V3 PASS | FAIL |"), "the run 1 rows");
        assert!(page.contains("not available until M1 (no exit data, no number)"));
        // the order of the first lines
        let at = |s: &str| page.find(s).unwrap_or_else(|| panic!("{s}"));
        assert!(at("Store commit") < at("SURVIVOR BIAS") && at("SURVIVOR BIAS") < at("Years of data") && at("Years of data") < at("Counts for each base year") && at("Counts for each base year") < at("Share of the 10-K filings") && at("Share of the 10-K filings") < at("Run time") && at("Run time") < at("## Pass table"));
        // H first: with a placebo t of 2.0 or more (or no t) the page stops and prints no V row as a result
        let stopped = page.contains("STOPPED AFTER H");
        assert_eq!(stopped, page.contains("| V1 rank |") && page.contains("not read: H failed first"));
        assert_eq!(stopped, !page.contains("- V1 (3-year return):"));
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
}
