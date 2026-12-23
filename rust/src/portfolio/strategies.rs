//! The two reference strategies. Copy one as the start of a new strategy: implement `Strategy`, read prices through the
//! `View` only, and read other data (SEC facts) as a vintage: the facts filed before the rebalance date.

use super::{Strategy, View};
use crate::dcf::auto::YearData;
use crate::dcf::share_basis::Basis;
use crate::market::splits::Split;
use mapcheck::checks::filer_template;
use mapcheck::facts::{period_ends, CompanyFacts, Forms};
use mapcheck::mapper::resolve_period_with;
use mapcheck::registry::Registry;
use std::path::Path;
use crate::dcf::auto_returns::{model_dist, RetParams};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// A strategy with fewer scored tickers than this holds cash.
pub const MIN_SCORED: usize = 10;
/// The close used for a price must be at most this many days old.
const FRESH: i64 = 7;

/// Equal weight in the top quintile (the highest scores). The result is in ticker order.
pub fn top_quintile(mut scored: Vec<(String, f64)>) -> Vec<(String, f64)> {
    if scored.len() < MIN_SCORED {
        return Vec::new();
    }
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let k = (scored.len() / 5).max(1);
    let mut top: Vec<(String, f64)> = scored.into_iter().take(k).map(|(t, _)| (t, 1.0 / k as f64)).collect();
    top.sort_by(|a, b| a.0.cmp(&b.0));
    top
}

/// Equal weight over all scored names (the matched benchmark: the same list that the strategy chooses from). Fewer than
/// `MIN_SCORED` scored tickers: cash, as for the top quintile. The result is in ticker order.
pub fn all_equal(mut scored: Vec<(String, f64)>) -> Vec<(String, f64)> {
    if scored.len() < MIN_SCORED {
        return Vec::new();
    }
    scored.sort_by(|a, b| a.0.cmp(&b.0));
    let w = 1.0 / scored.len() as f64;
    scored.into_iter().map(|(t, _)| (t, w)).collect()
}

/// The top quintile inside each sector, with the sector weight of the scored list: a sector with `n` of the `N` scored
/// tickers gets the weight `n / N`, split equally over its top `max(1, n / 5)` tickers. So the sector weights are those
/// of the list, and only the choice inside a sector differs from the equal weight. `sector_of` gives the sector of a
/// ticker (a ticker with no sector is in "Other"). Fewer than `MIN_SCORED` scored tickers: cash. The result is in ticker order.
pub fn top_quintile_by_sector(scored: Vec<(String, f64)>, sector_of: &BTreeMap<String, String>) -> Vec<(String, f64)> {
    let n_all = scored.len();
    if n_all < MIN_SCORED {
        return Vec::new();
    }
    let mut groups: BTreeMap<&str, Vec<(String, f64)>> = BTreeMap::new();
    for (t, x) in scored {
        let s = sector_of.get(&t).map_or("Other", String::as_str);
        groups.entry(s).or_default().push((t, x));
    }
    let mut out: Vec<(String, f64)> = Vec::new();
    for (_, mut g) in groups {
        g.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let k = (g.len() / 5).max(1);
        let w = g.len() as f64 / n_all as f64 / k as f64;
        out.extend(g.into_iter().take(k).map(|(t, _)| (t, w)));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Which fifth of each sector a sector-neutral strategy holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pick {
    /// The highest scores.
    #[default]
    Top,
    /// The lowest scores (the short side test of A-009; held long here, to compare it with the equal weight).
    Bottom,
    /// All scored names with equal weight (the date-matched benchmark; `sectors` is not read).
    All,
}

/// The bottom quintile inside each sector, with the same sector weights as [`top_quintile_by_sector`]: the lowest scores
/// of each sector. Ties go to the first ticker name, as for the top.
pub fn bottom_quintile_by_sector(scored: Vec<(String, f64)>, sector_of: &BTreeMap<String, String>) -> Vec<(String, f64)> {
    top_quintile_by_sector(scored.into_iter().map(|(t, x)| (t, -x)).collect(), sector_of)
}

/// A sector with fewer scored tickers than this in one week is ranked with "Other" (A-009 item 3).
pub const MIN_SECTOR: usize = 5;

/// One candidate of the weekly rule: the ticker, its sector, its rank (the mid-rank percentile inside the sector, 1 is
/// the best) and its score.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub ticker: String,
    pub sector: String,
    pub rank: f64,
    pub score: f64,
    /// The ticker is in the top fifth of its sector (the first `max(1, n / 5)` places).
    pub top_fifth: bool,
}

/// The rank of each scored ticker inside its sector (A-009 item 3). A sector with fewer than `MIN_SECTOR` scored tickers
/// is ranked with "Other". With `n` tickers in the sector and the place `p` (0 for the highest score; ties go to the first
/// ticker name), rank = `(n - p - 0.5) / n`.
pub fn rank_in_sector(scored: &[(String, f64)], sector_of: &BTreeMap<String, String>) -> Vec<Ranked> {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for (t, _) in scored {
        *count.entry(sector_of.get(t).map_or("Other", String::as_str)).or_default() += 1;
    }
    let mut groups: BTreeMap<&str, Vec<&(String, f64)>> = BTreeMap::new();
    for item in scored {
        let s = sector_of.get(&item.0).map_or("Other", String::as_str);
        let s = if count[s] < MIN_SECTOR { "Other" } else { s };
        groups.entry(s).or_default().push(item);
    }
    let mut out = Vec::new();
    for (s, mut g) in groups {
        g.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        let n = g.len();
        let k = (n / 5).max(1);
        for (p, (t, x)) in g.into_iter().enumerate() {
            out.push(Ranked { ticker: t.clone(), sector: s.to_string(), rank: (n as f64 - p as f64 - 0.5) / n as f64, score: *x, top_fifth: p < k });
        }
    }
    out
}

/// The new tickers of one week (A-009 item 4): up to `max_new`, the highest rank, not held, at most one for each sector,
/// each in the top fifth of its sector. Within a sector the first candidate is the highest not held in the top fifth.
/// Order of the result: the highest rank first; equal ranks go to the higher score, then the first ticker name.
pub fn choose_new(ranked: &[Ranked], held: &dyn Fn(&str) -> bool, max_new: usize) -> Vec<String> {
    let mut best: BTreeMap<&str, &Ranked> = BTreeMap::new();
    for r in ranked.iter().filter(|r| r.top_fifth && !held(&r.ticker)) {
        let better = |a: &Ranked, b: &Ranked| a.rank.total_cmp(&b.rank).then_with(|| a.score.total_cmp(&b.score)).then_with(|| b.ticker.cmp(&a.ticker)).is_gt();
        if best.get(r.sector.as_str()).is_none_or(|cur| better(r, cur)) {
            best.insert(r.sector.as_str(), r);
        }
    }
    let mut v: Vec<&Ranked> = best.into_values().collect();
    v.sort_by(|a, b| b.rank.total_cmp(&a.rank).then_with(|| b.score.total_cmp(&a.score)).then_with(|| a.ticker.cmp(&b.ticker)));
    v.into_iter().take(max_new).map(|r| r.ticker.clone()).collect()
}

/// Equal weight in each ticker of the universe with a fresh close: the reference for the survivorship of the list.
pub struct EqualWeight;

impl Strategy for EqualWeight {
    fn name(&self) -> &str {
        "equal-weight"
    }

    fn weights(&self, view: &View, universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        let held: Vec<&String> = universe.iter().filter(|t| view.last_close(t).is_some_and(|(day, _)| view.date() - 1 - day <= FRESH)).collect();
        let w = 1.0 / held.len().max(1) as f64;
        Ok(held.into_iter().map(|t| (t.clone(), w)).collect())
    }
}

/// 12-1 month price momentum: the close one month before the date over the close one year before, less 1.
pub struct Momentum;

impl Momentum {
    /// The 12-1 month momentum of a ticker on the date of the view (None: no fresh close or not enough history).
    fn score(view: &View, t: &str) -> Option<f64> {
        let yesterday = view.date() - 1;
        let (last_day, _) = view.last_close(t)?;
        if yesterday - last_day > FRESH {
            return None;
        }
        let at = |day: i64| view.close_asof(t, day).ok().flatten().filter(|(d, _)| day - d <= FRESH).map(|x| x.1);
        let (recent, old) = (at(yesterday - 30)?, at(yesterday - 365)?);
        Some(recent / old - 1.0)
    }
}

impl Strategy for Momentum {
    fn name(&self) -> &str {
        "momentum"
    }

    fn weights(&self, view: &View, universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        let scored = universe.iter().filter_map(|t| Some((t.clone(), Momentum::score(view, t)?))).collect();
        Ok(top_quintile(scored))
    }

    fn signal(&self, view: &View, ticker: &str) -> Option<(f64, String)> {
        Momentum::score(view, ticker).map(|x| (x, String::new()))
    }
}

/// The automatic model value over the price (`fa dcf returns`): the P50 of the model made from the fiscal years of the
/// vintage known before the date, with the curve, the beta and the price of the day before the date.
pub struct ValueRank<'a> {
    pub years: BTreeMap<String, Vintages>,
    pub series: &'a BTreeMap<String, Vec<(String, f64)>>,
    pub index: Option<&'a [(String, f64)]>,
    pub params: RetParams<'a>,
    /// The number of scored tickers at each rebalance, in the order of the calls.
    pub scored: std::sync::Mutex<Vec<usize>>,
    /// With a sector of each ticker: the top quintile inside each sector, with the sector weights of the scored list
    /// (`top_quintile_by_sector`). `None`: the top quintile of the whole list.
    pub sectors: Option<BTreeMap<String, String>>,
    /// With `sectors`: the top or the bottom quintile of each sector.
    pub pick: Pick,
    /// The signal (model P50 over the price) and the accession number of the filing of the vintage, by rebalance day and ticker.
    pub signals: std::sync::Mutex<BTreeMap<(i64, String), (f64, String)>>,
    /// The scores of a panel file (`fa portfolio panel`): with it, `score` reads them and runs no model. `years` is then not read.
    pub panel: Option<super::panel::Scores>,
    /// The column that the rank uses (`--signal`). A ticker with no value in it is not scored.
    pub signal: Signal,
    /// `--shuffle SEED`: on each date, the score values are permuted across the scored tickers (a placebo).
    pub shuffle: Option<u64>,
}

/// The column of the panel that the value-rank strategy ranks (higher = more attractive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Model P50 over the close (today's score).
    P50Ratio,
    FcfYield,
    EarningsYield,
    BookToPrice,
}

impl Signal {
    pub const NAMES: &'static str = "p50_ratio, fcf_yield, earnings_yield or book_to_price";

    pub fn parse(name: &str) -> Result<Signal, String> {
        match name {
            "p50_ratio" => Ok(Signal::P50Ratio),
            "fcf_yield" => Ok(Signal::FcfYield),
            "earnings_yield" => Ok(Signal::EarningsYield),
            "book_to_price" => Ok(Signal::BookToPrice),
            x => Err(format!("--signal '{x}': {}", Signal::NAMES)),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Signal::P50Ratio => "p50_ratio",
            Signal::FcfYield => "fcf_yield",
            Signal::EarningsYield => "earnings_yield",
            Signal::BookToPrice => "book_to_price",
        }
    }
}

/// The three ratios of one ticker on one date, from the last fiscal year of the vintage and the close. `None`: a value is missing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Ratios {
    /// (operating cash flow - capex) / market cap.
    pub fcf_yield: Option<f64>,
    /// Net income to common / market cap.
    pub earnings_yield: Option<f64>,
    /// Common equity / market cap. It is below 0 when the equity is negative (the value is kept).
    pub book_to_price: Option<f64>,
}

/// The ratios of a fiscal year over the market cap = share count of the model (`share_count` with `rules.shares_latest`, the one
/// call of the model) times the close. No share count (or one that is not above 0): no ratio.
/// A missing input gives `None` for its ratio only; nothing is guessed.
pub fn ratios(last: &YearData, close: f64, shares_latest: bool) -> Ratios {
    let cap = last
        .shares
        .filter(|s| *s > 0.0)
        .map(|_| crate::dcf::auto::share_count(&crate::dcf::auto::BalanceData::from_year(last), shares_latest, &mut Vec::new()) * close)
        .filter(|c| c.is_finite() && *c > 0.0);
    let over = |x: Option<f64>| Some(x? / cap?).filter(|v| v.is_finite());
    Ratios {
        fcf_yield: over(last.operating_cash_flow.zip(last.capex).map(|(o, c)| o - c)),
        earnings_yield: over(last.net_income_common),
        book_to_price: over(last.equity_common),
    }
}

/// A seeded permutation of `0..n` (Fisher-Yates). Position `k` holds the index of the item that goes to place `k`. The stream
/// depends on the seed and the day only. The one source of the shuffle of the score and of the trade placebo.
pub fn shuffle_permutation(n: usize, seed: u64, day: i64) -> Vec<usize> {
    let mut rng = crate::ratemodels::rng::Rng::for_path(seed, day as u64);
    let mut p: Vec<usize> = (0..n).collect();
    for i in (1..n).rev() {
        let j = (rng.next_u64() % (i as u64 + 1)) as usize;
        p.swap(i, j);
    }
    p
}

/// Permute the score values across the tickers with a seeded generator (`shuffle_permutation`). The tickers and their order stay;
/// each gets the value of another (or the same) ticker. The stream depends on the seed and the day only.
pub fn shuffle_scores(scored: &mut [(String, f64, String)], seed: u64, day: i64) {
    let old: Vec<f64> = scored.iter().map(|s| s.1).collect();
    for (k, src) in shuffle_permutation(scored.len(), seed, day).into_iter().enumerate() {
        scored[k].1 = old[src];
    }
}

/// What the model gives for one ticker on one date: the inputs that the score and the panel keep.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelRow {
    pub ratios: Ratios,
    /// The other quantiles (10, 25, 75, 90) and the mean of the per-share value of the same model run (NaN: no finite path).
    pub p10: f64,
    pub p25: f64,
    pub p75: f64,
    pub p90: f64,
    pub mean: f64,
    /// The revenue of the base year of the model (US$).
    pub base_revenue: f64,
    /// The last close before the date, and its day.
    pub close_day: i64,
    pub close: f64,
    /// The P50 of the model, per share.
    pub p50: f64,
    /// `p50 / close`: the score.
    pub ratio: f64,
    /// The accession number of the annual filing of the vintage.
    pub accession: String,
}

/// The fiscal years of one company as the SEC facts showed them after each annual filing: `(filing day, years)` in
/// date order. The years of a vintage come from the facts filed on that day or before, so a later restatement is not in it.
/// The second list has the accession number of the annual filing of each vintage (same order; it can be empty in a test).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Vintages(pub Vec<(i64, Vec<YearData>)>, pub Vec<String>);

impl Vintages {
    /// The years of the latest vintage filed before `day` (empty if there is none).
    pub fn known(&self, day: i64) -> &[YearData] {
        self.index(day).map_or(&[], |k| self.0[k].1.as_slice())
    }

    /// The accession number of the filing of the vintage that `known(day)` gives.
    pub fn known_accession(&self, day: i64) -> Option<&str> {
        self.1.get(self.index(day)?).map(String::as_str)
    }

    fn index(&self, day: i64) -> Option<usize> {
        self.0.partition_point(|(f, _)| *f < day).checked_sub(1)
    }
}

/// The vintages of a company from its facts, and its template. The vintages before the last one filed before `from`
/// are not made: no decision from `from` on uses them.
///
/// The share counts are on the basis of the closes of the store (`splits`, see `market/splits.rs` and `dcf/share_basis.rs`): the splits up to `to`,
/// the last date of the price file of the ticker.
pub fn vintages_of(registry: &Registry, ticker: &str, facts: &CompanyFacts, from: i64, splits: &[Split], to: &str) -> Option<(String, Vintages)> {
    if !facts.has_us_gaap() {
        return None;
    }
    let template = template_of_facts(registry, facts)?;
    let days: Vec<(i64, String)> = facts.annual_filing_dates().into_iter().filter_map(|d| Some((mapcheck::dates::parse(&d)?, d))).collect();
    let first = days.partition_point(|(f, _)| *f < from).saturating_sub(1);
    let list = days[first..].iter().map(|(f, d)| (*f, years_of_facts(registry, ticker, &facts.filed_up_to(d), splits, to))).collect();
    let accns = facts.annual_accessions();
    let accn_list = days[first..].iter().map(|(_, d)| accns.get(d).cloned().unwrap_or_default()).collect();
    Some((template, Vintages(list, accn_list)))
}

/// The fiscal years of a set of facts (all annual periods), on the share basis of the closes of the store. The one function under
/// the vintages (`vintages_of`) and under the walk-forward test (`fa dcf walkforward`).
pub fn years_of_facts(registry: &Registry, ticker: &str, f: &CompanyFacts, splits: &[Split], to: &str) -> Vec<YearData> {
    period_ends(f, &registry.anchors, Forms::Annual, None)
        .iter()
        .map(|e| {
            let p = resolve_period_with(registry, f, e, Forms::Annual, None);
            YearData::from_period(registry, &p, &Basis { splits, ticker, to })
        })
        .collect()
}

/// The template of a set of facts: the one of its latest fiscal year (`None`: no annual period).
pub fn template_of_facts(registry: &Registry, f: &CompanyFacts) -> Option<String> {
    let last = period_ends(f, &registry.anchors, Forms::Annual, None).last().map(|e| resolve_period_with(registry, f, e, Forms::Annual, None))?;
    Some(filer_template(registry, &last).to_string())
}

/// The vintages of a ticker from the cache (see [`vintages_of`]).
pub fn load_vintages(registry: &Registry, cache: &Path, ticker: &str, from: i64, splits: &[Split]) -> Option<(String, Vintages)> {
    load_vintages_with(registry, cache, ticker, from, splits, |_| {})
}

/// As [`load_vintages`], but `change` can edit the facts before the vintages are made (the poison check uses it).
pub fn load_vintages_with(registry: &Registry, cache: &Path, ticker: &str, from: i64, splits: &[Split], change: impl FnOnce(&mut CompanyFacts)) -> Option<(String, Vintages)> {
    let mut facts = mapcheck::run::read_facts(&mapcheck::run::facts_path(cache, ticker)?).ok()?;
    change(&mut facts);
    let to = crate::dcf::share_basis::to_for(cache, ticker, splits);
    vintages_of(registry, ticker, &facts, from, splits, &to)
}

/// The part of an ISO-dated series before `date` (text).
fn before<'s>(series: &'s [(String, f64)], date: &str) -> &'s [(String, f64)] {
    &series[..series.partition_point(|(d, _)| d.get(..10).unwrap_or("") < date)]
}

impl Strategy for ValueRank<'_> {
    fn name(&self) -> &str {
        "value-rank"
    }

    fn scored_counts(&self) -> Vec<usize> {
        self.scored.lock().map(|n| n.clone()).unwrap_or_default()
    }

    fn signal(&self, view: &View, ticker: &str) -> Option<(f64, String)> {
        self.signals.lock().ok()?.get(&(view.date(), ticker.to_string())).cloned()
    }

    fn weights(&self, view: &View, universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        let scored = self.score(view, universe);
        Ok(match (&self.sectors, self.pick) {
            (_, Pick::All) => all_equal(scored),
            (Some(s), Pick::Top) => top_quintile_by_sector(scored, s),
            (Some(s), Pick::Bottom) => bottom_quintile_by_sector(scored, s),
            (None, _) => top_quintile(scored),
        })
    }
}

impl<'a> ValueRank<'a> {
    /// The matched benchmark run: the all-names twin of `strat` through the same `run_mode`, with the same cost and hold mode as the strategy.
    pub fn matched_report(prices: &super::Prices, universe: &[String], strat: &ValueRank, cfg: &super::Config, hold: bool) -> Result<super::Report, String> {
        super::run_mode(prices, universe, &strat.all_names_twin(), cfg, hold)
    }

    /// The strategy run and, if `with_matched`, the matched run. Both use the same `cfg` and `hold` bindings, so one call site gives both.
    /// `weekly`: the strategy is the A-009 rule on this scorer. The matched run comes first (it needs the scorer before the weekly rule takes it).
    pub fn strategy_and_matched(self, weekly: bool, with_matched: bool, prices: &super::Prices, universe: &[String], cfg: &super::Config, hold: bool) -> Result<(super::Report, Option<super::Report>), String> {
        let matched = if with_matched { Some(Self::matched_report(prices, universe, &self, cfg, hold)?) } else { None };
        let report = if weekly { super::run_mode(prices, universe, &WeeklyValueRank { base: self, open: Default::default() }, cfg, hold)? } else { super::run_mode(prices, universe, &self, cfg, hold)? };
        Ok((report, matched))
    }

    /// The matched benchmark of this strategy: the same scores and filters (the same score function), all scored names with equal weight.
    pub fn all_names_twin(&self) -> ValueRank<'a> {
        ValueRank { years: self.years.clone(), series: self.series, index: self.index, params: { let p = &self.params; RetParams { table: p.table, fade: p.fade, rules: p.rules, curves: p.curves, index: p.index, lag: p.lag, paths: p.paths, seed: p.seed } }, scored: Default::default(), signals: Default::default(), sectors: None, pick: Pick::All, panel: self.panel.clone(), signal: self.signal, shuffle: None }
    }

    /// The score (P50 / price) of each ticker with a model value on the date of the view, in the order of the universe. The
    /// count of scored tickers is kept for the report. Both the quarterly and the weekly strategy use this one function.
    pub fn score(&self, view: &View, universe: &[String]) -> Vec<(String, f64)> {
        let pick = |c: &super::panel::Cell| match self.signal {
            Signal::P50Ratio => Some(c.score),
            Signal::FcfYield => c.fcf_yield,
            Signal::EarningsYield => c.earnings_yield,
            Signal::BookToPrice => c.book_to_price,
        };
        let mut scored: Vec<(String, f64, String)> = match &self.panel {
            Some(panel) => {
                let day = panel.get(&view.date());
                universe.iter().filter_map(|t| day?.get(t).and_then(|c| Some((t.clone(), pick(c)?, c.accession.clone())))).collect()
            }
            None => universe
                .par_iter()
                .filter_map(|t| {
                    let r = self.model_row(view, t)?;
                    let c = super::panel::Cell { score: r.ratio, accession: r.accession.clone(), fcf_yield: r.ratios.fcf_yield, earnings_yield: r.ratios.earnings_yield, book_to_price: r.ratios.book_to_price };
                    Some((t.clone(), pick(&c)?, r.accession))
                })
                .collect(),
        };
        if let Some(seed) = self.shuffle {
            shuffle_scores(&mut scored, seed, view.date());
        }
        if let Ok(mut n) = self.scored.lock() {
            n.push(scored.len());
        }
        if let Ok(mut sig) = self.signals.lock() {
            for (t, x, accn) in &scored {
                sig.insert((view.date(), t.clone()), (*x, accn.clone()));
            }
        }
        scored.into_iter().map(|(t, x, _)| (t, x)).collect()
    }

    /// The model of one ticker on the date of the view, with the vintage filed before the date, the curve and the beta of the day
    /// before, and the freshness rules. `None`: no score. The one function under the score of `score` and of the panel.
    pub fn model_row(&self, view: &View, t: &str) -> Option<ModelRow> {
        let date = mapcheck::dates::format(view.date());
        let index = self.index.map(|m| before(m, &date));
        let params = RetParams { index, ..self.params_copy() };
        let vintages = self.years.get(t)?;
        let years = vintages.known(view.date());
        let end = mapcheck::dates::parse(years.last()?.end.get(..10)?)?;
        if view.date() - end > 550 {
            return None; // the last known year is too old
        }
        let (day, p0) = view.last_close(t)?;
        if view.date() - 1 - day > FRESH {
            return None;
        }
        let series = before(self.series.get(t)?, &date);
        let d = model_dist(t, years, &mapcheck::dates::format(day), p0, series, &params)?;
        let p50 = d.p50;
        let ratio = p50 / p0;
        let ratios = ratios(years.last()?, p0, self.params.rules.shares_latest);
        (ratio.is_finite() && p50 > 0.0).then(|| ModelRow { ratios, p10: d.p10, p25: d.p25, p75: d.p75, p90: d.p90, mean: d.mean, base_revenue: d.base_revenue, close_day: day, close: p0, p50, ratio, accession: vintages.known_accession(view.date()).unwrap_or_default().to_string() })
    }

    fn params_copy(&self) -> RetParams<'_> {
        let p = &self.params;
        RetParams { table: p.table, fade: p.fade, rules: p.rules, curves: p.curves, index: p.index, lag: p.lag, paths: p.paths, seed: p.seed }
    }
}

/// A-009 item 8: an open position is dropped on the rebalance this many days (13 weeks) or more after its entry.
pub const WEEKLY_HOLD_DAYS: i64 = 91;
/// A-009 item 4: new tickers each week, at most.
pub const WEEKLY_NEW: usize = 3;
/// A-009 item 7: the number of open positions, at most; each has the weight 1 / this.
pub const WEEKLY_MAX: usize = 39;

/// One week of the A-009 rule on the open positions (ticker -> entry day): drop the old ones, choose the new ones from the
/// scores, enter them on `date`. The cap of `WEEKLY_MAX` positions holds also when a holiday shifts an exit by one week.
/// Returns the tickers entered.
pub fn weekly_step(open: &mut BTreeMap<String, i64>, date: i64, scored: &[(String, f64)], sector_of: &BTreeMap<String, String>) -> Vec<String> {
    open.retain(|_, entry| date - *entry < WEEKLY_HOLD_DAYS);
    let ranked = rank_in_sector(scored, sector_of);
    let room = WEEKLY_MAX.saturating_sub(open.len()).min(WEEKLY_NEW);
    let new = choose_new(&ranked, &|t| open.contains_key(t), room);
    for t in &new {
        open.insert(t.clone(), date);
    }
    new
}

/// The weekly rule of A-009 (`--strategy value-rank-weekly`): the scores of [`ValueRank`] (the same function, the same
/// vintage, curve, beta and freshness rules), the rank inside the sector, up to 3 new tickers each week, a hold of 13
/// weeks. The state is the open positions with their entry day: the engine calls `weights` in date order, once for each
/// rebalance date, and the strategy must be used for one run only.
///
/// Difference from A-009: the engine trades each open position back to 1/39 at each rebalance, so a position that rose
/// is cut and a position that fell is added. A-009 holds without a rebalance. The data checks of A-009 item 5 that the
/// backtest has are in the score (last fiscal year at most 550 days old, P50 above 0). The mapping status and the
/// share-count guard are not in the backtest.
pub struct WeeklyValueRank<'a> {
    /// The scorer. Its `sectors` must be set.
    pub base: ValueRank<'a>,
    pub open: std::sync::Mutex<BTreeMap<String, i64>>,
}

impl Strategy for WeeklyValueRank<'_> {
    fn name(&self) -> &str {
        "value-rank-weekly"
    }

    fn scored_counts(&self) -> Vec<usize> {
        self.base.scored_counts()
    }

    fn signal(&self, view: &View, ticker: &str) -> Option<(f64, String)> {
        self.base.signal(view, ticker)
    }

    fn weights(&self, view: &View, universe: &[String]) -> Result<Vec<(String, f64)>, String> {
        let sectors = self.base.sectors.as_ref().ok_or("value-rank-weekly needs the sector of each ticker")?;
        let scored = self.base.score(view, universe);
        let mut open = self.open.lock().map_err(|_| "the open positions are locked".to_string())?;
        weekly_step(&mut open, view.date(), &scored, sectors);
        let w = 1.0 / WEEKLY_MAX as f64;
        Ok(open.keys().map(|t| (t.clone(), w)).collect())
    }
}

#[cfg(test)]
#[path = "strategies_tests.rs"]
mod tests;
