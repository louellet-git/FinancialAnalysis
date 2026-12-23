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
use super::harness::{self, sha256_hex, LastDay, UNIVERSE_LABEL};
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


/// The default rule file, from the repository root.
pub const RULE_FILE: &str = "trading/hypotheses/dcf-sleeve-paper-v1.toml";

pub const USAGE: &str = "\
fa portfolio backtest --strategy dcf-sleeve --panel FILE --start D [--end D] [OPTIONS]
  The report of the rule dcf-sleeve-paper-v1 (rules 1 to 4, 6 and 7) on a signal panel with the sleeve calendar. It is a
  description of the rule on 2017-2026, not a test and not a run of the hypothesis. No network, no order.
  --panel FILE       the panel (fa portfolio panel --rebalance days of the sleeve): built with the inputs of the rule file (paths, seed,
                     table, tickers file). A panel with other inputs, or of another store or code, is refused with the name of the field.
  --start D          first day, YYYY-MM-DD (use the start of the panel)         --end D  last day (default: the last SPY day)
  --read-window ID --read-reason TEXT   as for backtest: the windows of value-rank and value-rank-weekly apply (the same signal). The report refuses a run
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
    let permit = harness::guard_windows(repo, &harness::P50_SIGNAL, start, asked_end.map_or(LastDay::Open, LastDay::Asked), args)?;
    // the record of each window that the run reads is written BEFORE any data is read (also a run that fails leaves it)
    let read_files = harness::record_reads_of(repo, &permit, start, asked_end, "dcf-sleeve", args)?;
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
#[path = "sleeve_report_tests.rs"]
mod tests;


#[cfg(test)]
#[path = "sleeve_report_placebo_tests.rs"]
mod placebo_tests;
