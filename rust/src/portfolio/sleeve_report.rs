//! `fa portfolio backtest --strategy dcf-sleeve`: the report of the rule `dcf-sleeve-paper-v1` on the signal panel
//! (ticket `T-20261130-sleeve-backtest-report`, chain row S3b). The rule is fixed (`trading/hypotheses/dcf-sleeve-paper-v1.toml`);
//! the report changes nothing in it and is not a test of it: the years were seen when the rule was chosen.
//!
//! What it runs: rules 1 to 4, 6 and 7. Rules 5 and 8 are about paper orders and do not apply. On each sleeve date D of the
//! panel (the calendar `sleeve`; the data cut is the trading day before D) the eligible names are ranked by P50 / close, the data
//! check of rule 7 runs with the code of `fa dcf sleeve` (`dcf::sleeve::select_with_notes`, `check_ticker`), and the engine
//! holds the 20 names at 1/20 with the cost of the run. A refused date (REFUSE) is a date with no trade
//! (`Strategy::keep_positions`). The benchmark is the equal weight of all eligible names on the same dates (rule 6).
//!
//! The panel must be built with the inputs of the rule (the paths, the seed, the table and the tickers file of the rule file): a
//! panel with other inputs is refused with a message that names the field (`panel::check_use`). The command does not run a
//! hypothesis: the harness takes the file with the strategy `value-rank` and an out-of-sample window from 2026-12-01, so it
//! cannot run this rule, and the file is not changed.

use super::cli::{check_options, day_of, load_inputs, opt, refuse_existing, write_new, Inputs};
use super::harness::{self, sha256_hex, LastDay, Scope, UNIVERSE_LABEL};
use super::panel::{PanelRow, Provenance, Want};
use super::risk::{self, Risk};
use super::{rebalance_days, Config, Prices, Rebalance, Report, Strategy, View};
use crate::dcf::sleeve::{self, Candidate, Selection, MAX_FLAGS, MAX_UNCHECKED, NAMES};
use crate::market::prices::PricePoint;
use crate::market::splits::Split;
use crate::trading::algo::report_form::{self, finite, Code, Kind, Line, LinePrices, Prices as FormPrices, ReportForm, Verdict, VerdictResult};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The options of `--strategy dcf-sleeve`. Each takes one value.
pub const OPTIONS: [&str; 17] =
    ["--strategy", "--cache", "--start", "--end", "--rebalance", "--panel", "--rule", "--checks-out", "--names-out", "--page", "--out", "--shuffle", "--placebo-seeds", "--factors", "--report-out", "--read-window", "--read-reason"];

/// The family of the hypothesis files whose windows apply to this report.
const FAMILY: &str = "dcf-sleeve";

/// The default rule file, from the repository root.
pub const RULE_FILE: &str = "trading/hypotheses/dcf-sleeve-paper-v1.toml";

pub const USAGE: &str = "\
fa portfolio backtest --strategy dcf-sleeve --panel FILE --start D [--end D] [OPTIONS]
  The report of the rule dcf-sleeve-paper-v1 (rules 1 to 4, 6 and 7) on a signal panel with the sleeve calendar. It is a
  description of the rule on 2017-2026, not a test and not a run of the hypothesis. No network, no order.
  --panel FILE       the panel (fa portfolio panel --rebalance days of the sleeve): built with the inputs of the rule file (paths, seed,
                     table, tickers file). A panel with other inputs, or of another store or code, is refused with the name of the field.
  --start D          first day, YYYY-MM-DD (use the start of the panel)         --end D  last day (default: the last SPY day)
  --read-window ID --read-reason TEXT   as for backtest: the windows of the family dcf-sleeve apply. The report refuses a run
                     that reaches one and does not name it; with no --end it ends on the day before the first one.
  --rebalance sleeve the only calendar (default)
  --cache DIR        the data store (default <repo>/data/raw): the SEC facts and the prices of the data check of rule 7
  --rule FILE        the rule file (default trading/hypotheses/dcf-sleeve-paper-v1.toml); its id must be dcf-sleeve-paper-v1.
                     The paths, the seed, the table, the tickers file and cost_bp are read from it.
  --checks-out FILE  the log of the data check of each date as CSV (the columns of the log of the paper sleeve; not that file)
  --names-out FILE   the names held after each date as CSV: date, ticker, weight, rank, ratio
  --page FILE        write the page to a file as well as to the screen        --out FILE  the daily value: date, sleeve, benchmark, spy
  --report-out FILE  write the report form of the run (schema 1, JSON; trading/runs/README.md): the lines sleeve, benchmark and SPY, the
                     excess, the trades, the trials and the deflated Sharpe ratio of the page. The verdict is none: the report is not a
                     test. A file that exists is not replaced. Not with --shuffle (a placebo is not a result).
  --shuffle SEED     the PLACEBO: the P50 / close of the eligible names is shuffled inside each date (seeded); the excess over the
                     benchmark must be near 0, else the harness has a drag
  --placebo-seeds N  with the rule run, also the placebo for the seeds 1 to N: the page gives the mean, the spread and the range of the
                     placebo excess, and says if the harness has a drag (the run of record uses 20)
  --factors DIR      the folder with the two zip files of the Kenneth French library (5 factors and momentum, monthly; the newest file of each
                     kind by name). The page then has the regression of the monthly excess on the six factors (aggregates only, never a
                     monthly series). Without it that part is not printed. The part CONTRIBUTIONS BY NAME is always printed.
  Rule 7 per date: a flagged name is skipped and the next takes its place; more than 3 skips, more than 10 picks with the price basis not
  checked, or fewer than 20 names: REFUSE, no trade on that date (the portfolio stays as it is). The benchmark is the equal weight of all
  eligible names (rule 1, a to e) on the same dates with the same cost. No --hypothesis: this is a report of the rule, not a run of it.";

/// The rule file: the part that the report reads.
#[derive(serde::Deserialize)]
struct RuleFile {
    id: String,
    universe: String,
    prior_variants: usize,
    params: RuleParams,
}

#[derive(serde::Deserialize)]
struct RuleParams {
    paths: usize,
    seed: u64,
    table: String,
    cost_bp: f64,
}

/// The inputs of the rule: what a panel must have been built with.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleInputs {
    pub universe: String,
    pub table: String,
    pub paths: usize,
    pub seed: u64,
    pub cost_bp: f64,
    /// The variants of the value signal before the rule file (its `prior_variants`).
    pub prior_variants: usize,
}

/// The trials of the deflated Sharpe ratio of the report: the prior variants of the rule file, plus 1 for the cut at 30
/// billion US$ of revenue, which was chosen on these years (a request of Quality and Risk on PR 381).
pub fn trials(rule: &RuleInputs) -> usize {
    rule.prior_variants + 1
}

/// Read the rule file text. The id must be the one of the sleeve code.
pub fn parse_rule(text: &str) -> Result<RuleInputs, String> {
    let r: RuleFile = toml::from_str(text).map_err(|x| format!("rule file: {x}"))?;
    if r.id != sleeve::RULE_ID {
        return Err(format!("rule file: id {} is not {} (the numbers of the sleeve code are the numbers of {} only)", r.id, sleeve::RULE_ID, sleeve::RULE_ID));
    }
    Ok(RuleInputs { universe: r.universe, table: r.params.table, paths: r.params.paths, seed: r.params.seed, cost_bp: r.params.cost_bp, prior_variants: r.prior_variants })
}

/// What a panel must hold for the rule: the hashes of the tickers file and of the table of the rule, the paths and the seed of
/// the rule. `check_use` compares them with the header of the panel.
pub fn rule_want(rule: &RuleInputs, tickers_sha256: String, table_sha256: String, start: i64, end: i64) -> Want {
    Want { tickers_sha256, table_sha256, paths: rule.paths, seed: rule.seed, start, end }
}

/// The candidates of one date from the rows of the panel of that date. The data cut is `cut` (the trading day before the date).
/// A name has a close only if the close day of its row is the cut day (rule 1 c). A name with no row has no model value
/// (rule 1 a): it is not a candidate. No base revenue: infinite (not below the limit).
pub fn candidates(rows: &[&PanelRow], cut: i64) -> Vec<Candidate> {
    rows.iter()
        .map(|r| Candidate {
            ticker: r.ticker.clone(),
            p50: Some(r.p50),
            base_revenue: r.base_revenue.filter(|x| x.is_finite()).unwrap_or(f64::INFINITY),
            close: (r.close_day == cut && r.close > 0.0).then_some(r.close),
            dollar_volume: r.dollar_volume_med20,
        })
        .collect()
}

/// The placebo of the report (`--shuffle SEED`): the P50 / close ratios of the ELIGIBLE names of one date (rule 1, a to e)
/// are permuted among them (the seeded permutation of `backtest --shuffle`), and each P50 is set to its new ratio times its
/// close. The eligible set, and so the benchmark, does not change; the rank has no information. The excess of the sleeve over
/// the benchmark must then be near 0; if not, the harness has a drag (a request of Quality and Risk on PR 381).
pub fn shuffle_candidates(cands: &mut [Candidate], seed: u64, day: i64) {
    let idx: Vec<usize> = (0..cands.len()).filter(|&i| sleeve::eligible_values(&cands[i]).is_some()).collect();
    let mut ratios: Vec<(String, f64, String)> = idx.iter().map(|&i| (cands[i].ticker.clone(), cands[i].p50.unwrap_or(0.0) / cands[i].close.unwrap_or(1.0), String::new())).collect();
    super::strategies::shuffle_scores(&mut ratios, seed, day);
    for (k, &i) in idx.iter().enumerate() {
        cands[i].p50 = Some(ratios[k].1 * cands[i].close.unwrap_or(1.0));
    }
}

/// The lines of the placebo of the harness: the excess of the shuffled sleeve over the benchmark for each seed, its mean,
/// standard deviation, range, and the count of seeds below the excess of the rule. Empty with no seed.
pub fn placebo_text(placebo: &[f64], real: f64) -> String {
    if placebo.is_empty() {
        return String::new();
    }
    let n = placebo.len() as f64;
    let mean = placebo.iter().sum::<f64>() / n;
    let sd = if placebo.len() > 1 { (placebo.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt() } else { f64::NAN };
    let (lo, hi) = placebo.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
    let below = placebo.iter().filter(|x| **x < real).count();
    let se = sd / n.sqrt();
    let centred = mean.abs() <= 2.0 * se;
    format!(
        "\nPLACEBO OF THE HARNESS ({} seeds: the P50 / close of the eligible names shuffled inside each date; same dates, cost, data check and benchmark)\n\
         excess annual return over the benchmark: mean {} (standard error {}), standard deviation {}, from {} to {}; the rule's excess {} is above {} of {} seeds\n\
         {}\n",
        placebo.len(),
        pct(mean),
        pct(se),
        pct(sd),
        pct(lo),
        pct(hi),
        pct(real),
        below,
        placebo.len(),
        if centred { "the placebo is centred: its mean is inside 2 standard errors of 0 (no drag found in this harness)".to_string() } else { format!("the placebo is NOT centred: a drag of {} a year in this harness; read the excess of the rule against the placebo mean, not against 0", pct(mean)) }
    )
}

/// The result of rules 1 to 3 and 7 on one date.
#[derive(Debug, Clone, PartialEq)]
pub struct DatePlan {
    pub date: i64,
    /// The data cut, `YYYY-MM-DD`.
    pub cut: String,
    pub selection: Selection,
    /// The notes of the data check (ticker, text) of the names that it asked about.
    pub notes: sleeve::Notes,
    /// The tickers that pass rule 1 (a to e), in alphabetical order: the benchmark of rule 6.
    pub eligible: Vec<String>,
}

/// One date: rules 1 to 3 and 7. `check_one` is the data check of one name (`sleeve::check_ticker`).
pub fn plan_date(date: i64, cut: &str, cands: &[Candidate], check_one: &dyn Fn(&str) -> sleeve::CheckResult) -> DatePlan {
    let (selection, notes) = sleeve::select_with_notes(cands, check_one);
    let mut eligible: Vec<String> = cands.iter().filter(|c| sleeve::eligible_values(c).is_some()).map(|c| c.ticker.clone()).collect();
    eligible.sort();
    DatePlan { date, cut: cut.to_string(), selection, notes, eligible }
}

/// The sleeve: the 20 names of each date at 1/20. A refused date keeps the positions.
pub struct SleeveStrategy<'a>(pub &'a BTreeMap<i64, DatePlan>);

fn plan_of(plans: &BTreeMap<i64, DatePlan>, date: i64) -> Result<&DatePlan, String> {
    plans.get(&date).ok_or_else(|| format!("no plan for the rebalance day {}", mapcheck::dates::format(date)))
}

impl Strategy for SleeveStrategy<'_> {
    fn name(&self) -> &str {
        "dcf-sleeve"
    }

    fn weights(&self, view: &View, _universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        Ok(plan_of(self.0, view.date())?.selection.picks.iter().map(|p| (p.ticker.clone(), p.weight)).collect())
    }

    fn keep_positions(&self, view: &View) -> bool {
        plan_of(self.0, view.date()).is_ok_and(|p| p.selection.refuse.is_some())
    }
}

/// The benchmark of rule 6: the equal weight of all eligible names (rule 1, a to e) on the same dates. No data check.
pub struct EligibleEqual<'a>(pub &'a BTreeMap<i64, DatePlan>);

impl Strategy for EligibleEqual<'_> {
    fn name(&self) -> &str {
        "eligible-equal-weight"
    }

    fn weights(&self, view: &View, _universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        let e = &plan_of(self.0, view.date())?.eligible;
        Ok(e.iter().map(|t| (t.clone(), 1.0 / e.len() as f64)).collect())
    }
}

/// The price points of a ticker as they were traded: the store prices are adjusted for the splits up to the last day of the file
/// (`last`), and the share counts of the SEC covers are as filed, so the close of day d is multiplied by the factor of the splits
/// after d (`docs/traps/2026-11-21-split-adjusted-prices-against-filed-shares.md`). The price basis check compares them.
pub fn as_traded(points: Vec<PricePoint>, splits: &[Split], ticker: &str, last: &str) -> Vec<PricePoint> {
    let own: Vec<Split> = splits.iter().filter(|s| s.ticker == ticker).cloned().collect();
    if own.is_empty() {
        return points;
    }
    points
        .into_iter()
        .map(|mut p| {
            let day = p.date.get(..10).unwrap_or(&p.date).to_string();
            p.close *= crate::market::splits::split_factor_for_prices(&own, ticker, &day, last);
            p
        })
        .collect()
}

/// The SEC facts and the prices of the data check, read once for each ticker when the check asks for it.
struct Source {
    cache: PathBuf,
    splits: Vec<Split>,
    /// The `dei` part of the facts only (the check reads nothing else).
    facts: RefCell<HashMap<String, Option<Rc<serde_json::Value>>>>,
    points: RefCell<HashMap<String, Rc<Vec<PricePoint>>>>,
}

impl Source {
    fn new(cache: &Path, splits: Vec<Split>) -> Source {
        Source { cache: cache.to_path_buf(), splits, facts: RefCell::default(), points: RefCell::default() }
    }

    fn facts_of(&self, t: &str) -> Option<Rc<serde_json::Value>> {
        self.facts.borrow_mut().entry(t.to_string()).or_insert_with(|| sleeve::read_facts(&self.cache, t).map(|f| Rc::new(serde_json::json!({ "facts": { "dei": f["facts"]["dei"].clone() } })))).clone()
    }

    fn points_of(&self, t: &str) -> Rc<Vec<PricePoint>> {
        self.points
            .borrow_mut()
            .entry(t.to_string())
            .or_insert_with(|| {
                let raw = crate::market::prices::read_cache(&crate::market::prices::cache_path(&self.cache, t)).unwrap_or_default();
                let last = crate::dcf::share_basis::price_last_date(&self.cache, t).unwrap_or_default();
                Rc::new(as_traded(raw, &self.splits, t, &last))
            })
            .clone()
    }

    /// Rule 7 for one name at the cut: the same function as `fa dcf sleeve`.
    fn check(&self, t: &str, cut: &str) -> sleeve::CheckResult {
        let facts = self.facts_of(t);
        sleeve::check_ticker(facts.as_deref(), &self.points_of(t), cut)
    }
}

/// The kind of a reason of a skip, for the count.
pub fn reason_kind(reason: &str) -> &'static str {
    if reason.starts_with("price basis") {
        "price basis (float against close x shares)"
    } else if reason.starts_with("share count since") {
        "share count since the last 10-K"
    } else if reason == sleeve::NO_FACTS {
        "no SEC facts file"
    } else {
        "other"
    }
}

/// The conditions of rule 7 that a refused date meets (it can meet more than one).
pub fn refuse_conditions(sel: &Selection) -> Vec<&'static str> {
    let mut v = Vec::new();
    if sel.skipped.len() > MAX_FLAGS {
        v.push("more than 3 of the 20 places need a skip");
    }
    if sel.unchecked > MAX_UNCHECKED {
        v.push("more than 10 of the 20 picks with the price basis not checked");
    }
    if sel.picks.len() < NAMES {
        v.push("fewer than 20 names stay");
    }
    v
}

/// The calendar year of each day and the return of each series in it: the last value of the year over the last value of the year
/// before (the start value 1 for the first year). A series is `(dates, values)`. The result: year, then one return for each
/// series (`None`: the series has no day in that year).
pub fn year_table(series: &[(&[i64], &[f64])]) -> Vec<(String, Vec<Option<f64>>)> {
    let year = |d: i64| mapcheck::dates::format(d)[..4].to_string();
    let mut years: Vec<String> = series.iter().flat_map(|(d, _)| d.iter().map(|x| year(*x))).collect();
    years.sort();
    years.dedup();
    let ends: Vec<BTreeMap<String, f64>> = series
        .iter()
        .map(|(d, v)| {
            let mut m = BTreeMap::new();
            for (x, y) in d.iter().zip(v.iter()) {
                m.insert(year(*x), *y); // the last day of a year overwrites the earlier ones
            }
            m
        })
        .collect();
    years
        .iter()
        .map(|y| {
            let rets = ends
                .iter()
                .map(|m| {
                    let last = *m.get(y)?;
                    let before = m.range(..y.clone()).next_back().map_or(1.0, |(_, v)| *v);
                    Some(last / before - 1.0)
                })
                .collect();
            (y.clone(), rets)
        })
        .collect()
}

fn pct(x: f64) -> String {
    format!("{:+.2}%", 100.0 * x)
}

fn opt_pct(x: Option<f64>) -> String {
    x.map_or("n/a".to_string(), pct)
}

/// What the page shows.
pub struct PageInput<'a> {
    pub sleeve: &'a Report,
    pub bench: &'a Report,
    pub plans: &'a BTreeMap<i64, DatePlan>,
    /// The line about the price returns, from the price file of SPY.
    pub price_line: String,
    /// The line about the panel and the run.
    pub run_line: String,
    pub cost_bp: f64,
    /// The trials of the deflated Sharpe ratio (`trials`).
    pub trials: usize,
}

/// The excess of the sleeve over the benchmark by calendar month: the return of each month (from the last value of the month
/// before; the first month from the start value 1) on the days that both series have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonthlyExcess {
    pub mean: f64,
    /// The Newey-West t of the mean, 12 lags (Bartlett weights).
    pub t: f64,
    pub months: usize,
    pub above: usize,
}

pub fn monthly_excess(s_days: &[i64], s_nav: &[f64], b_days: &[i64], b_nav: &[f64]) -> MonthlyExcess {
    let ex: Vec<f64> = monthly_excess_series(s_days, s_nav, b_days, b_nav).into_iter().map(|x| x.1).collect();
    let (mean, t, months) = crate::trading::stats::nw_mean_t(&ex, &vec![true; ex.len()], 12);
    MonthlyExcess { mean, t, months, above: ex.iter().filter(|x| **x > 0.0).count() }
}

/// The monthly excess of `monthly_excess` by month (`YYYYMM`), in month order. The factor regression reads it; no page prints it.
pub fn monthly_excess_series(s_days: &[i64], s_nav: &[f64], b_days: &[i64], b_nav: &[f64]) -> Vec<(i64, f64)> {
    let at: BTreeMap<i64, f64> = b_days.iter().copied().zip(b_nav.iter().copied()).collect();
    let mut last: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for (d, v) in s_days.iter().zip(s_nav) {
        if let Some(w) = at.get(d) {
            last.insert(mapcheck::dates::format(*d)[..7].to_string(), (*v, *w));
        }
    }
    let (mut prev, mut ex) = ((1.0, 1.0), Vec::new());
    for (m, (v, w)) in &last {
        let key = m[..4].parse::<i64>().unwrap_or(0) * 100 + m[5..7].parse::<i64>().unwrap_or(0);
        ex.push((key, (v / prev.0 - 1.0) - (w / prev.1 - 1.0)));
        prev = (*v, *w);
    }
    ex
}

/// The contributions of the names to the excess, by name: the sum over the run, and the sum of the periods that start in 2026.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contrib {
    pub all: BTreeMap<String, f64>,
    pub y2026: BTreeMap<String, f64>,
    /// The same periods from the NAV: the sum of (the sleeve NAV return less the benchmark NAV return). The sleeve NAV is after
    /// its own cost; the contributions use price returns, so they are before the cost of the sleeve. `None`: not computed.
    pub nav_excess: Option<f64>,
}

/// The arithmetic excess of the NAV over the periods of `contributions`: the sum over the periods of the sleeve NAV return
/// less the benchmark NAV return. A period with no value at one end is left out.
pub fn period_nav_excess(starts: &[i64], sleeve: &[(i64, f64)], bench: &[(i64, f64)], end: i64) -> f64 {
    let ret = |s: &[(i64, f64)], a: i64, z: i64| value_asof(s, a).zip(value_asof(s, z)).map(|(x, y)| y / x - 1.0);
    starts
        .iter()
        .enumerate()
        .filter_map(|(i, d0)| {
            let d1 = starts.get(i + 1).copied().unwrap_or(end);
            ret(sleeve, *d0, d1).zip(ret(bench, *d0, d1)).map(|(a, b)| a - b)
        })
        .sum()
}

/// The value of a series `(day, value)` on or before `day`.
fn value_asof(s: &[(i64, f64)], day: i64) -> Option<f64> {
    let i = s.partition_point(|(d, _)| *d <= day);
    i.checked_sub(1).map(|k| s[k].1)
}

/// The contribution of each held name to the excess over the benchmark. A period runs from one rebalance day to the next (the
/// last one to `end`). The contribution of a held name in a period is its weight after the trades of the first day times (its
/// price return over the period less the benchmark return over the same period). The benchmark return comes from `bench`
/// (`(day, value)`). A name with no price at one end of a period has no contribution in it. A period belongs to 2026 if its
/// first day is in 2026.
pub fn contributions(holdings: &[(i64, Vec<(String, f64)>)], prices: &Prices, bench: &[(i64, f64)], end: i64) -> Contrib {
    let mut c = Contrib::default();
    for (i, (d0, weights)) in holdings.iter().enumerate() {
        let d1 = holdings.get(i + 1).map_or(end, |h| h.0);
        let Some(b) = value_asof(bench, *d0).zip(value_asof(bench, d1)).map(|(a, z)| z / a - 1.0) else { continue };
        let in_2026 = mapcheck::dates::format(*d0).starts_with("2026");
        for (t, w) in weights {
            let Some(r) = prices.asof(t, *d0).zip(prices.asof(t, d1)).map(|(a, z)| z.1 / a.1 - 1.0) else { continue };
            let x = w * (r - b);
            *c.all.entry(t.clone()).or_default() += x;
            if in_2026 {
                *c.y2026.entry(t.clone()).or_default() += x;
            }
        }
    }
    c
}

/// The contributions of the run and the same periods from the NAV, as the lines of the page.
fn contributions_page(report: &Report, bench: &Report, prices: &Prices, end: i64) -> String {
    let series = |r: &Report| r.dates.iter().copied().zip(r.nav.iter().copied()).collect::<Vec<_>>();
    let (s, b) = (series(report), series(bench));
    let last = report.dates.last().copied().unwrap_or(end);
    let mut c = contributions(&report.holdings, prices, &b, last);
    let starts: Vec<i64> = report.holdings.iter().map(|h| h.0).collect();
    c.nav_excess = Some(period_nav_excess(&starts, &s, &b, last));
    contributions_text(&c)
}

/// The lines CONTRIBUTIONS BY NAME of the page.
pub fn contributions_text(c: &Contrib) -> String {
    let mut t = String::from("\nCONTRIBUTIONS BY NAME (arithmetic, a description)\n");
    if c.all.is_empty() {
        t.push_str("no contribution: no held name with prices\n");
        return t;
    }
    let mut v: Vec<(&String, f64)> = c.all.iter().map(|(k, x)| (k, *x)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let total: f64 = v.iter().map(|x| x.1).sum();
    let top: f64 = v.iter().take(5).map(|x| x.1).sum();
    let list = |it: Vec<&(&String, f64)>| it.iter().map(|(k, x)| format!("{k} {}", pct(*x))).collect::<Vec<_>>().join(", ");
    t.push_str("contribution of a name in a period = its weight at the start of the period x (its price return less the benchmark return over the period); the periods run from one rebalance date to the next, the last to the last day. The sum is ARITHMETIC (the sum of the period figures): it is not the compounded excess of the page\n");
    t.push_str(&format!("{} names held; the sum of all contributions {} (before the cost of the sleeve: price returns; the benchmark return is after its own cost)\n", v.len(), pct(total)));
    if let Some(n) = c.nav_excess {
        t.push_str(&format!("the same periods from the NAV (after the cost of the sleeve): {}; the difference {} is the cost of the sleeve trades and any part of the sleeve not in a held name with prices\n", pct(n), pct(total - n)));
    }
    t.push_str(&format!("the 5 largest contributors give {} of that sum ({})\n", if total.abs() > 1e-12 { format!("{:.0}%", 100.0 * top / total) } else { "n/a".to_string() }, pct(top)));
    t.push_str(&format!("5 largest: {}\n", list(v.iter().take(5).collect())));
    t.push_str(&format!("5 smallest: {}\n", list(v.iter().rev().take(5).collect())));
    if c.y2026.is_empty() {
        t.push_str("2026: no period that starts in 2026\n");
    } else {
        let mut y: Vec<(&String, f64)> = c.y2026.iter().map(|(k, x)| (k, *x)).collect();
        y.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        t.push_str(&format!("2026 (the periods that start in 2026), by name from the largest: {}; sum {}\n", list(y.iter().collect()), pct(y.iter().map(|x| x.1).sum())));
    }
    t
}

/// The line of QUALITY-STANDARDS section 8: the maximum drawdown of the sleeve against 1.5 times the one of the benchmark.
pub fn drawdown_line(sleeve_dd: f64, bench_dd: f64) -> String {
    let limit = 1.5 * bench_dd;
    let within = sleeve_dd.abs() <= limit.abs();
    format!(
        "maximum drawdown: sleeve {}, benchmark {}, 1.5 x the benchmark {} (QUALITY-STANDARDS section 8): {}",
        pct(-sleeve_dd.abs()),
        pct(-bench_dd.abs()),
        pct(-limit.abs()),
        if within { "the sleeve is within" } else { "the sleeve is BEYOND it" }
    )
}

/// The survivor bias works for the sleeve (a request of Quality and Risk on PR 381).
pub const SURVIVOR_FOR_SLEEVE: &str = "the survivor bias works FOR the sleeve: cheap companies against the model fail more often, and the failed ones are not in today's list, so the excess of the sleeve is an upper value of unknown size until M1";

/// The five first lines of the page, always.
pub fn first_lines(price_line: &str) -> String {
    format!(
        "NOT BLIND: the rule and its 30 billion cut were chosen on 2017-2026 runs; the table of the rule is fitted on all years; a description, not a test\n\
         {UNIVERSE_LABEL}\n\
         {SURVIVOR_FOR_SLEEVE}\n\
         {price_line}\n\
         dollar_volume_med20 is the close x the volume of the price file (adjusted for splits only, prices.meta.json): the 10 million US$ floor is in the dollars of each date\n"
    )
}

/// The SPY report with the SPY value series, so that `risk::risk` reads it.
fn spy_report(r: &Report) -> Report {
    Report { nav: r.bench.clone(), invested: r.bench.clone(), turnover_total: 0.0, trades: Vec::new(), holdings: Vec::new(), ..r.clone() }
}

fn risk_lines(name: &str, k: &Risk, concentration: bool) -> String {
    let day = mapcheck::dates::format;
    let d = &k.drawdown;
    let mut t = format!("{name}\n");
    t.push_str(&format!(
        "  max drawdown {:.1}%: peak {}, trough {}, {}; worst day {} ({}); worst 5 days {} (ending {}); CVaR 95 {} and CVaR 99 {} of {} daily returns\n",
        100.0 * d.depth,
        day(d.peak),
        day(d.trough),
        d.recovery.map_or("not recovered".to_string(), |x| format!("recovered {}", day(x))),
        pct(k.worst_day),
        day(k.worst_day_date),
        pct(k.worst_5d),
        day(k.worst_5d_end),
        pct(k.cvar95),
        pct(k.cvar99),
        k.n_returns
    ));
    if concentration {
        t.push_str(&format!(
            "  exposure mean {:.1}% min {:.1}%; largest weight at the rebalances mean {:.1}% max {:.1}%; effective N mean {:.1} min {:.1}; trades {}, turnover {:.2} a year (one way)\n",
            100.0 * k.exposure_mean,
            100.0 * k.exposure_min,
            100.0 * k.largest_mean,
            100.0 * k.largest_max,
            k.eff_n_mean,
            k.eff_n_min,
            k.trades,
            k.turnover_per_year
        ));
    }
    let stress: Vec<String> = k.stress.iter().map(|(n, v)| format!("{n} {}", v.map_or("not in the run".to_string(), |(x, _)| pct(x)))).collect();
    t.push_str(&format!("  stress windows: {}\n", stress.join("; ")));
    t
}

/// The deflated Sharpe ratio of a series of daily values: the one of the page and of the report form.
fn sleeve_dsr(nav: &[f64], trials: usize) -> Option<risk::Dsr> {
    let rets: Vec<f64> = nav.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
    risk::dsr(&rets, trials, &[])
}

/// The report form of the run: a copy of the numbers of the page, on market prices. The Sharpe ratio of the sleeve is the
/// one of the deflated Sharpe ratio line; the page has none for the benchmark and for SPY, so they are `null`. The verdict
/// is none: the report describes the rule on years that were seen when the rule was chosen.
pub fn report_form_of(s: &Report, b: &Report, trials: usize, code: Code, store_commit: Option<String>) -> ReportForm {
    let day = mapcheck::dates::format;
    let dsr = sleeve_dsr(&s.nav, trials);
    let line = |name: &str, p: &super::Perf, sharpe: Option<f64>| Line { name: name.into(), prices: LinePrices::Market, total_pct: finite(100.0 * p.total), annual_pct: finite(100.0 * p.annual), max_dd_pct: finite(100.0 * p.max_drawdown), sharpe };
    ReportForm {
        schema: report_form::SCHEMA,
        kind: Kind::StockRule,
        strategy: s.strategy.clone(),
        hypothesis: Some(sleeve::RULE_ID.to_string()),
        prices: FormPrices::Market,
        start: s.dates.first().map_or(String::new(), |d| day(*d)),
        end: s.dates.last().map_or(String::new(), |d| day(*d)),
        oos_start: None,
        lines: vec![line(&s.strategy, &s.fund, dsr.as_ref().and_then(|d| finite(d.sharpe_annual))), line(&b.strategy, &b.fund, None), line("SPY", &s.bench_perf, None)],
        excess_pct_yr: finite(100.0 * (s.fund.annual - b.fund.annual)),
        trades: Some(s.trades.len() as u64),
        trials: Some(trials as u64),
        dsr: dsr.as_ref().and_then(|d| finite(d.prob)),
        psr: None,
        code,
        store_commit,
        verdict: Verdict { result: VerdictResult::NoVerdict, reason: "a report of the rule on years that were seen when the rule was chosen; not a test".into() },
        insurance: None,
        worst_month: None,
        windows: Vec::new(),
        price_gap: None,
    }
}

/// Is this `fa portfolio` command one that `main` gives to [`run`] directly? `--report-out` of the sleeve report: the
/// option list of `portfolio/cli.rs` does not have it, and that file is in the key of the score code, so it is not changed.
pub fn takes_report_out(args: &[String]) -> bool {
    args.first().is_some_and(|a| a == "backtest") && opt(args, "--strategy") == Some("dcf-sleeve") && args.iter().any(|a| a == "--report-out") && !args.iter().any(|a| a == "-h" || a == "--help")
}

/// The page of the report.
pub fn render(p: &PageInput) -> String {
    let day = mapcheck::dates::format;
    let (s, b) = (p.sleeve, p.bench);
    let mut t = first_lines(&p.price_line);
    let _ = writeln!(t, "a report of the rule {}, not a run of the hypothesis", sleeve::RULE_ID);
    let _ = writeln!(t, "\nDCF SLEEVE BACKTEST (rule {}: rules 1 to 4, 6 and 7; the rules 5 and 8 are about paper orders)", sleeve::RULE_ID);
    let _ = writeln!(t, "{}", p.run_line);
    let _ = writeln!(
        t,
        "sleeve: the {NAMES} eligible names with the highest P50 / close, equal weight, long only, cost {} bp on each traded value; benchmark: the equal weight of all eligible names on the same dates, same cost; SPY: the close of the price file",
        p.cost_bp
    );
    let _ = writeln!(t, "first position: sleeve {}, benchmark {}; last day {}", s.dates.first().map_or("none".into(), |d| day(*d)), b.dates.first().map_or("none".into(), |d| day(*d)), s.dates.last().map_or("none".into(), |d| day(*d)));
    if s.dates.first() != b.dates.first() {
        let _ = writeln!(t, "WARNING: the series start on different days; the figures of each line are from its own first position");
    }
    let _ = writeln!(t, "\nRESULT (price returns, after the cost)");
    let _ = writeln!(t, "{}", super::perf_line("sleeve", &s.fund));
    let _ = writeln!(t, "{}", super::perf_line("benchmark", &b.fund));
    let _ = writeln!(t, "{}", super::perf_line("SPY", &s.bench_perf));
    let _ = writeln!(t, "excess annual return of the sleeve over the benchmark (the stock choice): {}", pct(s.fund.annual - b.fund.annual));
    let _ = writeln!(t, "excess annual return of SPY over the benchmark (the size and the equal-weight tilt): {}", pct(s.bench_perf.annual - b.fund.annual));
    let _ = writeln!(t, "total return: sleeve {}, benchmark {}, SPY {}", pct(s.fund.total), pct(b.fund.total), pct(s.bench_perf.total));
    let _ = writeln!(t, "SPY has the price return of the price file: the dividends of SPY are not in it, so the SPY line is below its total return");
    let m = monthly_excess(&s.dates, &s.nav, &b.dates, &b.nav);
    let _ = writeln!(
        t,
        "monthly excess of the sleeve over the benchmark: mean {} a month over {} months, above 0 in {}; Newey-West t {:.2} (12 lags). In sample and not blind: no claim of an edge",
        pct(m.mean),
        m.months,
        m.above,
        m.t
    );
    let _ = writeln!(t, "{}", drawdown_line(s.fund.max_drawdown, b.fund.max_drawdown));
    if let Some(d) = sleeve_dsr(&s.nav, p.trials) {
        t.push_str(&risk::render_dsr(&d, &format!("at least {}: the {} prior variants of the rule file and the 30 billion cut chosen on these years; the signal, the universe and the count of 20 names were choices too, so the true count is higher", p.trials, p.trials - 1), true));
        let _ = writeln!(t, "  convention: with no other logged result, SR0 uses the variance of the estimate of this Sharpe ratio as the variance of the trials (risk.rs)");
    }

    let _ = writeln!(t, "\nRISK OUTPUTS (daily returns, historical, no model)");
    let (rs, rb, rspy) = (risk::risk(s), risk::risk(b), risk::risk(&spy_report(s)));
    for (name, k, conc) in [("sleeve", &rs, true), ("benchmark", &rb, true), ("SPY", &rspy, false)] {
        match k {
            Some(k) => t.push_str(&risk_lines(name, k, conc)),
            None => {
                let _ = writeln!(t, "{name}: no risk output (too few days)");
            }
        }
    }

    let _ = writeln!(t, "\nBY YEAR (the return of the calendar year; the first and the last year can be partial; difference in percentage points)");
    let _ = writeln!(t, "{:<6} {:>9} {:>10} {:>9} {:>14} {:>14}", "year", "sleeve", "benchmark", "SPY", "sleeve-bench", "SPY-bench");
    for (y, r) in year_table(&[(&s.dates[..], &s.nav[..]), (&b.dates[..], &b.nav[..]), (&s.dates[..], &s.bench[..])]) {
        let diff = |a: Option<f64>, c: Option<f64>| a.zip(c).map(|(a, c)| a - c);
        let _ = writeln!(t, "{y:<6} {:>9} {:>10} {:>9} {:>14} {:>14}", opt_pct(r[0]), opt_pct(r[1]), opt_pct(r[2]), opt_pct(diff(r[0], r[1])), opt_pct(diff(r[2], r[1])));
    }

    let _ = writeln!(t, "\nTURNOVER AND COST (one way: the sum of traded value / portfolio value / 2)");
    for (name, r) in [("sleeve", s), ("benchmark", b)] {
        let _ = writeln!(t, "{name}: {} rebalance dates, turnover {:.2} in total and {:.2} a year, cost {:.2}% of the start value in total, {} trades, {} targets with no fresh close", r.rebalances, r.turnover_total, r.turnover_total / r.years().max(1e-9), 100.0 * r.cost_total, r.trades.len(), r.skipped);
    }

    let plans: Vec<&DatePlan> = p.plans.values().collect();
    let refused: Vec<&&DatePlan> = plans.iter().filter(|x| x.selection.refuse.is_some()).collect();
    let _ = writeln!(t, "\nDATA CHECK (rule 7) on {} sleeve dates", plans.len());
    let _ = writeln!(t, "REFUSE dates (no trade, the portfolio stays as it is): {}", refused.len());
    for x in &refused {
        let _ = writeln!(t, "  {}: {}", day(x.date), x.selection.refuse.as_deref().unwrap_or(""));
    }
    let mut by_condition: BTreeMap<&str, usize> = BTreeMap::new();
    for x in &refused {
        for c in refuse_conditions(&x.selection) {
            *by_condition.entry(c).or_default() += 1;
        }
    }
    for (c, n) in &by_condition {
        let _ = writeln!(t, "  REFUSE dates with the condition '{c}': {n}");
    }
    let mut by_reason: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut skips, mut price_unchecked, mut share_unchecked) = (0usize, 0usize, 0usize);
    for x in &plans {
        for (_, _, reasons) in &x.selection.skipped {
            skips += 1;
            for r in reasons {
                *by_reason.entry(reason_kind(r)).or_default() += 1;
            }
        }
        for (tk, n) in &x.notes {
            if x.selection.picks.iter().any(|q| &q.ticker == tk) {
                price_unchecked += usize::from(n.starts_with("price basis not checked"));
                share_unchecked += usize::from(n.starts_with("share change not checked"));
            }
        }
    }
    let _ = writeln!(t, "skips (a name skipped on a date): {skips}");
    for (r, n) in &by_reason {
        let _ = writeln!(t, "  by reason: {r}: {n}");
    }
    let n = plans.len().max(1) as f64;
    let _ = writeln!(
        t,
        "picks with a part not checked (name and date pairs): price basis {price_unchecked}, share change {share_unchecked}; mean {:.1} picks a date with the price basis not checked, most {}",
        plans.iter().map(|x| x.selection.unchecked as f64).sum::<f64>() / n,
        plans.iter().map(|x| x.selection.unchecked).max().unwrap_or(0)
    );
    let _ = writeln!(t, "eligible names a date (rule 1, a to e): mean {:.0}, least {}, most {}", plans.iter().map(|x| x.eligible.len() as f64).sum::<f64>() / n, plans.iter().map(|x| x.eligible.len()).min().unwrap_or(0), plans.iter().map(|x| x.eligible.len()).max().unwrap_or(0));

    let _ = writeln!(t, "\nBY DATE (date, eligible names, skips, picks with the price basis not checked, names held after the date, result)");
    for x in &plans {
        let held = s.holdings.iter().find(|h| h.0 == x.date).map_or(0, |h| h.1.len());
        let _ = writeln!(
            t,
            "{} cut {} eligible {:>4} skips {} unchecked {:>2} held {:>2} {}",
            day(x.date),
            x.cut,
            x.eligible.len(),
            x.selection.skipped.len(),
            x.selection.unchecked,
            held,
            if x.selection.refuse.is_some() { "REFUSE" } else { "trade" }
        );
    }
    let _ = writeln!(t, "the names held after each date: the option --names-out; the data check of each date: --checks-out");

    let _ = writeln!(t, "\nLIMITS");
    let _ = writeln!(t, "- The rule and the 30 billion cut come from runs on 2017-2026 and the table is fitted on all years: the result is in sample. Only the paper record after the first order is a test.");
    let _ = writeln!(t, "- The names are today's names (survivor bias): a company that failed or left the lists is not in the universe.");
    let _ = writeln!(t, "- The price basis check reads the close of the price file with the splits taken out (as traded), the covers as filed; dividends are not in the closes.");
    let _ = writeln!(t, "- The 20-day dollar volume of the panel needs 10 days with a volume (the live command needs 20 rows).");
    let _ = writeln!(t, "- A refused date keeps the positions: the weights drift until the next trade. Cost: only the basis points on each traded value; no tax, no market impact.");
    t
}

/// The CSV of the held names: the weights after each date, with the rank and the ratio of a pick of that date.
pub fn names_csv(r: &Report, plans: &BTreeMap<i64, DatePlan>) -> String {
    let mut s = String::from("date,ticker,weight,rank,ratio\n");
    for (d, w) in &r.holdings {
        for (t, x) in w {
            let pick = plans.get(d).and_then(|p| p.selection.picks.iter().find(|q| &q.ticker == t));
            let _ = writeln!(s, "{},{t},{x:.6},{},{}", mapcheck::dates::format(*d), pick.map_or(String::new(), |q| q.rank.to_string()), pick.map_or(String::new(), |q| format!("{:.6}", q.ratio)));
        }
    }
    s
}

/// The CSV of the data check of all dates (the columns of the log of the paper sleeve).
pub fn checks_csv(plans: &BTreeMap<i64, DatePlan>) -> String {
    let mut s = format!("{}\n", sleeve::LOG_HEADER);
    for p in plans.values() {
        for row in sleeve::log_rows(&mapcheck::dates::format(p.date), &p.cut, &p.selection, &p.notes) {
            s.push_str(&row);
            s.push('\n');
        }
    }
    s
}

/// The line about the price returns, from `prices.meta.json` of SPY.
fn price_line(cache: &Path) -> String {
    let meta = crate::market::prices::cache_path(cache, "SPY").with_file_name("prices.meta.json");
    let adjusted = std::fs::read_to_string(meta).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["adjusted"].as_str().map(str::to_string));
    match adjusted.as_deref() {
        Some("splits") => "price returns (no dividends)".to_string(),
        Some(x) => format!("prices adjusted for '{x}' in prices.meta.json of SPY: dividends can be in the returns (not checked)"),
        None => "price returns (no dividends) if the price files are adjusted for splits only; prices.meta.json of SPY is not readable: not checked".to_string(),
    }
}

/// `fa portfolio backtest --strategy dcf-sleeve`.
pub fn run(repo: &Path, args: &[String]) -> Result<(), String> {
    let report_out = args.iter().any(|a| a == "--report-out");
    if report_out {
        // The checks of `portfolio/cli.rs`, which this command line does not go through (`takes_report_out`).
        check_options(args, &OPTIONS)?;
        refuse_existing(args, &["--out", "--checks-out", "--names-out", "--page"])?;
        if opt(args, "--shuffle").is_some() {
            return Err("--report-out does not work with --shuffle: a placebo is not a result".into());
        }
        report_form::may_write(Path::new(opt(args, "--report-out").unwrap_or_default()))?;
    }
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--hypothesis" {
            return Err(format!("--hypothesis: --strategy dcf-sleeve is a report of the rule {}, not a run of the hypothesis. The harness reads the file with the strategy value-rank (the top quintile) and an out-of-sample window from 2026-12-01, so it cannot run this rule, and the file is not changed. Run without --hypothesis", sleeve::RULE_ID));
        }
        if !OPTIONS.contains(&a) {
            return Err(format!("{a} is not an option of --strategy dcf-sleeve: the rule file fixes the paths, the seed, the table, the tickers file and the cost (fa portfolio --help)"));
        }
        i += 2;
    }
    if let Some(x) = opt(args, "--rebalance").filter(|x| *x != "sleeve") {
        return Err(format!("--rebalance '{x}': the rule has the sleeve calendar only"));
    }
    let panel_file = PathBuf::from(opt(args, "--panel").ok_or("--panel is needed (the report reads the model values of a panel; fa portfolio panel)")?);
    let start = day_of(args, "--start")?.ok_or("--start is needed")?;
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    // The state of the code and of the store before the run writes any file.
    let provenance = report_out.then(|| (report_form::code_of_run(Some(repo)), report_form::store_commit_of(&cache)));
    // the registered windows of the rule, before any price or model value is read
    let asked_end = day_of(args, "--end")?;
    let permit = harness::guard_windows(repo, Scope::Family(FAMILY), start, asked_end.map_or(LastDay::Open, LastDay::Asked), args)?;
    // the record of each window that the run reads is written BEFORE any data is read (also a run that fails leaves it)
    let read_files = if permit.reads.is_empty() {
        Vec::new()
    } else {
        let (code, dirty) = harness::code_state(repo);
        let run = serde_json::json!({
            "code": { "commit": code, "dirty": dirty },
            "run": { "start": mapcheck::dates::format(start), "end": permit.known_end(asked_end).map(mapcheck::dates::format) },
            "strategy": "dcf-sleeve", "command": harness::log_args(repo, args), "store": "<store>",
            "history_incomplete": harness::history_state(repo),
        });
        harness::record_window_reads(repo, &permit, &harness::utc_stamp(harness::now_secs()), &run)?
    };
    let factors = match opt(args, "--factors") {
        Some(dir) => Some(super::french::load_factors(&PathBuf::from(dir))?),
        None => None,
    };
    let rule_path = opt(args, "--rule").map(PathBuf::from).unwrap_or_else(|| repo.join(RULE_FILE));
    let rule = parse_rule(&std::fs::read_to_string(&rule_path).map_err(|e| format!("{}: {e}", rule_path.display()))?)?;
    let universe_path = repo.join(&rule.universe);
    let universe_text = std::fs::read_to_string(&universe_path).map_err(|e| format!("{}: {e}", universe_path.display()))?;
    let table_path = repo.join(&rule.table);
    let table_sha = std::fs::read(&table_path).map(|b| sha256_hex(&b)).map_err(|e| format!("{}: {e}", table_path.display()))?;

    let load_args = vec!["--tickers-file".to_string(), universe_path.to_string_lossy().into_owned()];
    let Inputs { tickers, prices, .. } = load_inputs(&load_args, &cache)?;
    let spy_days: Vec<i64> = prices.0["SPY"].iter().map(|x| x.0).collect();
    let (end, cut_note) = match asked_end {
        Some(d) => (d, None),
        None => permit.open_end(*spy_days.last().ok_or("SPY has no prices")?),
    };
    let in_run: Vec<i64> = spy_days.iter().copied().filter(|d| *d >= start && *d <= end).collect();
    let dates = rebalance_days(&in_run, start, end, Rebalance::Sleeve);
    if dates.is_empty() {
        return Err("no sleeve date between the start and the end".into());
    }
    let want = rule_want(&rule, sha256_hex(universe_text.as_bytes()), table_sha, start, end);
    let loaded = super::panel::load_for_backtest(&panel_file, &Provenance::current(&cache), &want, &spy_days, &dates)?;
    if let Some(t) = loaded.universe.iter().find(|t| !tickers.contains(t)) {
        return Err(format!("the panel has the ticker {t}, which has no price file in this run: the panel does not match the store"));
    }
    eprintln!("panel: {} ({} rows, {} tickers); {} sleeve dates; no model is run", panel_file.display(), loaded.rows.len(), loaded.universe.len(), dates.len());

    // the plan of each date: rules 1 to 3 and 7 with the data of the cut
    let mut by_day: BTreeMap<i64, Vec<&PanelRow>> = BTreeMap::new();
    for r in &loaded.rows {
        by_day.entry(r.date).or_default().push(r);
    }
    let index: Vec<(String, f64)> = spy_days.iter().map(|d| (mapcheck::dates::format(*d), 0.0)).collect();
    let source = Source::new(&cache, crate::market::splits::load_splits(&cache)?);
    let placebo_seeds: u64 = match opt(args, "--placebo-seeds") {
        Some(x) => x.parse().map_err(|_| format!("--placebo-seeds {x}: a whole number"))?,
        None => 0,
    };
    let shuffle: Option<u64> = match opt(args, "--shuffle") {
        Some(x) => Some(x.parse().map_err(|_| format!("--shuffle {x}: a whole number"))?),
        None => None,
    };
    // the plans of all dates, with the signal shuffled inside each date when `seed` is given (the placebo)
    let make_plans = |seed: Option<u64>, verbose: bool| -> Result<BTreeMap<i64, DatePlan>, String> {
        let mut plans: BTreeMap<i64, DatePlan> = BTreeMap::new();
        for d in &dates {
            let date_text = mapcheck::dates::format(*d);
            let cut = sleeve::data_cut(&index, &date_text).ok_or_else(|| format!("no trading day before {date_text} in the SPY series"))?;
            let cut_day = mapcheck::dates::parse(&cut).ok_or_else(|| format!("bad cut {cut}"))?;
            let mut cands = candidates(by_day.get(d).map(Vec::as_slice).unwrap_or(&[]), cut_day);
            if let Some(k) = seed {
                shuffle_candidates(&mut cands, k, *d);
            }
            let check_one = |t: &str| source.check(t, &cut);
            plans.insert(*d, plan_date(*d, &cut, &cands, &check_one));
            if verbose {
                eprintln!("{date_text}: {} eligible, {} skips, {}", plans[d].eligible.len(), plans[d].selection.skipped.len(), plans[d].selection.refuse.as_deref().map_or("trade".to_string(), |w| format!("REFUSE ({w})")));
            }
        }
        Ok(plans)
    };
    let plans = make_plans(shuffle, true)?;

    let cfg = Config { start, end, rebalance: Rebalance::Sleeve, cost_bp: rule.cost_bp };
    let report = super::run_mode(&prices, &loaded.universe, &SleeveStrategy(&plans), &cfg, false)?;
    let bench = super::run_mode(&prices, &loaded.universe, &EligibleEqual(&plans), &cfg, false)?;
    // the placebo of the harness (a request of Quality and Risk on PR 381): the same rule with the signal shuffled inside
    // each date, for the seeds 1 to N; its excess over the benchmark must be near 0
    let mut placebo: Vec<f64> = Vec::new();
    for k in 1..=placebo_seeds {
        let pk = make_plans(Some(k), false)?;
        let rk = super::run_mode(&prices, &loaded.universe, &SleeveStrategy(&pk), &cfg, false)?;
        placebo.push(rk.fund.annual - bench.fund.annual);
    }
    let factor_part = match &factors {
        Some(f) => super::french::factor_text(&monthly_excess_series(&report.dates, &report.nav, &bench.dates, &bench.nav).into_iter().collect(), f),
        None => String::new(),
    };
    let run_line = format!(
        "panel {} (sha256 {}: the header holds the build time and the thread count, so a panel built again has another hash and the same results); rule file {} (paths {}, seed {}, table {}, tickers {}); store {}; start {}, end {}",
        panel_file.display(),
        loaded.sha256.get(..12).unwrap_or(&loaded.sha256),
        rule_path.display(),
        rule.paths,
        rule.seed,
        rule.table,
        rule.universe,
        Provenance::current(&cache).store.get(..8).unwrap_or("none"),
        mapcheck::dates::format(start),
        mapcheck::dates::format(end)
    );
    let run_line = cut_note.iter().cloned().chain(read_files.iter().map(|p| format!("window read recorded: {p} (commit it with your work)"))).fold(run_line, |t, l| format!("{t}\n{l}"));
    let page = shuffle.map_or(String::new(), |seed| format!("PLACEBO (--shuffle {seed}): the P50 / close of the eligible names is shuffled inside each date; the rank has no information, so the excess of the sleeve over the benchmark must be near 0 (a check of the harness, not a result)\n")) + &render(&PageInput { sleeve: &report, bench: &bench, plans: &plans, price_line: price_line(&cache), run_line, cost_bp: rule.cost_bp, trials: trials(&rule) }) + &placebo_text(&placebo, report.fund.annual - bench.fund.annual) + &factor_part + &contributions_page(&report, &bench, &prices, end);

    let mut series = String::from("date,sleeve,benchmark,spy\n");
    let at: BTreeMap<i64, f64> = bench.dates.iter().copied().zip(bench.nav.iter().copied()).collect();
    for k in 0..report.dates.len() {
        let _ = writeln!(series, "{},{:.6},{},{:.6}", mapcheck::dates::format(report.dates[k]), report.nav[k], at.get(&report.dates[k]).map_or(String::new(), |v| format!("{v:.6}")), report.bench[k]);
    }
    for (name, text) in [("--checks-out", checks_csv(&plans)), ("--names-out", names_csv(&report, &plans)), ("--page", page.clone()), ("--out", series)] {
        if let Some(path) = opt(args, name) {
            write_new(path, &text)?;
        }
    }
    print!("{page}");
    if let (Some(path), Some((code, store_commit))) = (opt(args, "--report-out"), provenance) {
        let form = report_form_of(&report, &bench, trials(&rule), code, store_commit);
        form.write_new(Path::new(path))?;
        eprintln!("report form: {path}");
        for fault in form.check() {
            eprintln!("report form fault: {fault}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::panel::{check_use, Header};
    use super::super::Prices;
    use super::*;

    fn d(s: &str) -> i64 {
        mapcheck::dates::parse(s).unwrap()
    }

    /// An eligible candidate; the ratio is `ratio`.
    fn cand(t: &str, ratio: f64) -> Candidate {
        Candidate { ticker: t.into(), p50: Some(ratio * 10.0), base_revenue: 1e9, close: Some(10.0), dollar_volume: Some(20e6) }
    }

    fn no_flags(_: &str) -> sleeve::CheckResult {
        (Vec::new(), Vec::new())
    }

    fn names(p: &DatePlan) -> Vec<&str> {
        p.selection.picks.iter().map(|x| x.ticker.as_str()).collect()
    }

    fn row(t: &str, close_day: &str, p50: f64, rev: Option<f64>, dv: Option<f64>) -> PanelRow {
        PanelRow { date: d("2020-03-20"), ticker: t.into(), close_day: d(close_day), close: 10.0, p50, score: p50 / 10.0, accession: String::new(), fcf_yield: None, earnings_yield: None, book_to_price: None, p10: None, p25: None, p75: None, p90: None, mean: None, base_revenue: rev, dollar_volume_med20: dv }
    }

    /// 25 names T00 to T24 with the ratio 25 - i (T00 the highest).
    fn field() -> Vec<Candidate> {
        (0..25).map(|i| cand(&format!("T{i:02}"), (25 - i) as f64)).collect()
    }

    #[test]
    fn contributions_sum_by_name_over_two_periods_and_by_name_in_2026() {
        let (d1, d2, d3) = (d("2025-11-20"), d("2026-03-20"), d("2026-05-20"));
        let prices = Prices(BTreeMap::from([
            ("A".to_string(), vec![(d1, 10.0), (d2, 12.0), (d3, 99.0)]),
            ("B".to_string(), vec![(d1, 20.0), (d2, 22.0), (d3, 20.9)]),
            ("C".to_string(), vec![(d2, 50.0), (d3, 60.0)]),
        ]));
        let bench = [(d1, 1.0), (d2, 1.1), (d3, 1.21)];
        let holdings = vec![(d1, vec![("A".to_string(), 0.5), ("B".to_string(), 0.5)]), (d2, vec![("B".to_string(), 0.4), ("C".to_string(), 0.6)])];
        let c = contributions(&holdings, &prices, &bench, d3);
        let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
        // period 1: bench +10%; A 0.5 x (20% - 10%) = 0.05, B 0.5 x (10% - 10%) = 0
        // period 2: bench +10%; B 0.4 x (-5% - 10%) = -0.06, C 0.6 x (20% - 10%) = 0.06
        assert!(near(c.all["A"], 0.05) && near(c.all["B"], -0.06) && near(c.all["C"], 0.06), "{c:?}");
        assert!(near(c.all.values().sum::<f64>(), 0.05));
        assert_eq!(c.y2026.keys().map(String::as_str).collect::<Vec<_>>(), ["B", "C"]);
        assert!(near(c.y2026["B"], -0.06) && near(c.y2026["C"], 0.06));
        let t = contributions_text(&c);
        assert!(t.contains("CONTRIBUTIONS BY NAME (arithmetic, a description)"));
        assert!(t.contains("3 names held; the sum of all contributions +5.00% (before the cost of the sleeve"), "{t}");
        assert!(!t.contains("the same periods from the NAV"), "no NAV line when it is not computed");
        // MIN-1 of the gate: the NAV line and the difference. Sleeve NAV 1.0 -> 1.14 -> 1.254 (+14%, +10%); bench +10%, +10%:
        // NAV excess 0.04 + 0.00 = 0.04; contributions 0.05; difference +1.00%
        let nav = [(d1, 1.0), (d2, 1.14), (d3, 1.254)];
        assert!((period_nav_excess(&[d1, d2], &nav, &bench, d3) - 0.04).abs() < 1e-12);
        let t2 = contributions_text(&Contrib { nav_excess: Some(period_nav_excess(&[d1, d2], &nav, &bench, d3)), ..c.clone() });
        assert!(t2.contains("the same periods from the NAV (after the cost of the sleeve): +4.00%; the difference +1.00%"), "{t2}");
        assert!(t.contains("the 5 largest contributors give 100% of that sum (+5.00%)"), "{t}");
        assert!(t.contains("5 largest: C +6.00%, A +5.00%, B -6.00%"), "{t}");
        assert!(t.contains("5 smallest: B -6.00%, A +5.00%, C +6.00%"), "{t}");
        assert!(t.contains("2026 (the periods that start in 2026), by name from the largest: C +6.00%, B -6.00%; sum "), "{t}");
    }

    fn series(name: &str, nav: [f64; 5], spy: [f64; 5]) -> Report {
        let dates: Vec<i64> = ["2020-01-02", "2020-01-03", "2020-01-06", "2020-01-07", "2021-01-02"].iter().map(|x| d(x)).collect();
        Report {
            strategy: name.into(),
            fund: super::super::perf(&nav, &dates),
            bench_perf: super::super::perf(&spy, &dates),
            dates,
            nav: nav.to_vec(),
            bench: spy.to_vec(),
            rebalances: 1,
            turnover_total: 0.5,
            cost_total: 0.0,
            skipped: 0,
            stale_sales: 0,
            cash_days: 0,
            scored: Vec::new(),
            targets: Vec::new(),
            trades: Vec::new(),
            invested: nav.to_vec(),
            holdings: Vec::new(),
            signals: Vec::new(),
        }
    }

    #[test]
    fn the_report_form_of_a_fixed_input_copies_the_numbers_of_the_page() {
        let s = series("dcf-sleeve", [1.0, 1.1, 0.99, 1.1, 1.21], [1.0, 1.0, 1.0, 1.0, 1.05]);
        let b = series("eligible-equal-weight", [1.0, 1.05, 1.0, 1.02, 1.1], [1.0, 1.0, 1.0, 1.0, 1.05]);
        let code = Code { commit: Some("abc123".into()), dirty: false };
        let f = report_form_of(&s, &b, 17, code, Some("def456".into()));
        assert_eq!(f.check(), Vec::<String>::new());
        assert_eq!((f.kind, f.prices, f.strategy.as_str(), f.hypothesis.as_deref()), (Kind::StockRule, FormPrices::Market, "dcf-sleeve", Some("dcf-sleeve-paper-v1")));
        assert_eq!((f.start.as_str(), f.end.as_str(), f.oos_start.clone(), f.trades, f.trials), ("2020-01-02", "2021-01-02", None, Some(0), Some(17)));
        assert_eq!(f.lines.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["dcf-sleeve", "eligible-equal-weight", "SPY"]);
        let near = |a: Option<f64>, b: f64| assert!((a.unwrap() - b).abs() < 1e-9, "{a:?} {b}");
        // 366 days: annual = nav ^ (365.25 / 366) - 1. The drawdown of the sleeve is 0.99 / 1.1 - 1 = -10%.
        let annual = |end: f64| 100.0 * (end.powf(365.25 / 366.0) - 1.0);
        for (i, (total, dd, end)) in [(21.0, -10.0, 1.21), (10.0, 100.0 * (1.0 / 1.05 - 1.0), 1.1), (5.0, 0.0, 1.05)].into_iter().enumerate() {
            near(f.lines[i].total_pct, total);
            near(f.lines[i].annual_pct, annual(end));
            near(f.lines[i].max_dd_pct, dd);
        }
        near(f.excess_pct_yr, annual(1.21) - annual(1.1));
        // The daily returns are +10%, -10%, +11.11%, +10%: mean 0.052777..., standard deviation (ddof 1) 0.101853...
        let rets = [0.1, -0.1, 1.1 / 0.99 - 1.0, 0.1];
        let mean = rets.iter().sum::<f64>() / 4.0;
        let sd = (rets.iter().map(|x: &f64| (x - mean).powi(2)).sum::<f64>() / 3.0).sqrt();
        near(f.lines[0].sharpe, mean / sd * 252f64.sqrt());
        assert_eq!((f.lines[1].sharpe, f.lines[2].sharpe, f.psr, f.verdict.result), (None, None, None, VerdictResult::NoVerdict));
        assert_eq!(f.dsr, Some(sleeve_dsr(&s.nav, 17).unwrap().prob));
        // A series with no figure gives null, not NaN.
        let none = report_form_of(&Report { fund: super::super::perf(&[], &[]), nav: Vec::new(), ..s.clone() }, &b, 17, f.code.clone(), None);
        assert_eq!((none.lines[0].total_pct, none.lines[0].annual_pct, none.excess_pct_yr, none.dsr, none.lines[0].sharpe), (None, None, None, None, None));
        assert!(!none.log_line().contains("NaN"));
    }

    #[test]
    fn only_the_sleeve_backtest_with_report_out_goes_past_the_option_list_of_the_backtest() {
        let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert!(takes_report_out(&a("backtest --strategy dcf-sleeve --report-out f.json")));
        for no in ["backtest --strategy dcf-sleeve", "backtest --strategy value-rank --report-out f.json", "panel --strategy dcf-sleeve --report-out f.json", "backtest --strategy dcf-sleeve --report-out f.json --help", ""] {
            assert!(!takes_report_out(&a(no)), "{no}");
        }
        // The checks of the option list run here too, before any file is read.
        let repo = Path::new("no-such-repository");
        for (args, word) in [
            ("--strategy dcf-sleeve --report-out", "needs a value"),
            ("--strategy dcf-sleeve --report-out f.json --bogus 1", "unknown option"),
            ("--strategy dcf-sleeve --report-out f.json --shuffle 1", "placebo is not a result"),
            ("--strategy dcf-sleeve --report-out f.json --page Cargo.toml", "the file exists"),
            ("--strategy dcf-sleeve --report-out Cargo.toml", "the file exists"),
        ] {
            let e = run(repo, &a(args)).unwrap_err();
            assert!(e.contains(word), "{args}: {e}");
        }
    }

    #[test]
    fn the_monthly_excess_series_has_the_months_of_the_summary() {
        let days = [d("2020-01-15"), d("2020-01-31"), d("2020-02-28")];
        let s = monthly_excess_series(&days, &[1.1, 1.2, 1.5], &days, &[1.0, 1.1, 1.1]);
        assert_eq!(s.iter().map(|x| x.0).collect::<Vec<_>>(), [202001, 202002]);
        assert!((s[0].1 - 0.1).abs() < 1e-12);
        assert_eq!(monthly_excess(&days, &[1.1, 1.2, 1.5], &days, &[1.0, 1.1, 1.1]).months, 2);
    }

    #[test]
    fn each_eligibility_rule_a_to_e_removes_a_name_from_the_rank_and_from_the_benchmark() {
        let cut = d("2020-03-19");
        let good = row("GOOD", "2020-03-19", 20.0, Some(1e9), Some(20e6));
        // (a) a name with no model value has no row, so it is not a candidate at all
        // (b) the revenue: 30e9 is not below the limit; 29.99e9 is; an empty revenue is not
        let rev30 = row("REV30", "2020-03-19", 20.0, Some(30e9), Some(20e6));
        let rev29 = row("REV29", "2020-03-19", 20.0, Some(29.99e9), Some(20e6));
        let norev = row("NOREV", "2020-03-19", 20.0, None, Some(20e6));
        // (c) a close on the day before: a row whose close day is earlier has no close
        let stale = row("STALE", "2020-03-18", 20.0, Some(1e9), Some(20e6));
        // (d) P50 above 0
        let zero = row("ZERO", "2020-03-19", 0.0, Some(1e9), Some(20e6));
        // (e) the close at 5 US$ or more, the dollar volume at 10 million or more
        let mut cheap = row("CHEAP", "2020-03-19", 20.0, Some(1e9), Some(20e6));
        cheap.close = 4.99;
        let mut five = row("FIVE", "2020-03-19", 20.0, Some(1e9), Some(20e6));
        five.close = 5.0;
        let thin = row("THIN", "2020-03-19", 20.0, Some(1e9), Some(9.99e6));
        let edge = row("EDGE", "2020-03-19", 20.0, Some(1e9), Some(10e6));
        let novol = row("NOVOL", "2020-03-19", 20.0, Some(1e9), None);
        let rows = [good, rev30, rev29, norev, stale, zero, cheap, five, thin, edge, novol];
        let refs: Vec<&PanelRow> = rows.iter().collect();
        let plan = plan_date(d("2020-03-20"), "2020-03-19", &candidates(&refs, cut), &no_flags);
        assert_eq!(plan.eligible, ["EDGE", "FIVE", "GOOD", "REV29"]);
        // a name with no model value is not in the list at all
        assert!(!plan.eligible.contains(&"NOMODEL".to_string()));
        // the same set is the sleeve's field (fewer than 20 here: the date refuses, the picks are still ranked)
        let mut p = names(&plan);
        p.sort();
        assert_eq!(p, plan.eligible.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(sleeve::MAX_REVENUE, 30e9);
    }

    #[test]
    fn the_rank_is_p50_over_close_and_a_tie_goes_to_the_first_ticker_in_alphabetical_order() {
        let mut c = field();
        c.push(cand("B", 100.0));
        c.push(cand("A", 100.0));
        c.push(cand("T99", 25.0)); // ties with T00: T00 first
        let plan = plan_date(d("2020-03-20"), "2020-03-19", &c, &no_flags);
        let n = names(&plan);
        assert_eq!(n.len(), 20);
        assert_eq!(&n[..4], ["A", "B", "T00", "T99"]);
        assert_eq!(plan.selection.picks[0].rank, 1);
        assert_eq!(plan.selection.picks[19].rank, 20);
        assert!(plan.selection.refuse.is_none());
    }

    #[test]
    fn a_flagged_name_is_skipped_and_the_next_takes_its_place() {
        let check = |t: &str| if t == "T03" { (vec!["price basis: public float / (close x shares) = 2.00".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
        let plan = plan_date(d("2020-03-20"), "2020-03-19", &field(), &check);
        let n = names(&plan);
        assert!(!n.contains(&"T03"));
        assert_eq!(n[2], "T02");
        assert_eq!(n[3], "T04");
        assert_eq!(n[19], "T20", "the 21st name of the rank takes the 20th place");
        assert_eq!(plan.selection.skipped.len(), 1);
        assert_eq!(plan.selection.skipped[0].0, "T03");
        assert_eq!(plan.selection.skipped[0].1, 4, "its rank in the eligible list");
        assert!(plan.selection.refuse.is_none());
        assert_eq!(reason_kind(&plan.selection.skipped[0].2[0]), "price basis (float against close x shares)");
    }

    #[test]
    fn more_than_three_skips_is_a_refuse_and_three_skips_are_not() {
        let flag = |bad: &'static [&'static str]| move |t: &str| if bad.contains(&t) { (vec!["share count since the last 10-K: 2.00 times".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
        let three = plan_date(d("2020-03-20"), "c", &field(), &flag(&["T00", "T05", "T09"]));
        assert!(three.selection.refuse.is_none());
        assert_eq!(three.selection.picks.len(), 20);
        let four = plan_date(d("2020-03-20"), "c", &field(), &flag(&["T00", "T05", "T09", "T10"]));
        assert!(four.selection.refuse.as_deref().unwrap().contains("4 names flagged"));
        assert_eq!(refuse_conditions(&four.selection), ["more than 3 of the 20 places need a skip"]);
    }

    #[test]
    fn more_than_ten_picks_with_the_price_basis_not_checked_is_a_refuse_and_ten_are_not() {
        let unchecked = |n: usize| move |t: &str| (Vec::new(), if t[1..].parse::<usize>().unwrap() < n { vec!["price basis not checked: no public float on or before the cut".to_string()] } else { Vec::new() });
        let ten = plan_date(d("2020-03-20"), "c", &field(), &unchecked(10));
        assert_eq!(ten.selection.unchecked, 10);
        assert!(ten.selection.refuse.is_none());
        let eleven = plan_date(d("2020-03-20"), "c", &field(), &unchecked(11));
        assert!(eleven.selection.refuse.as_deref().unwrap().contains("11 of the picks"));
        assert_eq!(refuse_conditions(&eleven.selection), ["more than 10 of the 20 picks with the price basis not checked"]);
    }

    #[test]
    fn fewer_than_twenty_names_is_a_refuse() {
        let c: Vec<Candidate> = field().into_iter().take(19).collect();
        let plan = plan_date(d("2020-03-20"), "c", &c, &no_flags);
        assert_eq!(plan.selection.picks.len(), 19);
        assert!(plan.selection.refuse.as_deref().unwrap().contains("19 names after the data check"));
        assert_eq!(refuse_conditions(&plan.selection), ["fewer than 20 names stay"]);
        // 20 eligible names, one flagged: 19 stay: also a refuse
        let c20: Vec<Candidate> = field().into_iter().take(20).collect();
        let check = |t: &str| if t == "T00" { (vec!["x".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
        assert!(plan_date(d("2020-03-20"), "c", &c20, &check).selection.refuse.is_some());
    }

    #[test]
    fn the_data_check_is_the_code_of_the_live_command() {
        // a float of 2.0 times the market value (close 10 x 1000 shares = 10,000; float 20,000... scaled to the 1 million floor)
        let facts = serde_json::json!({"facts": {"dei": {
            "EntityPublicFloat": {"units": {"USD": [{"end": "2019-06-28", "val": 2.0e7, "filed": "2019-08-01", "form": "10-K"}]}},
            "EntityCommonStockSharesOutstanding": {"units": {"shares": [{"end": "2019-07-31", "val": 1.0e6, "filed": "2019-08-01", "form": "10-K"}]}}
        }}});
        let pts = vec![PricePoint { date: "2019-06-28".into(), open: 10.0, high: 10.0, low: 10.0, close: 10.0, volume: 1 }];
        let (flags, notes) = sleeve::check_ticker(Some(&facts), &pts, "2020-03-19");
        assert_eq!(flags.len(), 1, "{flags:?}");
        assert!(flags[0].starts_with("price basis"));
        assert!(notes.is_empty());
        // a filing after the cut is not read: no float, so the price basis is not checked and nothing is flagged
        let (flags, notes) = sleeve::check_ticker(Some(&facts), &pts, "2019-07-01");
        assert!(flags.is_empty());
        assert!(notes.iter().any(|n| n.starts_with("price basis not checked")));
        // no facts file: a flag, not a pass
        assert_eq!(sleeve::check_ticker(None, &pts, "2020-03-19").0, [sleeve::NO_FACTS]);
    }

    #[test]
    fn the_close_of_a_price_file_is_taken_back_to_the_basis_of_the_filed_shares() {
        let sp = Split { ticker: "X".into(), ex_date: "2020-06-01".into(), old_rate: 1.0, new_rate: 4.0, factor: 4.0, kind: "forward".into(), sec_check: String::new() };
        let pt = |date: &str, close: f64| PricePoint { date: date.into(), open: close, high: close, low: close, close, volume: 1 };
        let out = as_traded(vec![pt("2020-05-29", 25.0), pt("2020-06-02", 25.0)], std::slice::from_ref(&sp), "X", "2020-12-31");
        assert_eq!((out[0].close, out[1].close), (100.0, 25.0));
        // the split of another ticker does not change a close
        assert_eq!(as_traded(vec![pt("2020-05-29", 25.0)], &[sp], "Y", "2020-12-31")[0].close, 25.0);
    }

    // ---- the engine on a small calendar ----

    /// SPY and 22 tickers on the weekdays of 2020-03-02 to 2020-06-30; T00 to T21. T(i) closes at 100 + i until the
    /// day `jump`, then 2x for the even tickers (the weights drift).
    fn world(jump: &str) -> (Prices, Vec<String>) {
        let cal: Vec<i64> = (d("2020-03-02")..=d("2020-06-30")).filter(|x| (x + 3).rem_euclid(7) < 5).collect();
        let jump = d(jump);
        let mut m = BTreeMap::new();
        m.insert("SPY".to_string(), cal.iter().map(|x| (*x, 300.0)).collect());
        let tickers: Vec<String> = (0..22).map(|i| format!("T{i:02}")).collect();
        for (i, t) in tickers.iter().enumerate() {
            m.insert(t.clone(), cal.iter().map(|x| (*x, (100.0 + i as f64) * if *x >= jump && i % 2 == 0 { 2.0 } else { 1.0 })).collect());
        }
        (Prices(m), tickers)
    }

    fn plan_with(date: &str, c: &[Candidate], bad: &'static [&'static str]) -> DatePlan {
        let check = move |t: &str| if bad.contains(&t) { (vec!["x".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
        plan_date(d(date), "cut", c, &check)
    }

    fn cfg(cost_bp: f64) -> Config {
        Config { start: d("2020-03-02"), end: d("2020-06-30"), rebalance: Rebalance::Sleeve, cost_bp }
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn the_sleeve_holds_twenty_names_at_one_twentieth_and_trades_only_the_names_that_change() {
        let (prices, tickers) = world("2030-01-01"); // no drift: flat prices
        // 2020-03-20: T00..T19 (T20, T21 lower); 2020-05-20: T20 and T21 now above T18 and T19
        let mut c1: Vec<Candidate> = Vec::new();
        for i in 0..22 {
            c1.push(cand(&format!("T{i:02}"), 100.0 - i as f64));
        }
        let mut c2 = c1.clone();
        c2[20] = cand("T20", 200.0);
        c2[21] = cand("T21", 190.0);
        let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c1, &[]), plan_with("2020-05-20", &c2, &[])].into_iter().map(|p| (p.date, p)).collect();
        let r = super::super::run_mode(&prices, &tickers, &SleeveStrategy(&plans), &cfg(10.0), false).unwrap();
        assert_eq!(r.holdings.len(), 2);
        for (_, w) in &r.holdings {
            assert_eq!(w.len(), 20);
        }
        // after the first date each name has the weight 1/20 of the value after the cost
        assert!(r.holdings[0].1.iter().all(|(_, x)| (x - 0.05).abs() < 1e-6));
        // the second date: T18 and T19 are sold, T20 and T21 are bought; the 18 others return to 1/20 (a change of 1e-5 or less:
        // the cost of the trade takes a little of each)
        let second: Vec<&super::super::Trade> = r.trades.iter().filter(|t| t.date == d("2020-05-20")).collect();
        let mut sold: Vec<&str> = second.iter().filter(|t| !t.buy && t.after == 0.0).map(|t| t.ticker.as_str()).collect();
        let mut bought: Vec<&str> = second.iter().filter(|t| t.buy && t.before == 0.0).map(|t| t.ticker.as_str()).collect();
        sold.sort();
        bought.sort();
        assert_eq!(sold, ["T18", "T19"]);
        assert_eq!(bought, ["T20", "T21"]);
        assert!(second.iter().filter(|t| t.before > 0.0 && t.after > 0.0).all(|t| (t.after - t.before).abs() < 1e-5));
        assert!(bought.iter().all(|b| second.iter().any(|t| t.ticker == *b && (t.after - 0.05).abs() < 1e-5)));
        assert_eq!(r.trades.iter().filter(|t| t.date == d("2020-03-20")).count(), 20);
        // the cost of 10 bp on each traded value: the first date buys 0.999 of the value (the cost comes out of it, 0.000999);
        // the second date trades about 0.2 of the value 0.999001 (0.0002)
        assert!((r.cost_total - 0.001199).abs() < 5e-7, "{}", r.cost_total);
    }

    #[test]
    fn a_refused_date_keeps_the_positions_with_no_trade_and_no_cost() {
        let (prices, tickers) = world("2020-04-15"); // the even tickers double before the second date
        let c1: Vec<Candidate> = (0..22).map(|i| cand(&format!("T{i:02}"), 100.0 - i as f64)).collect();
        let mut c2 = c1.clone();
        c2.truncate(19); // fewer than 20 eligible names: REFUSE
        let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c1, &[]), plan_with("2020-05-20", &c2, &[])].into_iter().map(|p| (p.date, p)).collect();
        assert!(plans[&d("2020-05-20")].selection.refuse.is_some());
        let r = super::super::run_mode(&prices, &tickers, &SleeveStrategy(&plans), &cfg(10.0), false).unwrap();
        assert!(r.trades.iter().all(|t| t.date == d("2020-03-20")), "no trade on the refused date");
        near(r.cost_total, 0.001 * 0.999);
        // the same 20 names, with the drifted weights: the even tickers doubled, so they weigh 2/3 of the value together
        let (_, w) = &r.holdings[1];
        assert_eq!(w.len(), 20);
        let even: f64 = w.iter().filter(|(t, _)| t[1..].parse::<usize>().unwrap() % 2 == 0).map(|x| x.1).sum();
        assert!(even > 0.6 && even < 0.7, "{even}");
        // the strategy asks for no trade on that date and for a trade on the other
        let v = |day: &str| SleeveStrategy(&plans).keep_positions(&View::new(d(day), &prices));
        assert!(v("2020-05-20"));
        assert!(!v("2020-03-20"));
    }

    #[test]
    fn a_refuse_on_the_first_date_holds_cash_and_the_series_starts_at_the_first_trade() {
        let (prices, tickers) = world("2030-01-01");
        let c1: Vec<Candidate> = (0..22).map(|i| cand(&format!("T{i:02}"), 100.0 - i as f64)).collect();
        let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c1[..10], &[]), plan_with("2020-05-20", &c1, &[])].into_iter().map(|p| (p.date, p)).collect();
        let r = super::super::run_mode(&prices, &tickers, &SleeveStrategy(&plans), &cfg(0.0), false).unwrap();
        assert_eq!(r.dates[0], d("2020-05-20"));
        assert!(r.trades.iter().all(|t| t.date == d("2020-05-20")));
    }

    #[test]
    fn the_benchmark_is_the_equal_weight_of_all_eligible_names_with_no_data_check() {
        let (prices, tickers) = world("2030-01-01");
        let mut c: Vec<Candidate> = (0..22).map(|i| cand(&format!("T{i:02}"), 100.0 - i as f64)).collect();
        c[5].dollar_volume = Some(1e6); // not eligible (e)
        let plans: BTreeMap<i64, DatePlan> = [plan_with("2020-03-20", &c, &["T00", "T01", "T02", "T03", "T04", "T06"]), plan_with("2020-05-20", &c, &[])].into_iter().map(|p| (p.date, p)).collect();
        // six flags: the sleeve refuses this date
        assert!(plans[&d("2020-03-20")].selection.refuse.is_some());
        let w = EligibleEqual(&plans).weights(&View::new(d("2020-03-20"), &prices), &tickers).unwrap();
        assert_eq!(w.len(), 21, "all eligible names (the flagged ones too), not 20");
        assert!(!w.iter().any(|(t, _)| t == "T05"));
        assert!(w.iter().all(|(_, x)| (x - 1.0 / 21.0).abs() < 1e-12));
        let r = super::super::run_mode(&prices, &tickers, &EligibleEqual(&plans), &cfg(10.0), false).unwrap();
        assert_eq!(r.holdings[0].1.len(), 21);
    }

    #[test]
    fn a_panel_built_with_other_inputs_is_refused_with_the_name_of_the_field() {
        let rule = parse_rule("id = \"dcf-sleeve-paper-v1\"\nuniverse = \"u.txt\"\nprior_variants = 22\n[params]\npaths = 1000\nseed = 7\ntable = \"t.toml\"\ncost_bp = 10\n").unwrap();
        assert_eq!((rule.paths, rule.seed, rule.cost_bp), (1000, 7, 10.0));
        let now = Provenance { code_key: "k1".into(), store: "s1".into(), store_dirty: "false".into(), splits_sha256: "h1".into(), splits_commit: "c1".into(), live_closes: String::new() };
        let want = rule_want(&rule, "tick".into(), "tab".into(), d("2019-01-02"), d("2020-12-31"));
        let mut h = Header::default();
        for (k, v) in [("code_key", "k1"), ("store", "s1"), ("store_dirty", "false"), ("splits_sha256", "h1"), ("splits_commit", "c1"), ("tickers_sha256", "tick"), ("table_sha256", "tab"), ("paths", "1000"), ("seed", "7"), ("start", "2018-01-01"), ("end", "2021-06-30")] {
            h.0.insert(k.into(), v.into());
        }
        assert!(check_use(&h, &now, &want).is_ok());
        for (k, v) in [("paths", "300"), ("seed", "8"), ("tickers_sha256", "other"), ("table_sha256", "other")] {
            let mut bad = h.clone();
            bad.0.insert(k.into(), v.into());
            let e = check_use(&bad, &now, &want).unwrap_err();
            assert!(e.contains(&format!("{k}: panel {v}")), "{e}");
        }
        // another rule id is refused
        assert!(parse_rule("id = \"other\"\nuniverse = \"u\"\n[params]\npaths = 1000\nseed = 7\ntable = \"t\"\ncost_bp = 10\n").is_err());
    }

    #[test]
    fn the_rule_file_of_the_repository_gives_the_inputs_of_the_rule() {
        let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(RULE_FILE)).unwrap();
        let rule = parse_rule(&text).unwrap();
        assert_eq!((rule.paths, rule.seed, rule.cost_bp), (1000, 7, 10.0));
        assert_eq!(rule.table, "analysis/priors/process_priors_2026-11-19.toml");
        assert_eq!(rule.universe, "trading/hypotheses/data/dcf_sleeve_universe.txt");
        assert_eq!((rule.prior_variants, trials(&rule)), (22, 23));
    }

    #[test]
    fn the_monthly_excess_and_the_drawdown_line_have_fixed_answers() {
        // two months: January sleeve +10% and benchmark +5%, February sleeve -2% and benchmark +0%
        let days = [d("2020-01-02"), d("2020-01-31"), d("2020-02-03"), d("2020-02-28")];
        let m = monthly_excess(&days, &[1.0, 1.1, 1.1, 1.078], &days, &[1.0, 1.05, 1.05, 1.05]);
        assert_eq!((m.months, m.above), (2, 1));
        assert!((m.mean - ((0.10 - 0.05) + (-0.02 - 0.0)) / 2.0).abs() < 1e-12, "{}", m.mean);
        assert!(drawdown_line(-0.52, -0.394).ends_with("the sleeve is within"));
        assert!(drawdown_line(-0.62, -0.394).ends_with("the sleeve is BEYOND it"));
        assert!(drawdown_line(-0.52, -0.394).contains("-59.10%"), "{}", drawdown_line(-0.52, -0.394));
    }

    #[test]
    fn the_table_by_year_has_fixed_figures() {
        // two years: the last value of 2019 is 1.10, of 2020 1.21; the second series starts in 2020
        let (da, va) = ([d("2019-06-03"), d("2019-12-31"), d("2020-06-01"), d("2020-12-31")], [1.0, 1.10, 1.0, 1.21]);
        let (db, vb) = ([d("2020-02-03"), d("2020-12-31")], [0.9, 0.99]);
        let t = year_table(&[(&da[..], &va[..]), (&db[..], &vb[..])]);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].0, "2019");
        near(t[0].1[0].unwrap(), 0.10);
        assert_eq!(t[0].1[1], None);
        near(t[1].1[0].unwrap(), 1.21 / 1.10 - 1.0);
        near(t[1].1[1].unwrap(), 0.99 - 1.0); // no year before: from the start value 1
    }

    #[test]
    fn the_page_starts_with_the_four_lines_and_the_log_has_the_columns_of_the_paper_sleeve() {
        let t = first_lines("price returns (no dividends)");
        let l: Vec<&str> = t.lines().collect();
        assert_eq!(l[0], "NOT BLIND: the rule and its 30 billion cut were chosen on 2017-2026 runs; the table of the rule is fitted on all years; a description, not a test");
        assert_eq!(l[1], "universe: names of today (survivor bias)");
        assert_eq!(l[2], SURVIVOR_FOR_SLEEVE);
        assert_eq!(l[3], "price returns (no dividends)");
        assert_eq!(l[4], "dollar_volume_med20 is the close x the volume of the price file (adjusted for splits only, prices.meta.json): the 10 million US$ floor is in the dollars of each date");
        // the log: a skip and a refuse row
        let check = |t: &str| if t == "T01" { (vec!["a, b".to_string()], Vec::new()) } else { (Vec::new(), Vec::new()) };
        let plan = plan_date(d("2020-03-20"), "2020-03-19", &field().into_iter().take(19).collect::<Vec<_>>(), &check);
        let plans: BTreeMap<i64, DatePlan> = [(plan.date, plan)].into_iter().collect();
        let csv = checks_csv(&plans);
        let rows: Vec<&str> = csv.lines().collect();
        assert_eq!(rows[0], "rebalance_date,data_cut,ticker,rank,check,detail,action");
        assert_eq!(rows[1], "2020-03-20,2020-03-19,T01,2,data check,\"a, b\",skipped");
        assert!(rows[2].starts_with("2020-03-20,2020-03-19,,,refuse,"));
        assert!(rows[2].ends_with(",no trade"));
    }

    #[test]
    fn the_option_hypothesis_is_refused_with_the_reason() {
        let args: Vec<String> = ["--hypothesis", "trading/hypotheses/dcf-sleeve-paper-v1.toml"].iter().map(|s| s.to_string()).collect();
        let e = run(Path::new("."), &args).unwrap_err();
        assert!(e.contains("not a run of the hypothesis"), "{e}");
        let e = run(Path::new("."), &["--paths".to_string(), "300".to_string()]).unwrap_err();
        assert!(e.contains("--paths is not an option"), "{e}");
    }
}

#[cfg(test)]
mod placebo_tests {
    use super::*;

    #[test]
    fn the_placebo_text_says_centred_or_names_the_drag() {
        let t = placebo_text(&[0.01, -0.01, 0.02, -0.02], 0.08);
        assert!(t.contains("the placebo is centred"), "{t}");
        assert!(t.contains("is above 4 of 4 seeds"), "{t}");
        let d = placebo_text(&[-0.03, -0.031, -0.029, -0.030], 0.08);
        assert!(d.contains("NOT centred: a drag of -3.00%"), "{d}");
        assert_eq!(placebo_text(&[], 0.08), "");
    }

    fn cand(t: &str, p50: f64, close: f64) -> Candidate {
        Candidate { ticker: t.into(), p50: Some(p50), base_revenue: 1e9, close: Some(close), dollar_volume: Some(20e6) }
    }

    #[test]
    fn the_placebo_permutes_the_ratios_of_the_eligible_names_only_and_keeps_the_eligible_set() {
        let mut c: Vec<Candidate> = (0..30).map(|i| cand(&format!("T{i:02}"), 10.0 + i as f64, 10.0)).collect();
        // two names that are not eligible: a close below 5, and no dollar volume
        c.push(cand("LOW", 50.0, 4.0));
        c.push(Candidate { dollar_volume: None, ..cand("NOVOL", 60.0, 10.0) });
        let before: Vec<String> = c.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.ticker.clone()).collect();
        let mut ratios_before: Vec<f64> = c.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.p50.unwrap() / x.close.unwrap()).collect();
        let mut s = c.clone();
        shuffle_candidates(&mut s, 7, 20000);
        let after: Vec<String> = s.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.ticker.clone()).collect();
        assert_eq!(before, after, "the eligible set does not change");
        let mut ratios_after: Vec<f64> = s.iter().filter(|x| sleeve::eligible_values(x).is_some()).map(|x| x.p50.unwrap() / x.close.unwrap()).collect();
        assert_ne!(ratios_before, ratios_after, "the order changes");
        ratios_before.sort_by(f64::total_cmp);
        ratios_after.sort_by(f64::total_cmp);
        for (a, b) in ratios_before.iter().zip(&ratios_after) {
            assert!((a - b).abs() < 1e-12, "the same ratios, permuted");
        }
        // the names that are not eligible keep their values; the same seed and day give the same permutation
        assert_eq!(s.iter().find(|x| x.ticker == "LOW").unwrap().p50, Some(50.0));
        let mut s2 = c.clone();
        shuffle_candidates(&mut s2, 7, 20000);
        assert_eq!(s, s2);
        // another seed gives another permutation (the seed is used)
        let mut s8 = c.clone();
        shuffle_candidates(&mut s8, 8, 20000);
        assert_ne!(s.iter().map(|x| x.p50).collect::<Vec<_>>(), s8.iter().map(|x| x.p50).collect::<Vec<_>>(), "seeds 7 and 8 give different permutations");
    }
}
