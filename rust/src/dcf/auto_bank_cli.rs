//! The point-in-time test of the bank model, `fa dcf pit --template bank` (design
//! `analysis/priors/bank_value_model_design_2026-12-22.md`, tests B3 and B4). The class numbers of a cut come from the
//! fiscal years up to the cut (the label year, as `fa dcf pit --cut`); the base years are the cut and later; each base year
//! reads the history up to it only. `--counts-only` prints the set and the number of observations and computes no score.

use super::auto::*;
use super::auto_bank::*;
use super::auto_cli::MAP_PERIODS;
use super::auto_utility::*;
use super::auto_utility_cli::{Cell, PIT_H};
use super::excess_return::{Excess, RoeEquity};
use super::stats::{percentile, sorted_copy};
use super::DcfError;
use mapcheck::checks::filer_template;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

/// The cuts of the design (B3 and B4).
pub const CUTS: [i32; 2] = [2017, 2020];

/// Is the label year of a fiscal year end (the calendar year of the middle of the year) up to `cut`? An end that is not a
/// date: no.
fn up_to(end: &str, cut: i32) -> bool {
    super::panel::label_year(end).is_some_and(|l| l <= cut)
}

/// One base year of one company with the real values of the next years.
#[derive(Debug, Clone, PartialEq)]
pub struct Origin {
    /// Index of the base year in the fiscal years.
    pub b: usize,
    pub year: i32,
    /// ROE and common equity of the base year.
    pub r0: f64,
    pub b0: f64,
    pub roe: [Option<f64>; PIT_H],
    /// `B*(T+h) / B(T) - 1` (the quantity of the model); `None`: a term of a year up to T+h is missing.
    pub star: [Option<f64>; PIT_H],
    /// The common equity as filed, `B(T+h) / B(T) - 1`.
    pub equity: [Option<f64>; PIT_H],
}

/// The history that a base year knows: the last `MAP_PERIODS` fiscal years up to it (the window of the model).
fn window(years: &[BankYear], b: usize) -> Vec<RoeYear> {
    let plain: Vec<YearData> = years[(b + 1).saturating_sub(MAP_PERIODS)..=b].iter().map(|y| y.y.clone()).collect();
    roe_years_in(&plain, BANK_ROE_LIMITS)
}

/// The base years of a company from `cut` on: the next `PIT_H` fiscal years are in sequence, the history has `min_years`
/// years, and the base year has a ROE and a common equity above 0.
pub fn origins(years: &[BankYear], cut: i32, rules: &Rules) -> Vec<Origin> {
    let rows = bank_rows(years);
    let mut out = Vec::new();
    for b in 0..rows.len() {
        if rows[b].roe.year < cut || b + PIT_H >= rows.len() {
            continue;
        }
        if !rows[b..=b + PIT_H].windows(2).all(|w| gap_days(&w[0].roe.end, &w[1].roe.end).is_some_and(|g| (350..=380).contains(&g))) {
            continue;
        }
        let history = window(years, b);
        let (Some(r0), Some(b0)) = (history.last().and_then(|y| y.roe), rows[b].roe.equity.filter(|x| *x > 0.0)) else { continue };
        if history.len() < rules.min_years {
            continue;
        }
        let mut o = Origin { b, year: rows[b].roe.year, r0, b0, roe: [None; PIT_H], star: [None; PIT_H], equity: [None; PIT_H] };
        let mut change = Some(0.0);
        for h in 0..PIT_H {
            let later = &rows[b + 1 + h];
            change = change.zip(later.star).map(|(a, s)| a + s);
            o.roe[h] = later.roe_real;
            o.star[h] = change.map(|c| c / b0);
            o.equity[h] = later.roe.equity.filter(|x| *x > 0.0).map(|e| e / b0 - 1.0);
        }
        out.push(o);
    }
    out
}

/// The quantities of the test (the rows of `Scores::cells`).
pub const QUANTITIES: [&str; 3] = ["(a) ROE", "(b) B*(T+h) / B(T) - 1", "common equity as filed, B(T+h) / B(T) - 1 (no pass rule)"];
/// The forecasts of B4 (the columns of `Scores::abs`).
pub const FORECASTS: [&str; 3] = ["median of the model", "last ROE", "class median"];

/// The counts and the errors of one company or of a set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scores {
    /// `[quantity][horizon]`.
    pub cells: [[Cell; PIT_H]; 3],
    /// Sum of the absolute errors of the ROE, `[forecast][horizon]`, and the number of company-years of each horizon.
    pub abs: [[f64; PIT_H]; 3],
    pub n: [usize; PIT_H],
}

impl Scores {
    pub fn add(&mut self, other: &Scores) {
        for (dst, src) in self.cells.iter_mut().flatten().zip(other.cells.iter().flatten()) {
            dst.n += src.n;
            dst.below += src.below;
            dst.inside += src.inside;
            dst.above += src.above;
            dst.below_p50 += src.below_p50;
        }
        for (dst, src) in self.abs.iter_mut().flatten().zip(other.abs.iter().flatten()) {
            *dst += src;
        }
        for h in 0..PIT_H {
            self.n[h] += other.n[h];
        }
    }

    /// Mean absolute error of a forecast at a horizon.
    pub fn mae(&self, forecast: usize, h: usize) -> f64 {
        self.abs[forecast][h] / self.n[h] as f64
    }

    /// Mean absolute error over all company-years of T+1 to T+3.
    pub fn mae_all(&self, forecast: usize) -> f64 {
        self.abs[forecast].iter().sum::<f64>() / self.n.iter().sum::<usize>() as f64
    }

    /// B3 at one cut: each horizon of the ROE and of B* passes (the reading of the test U3 of the utilities).
    pub fn b3(&self) -> bool {
        self.cells[..2].iter().flatten().all(Cell::passes)
    }

    /// B4 at one cut: the error of the median of the model is below that of each simple rule.
    pub fn b4(&self) -> bool {
        self.mae_all(0) < self.mae_all(1) && self.mae_all(0) < self.mae_all(2)
    }
}

impl Origin {
    /// Take the outcome of one label year out: the ROE of that year, and each cumulative growth that contains it.
    pub(super) fn without(&mut self, year: i32) {
        for h in 0..PIT_H {
            let target = self.year + 1 + h as i32;
            if target == year {
                self.roe[h] = None;
            }
            if self.year < year && target >= year {
                self.star[h] = None;
                self.equity[h] = None;
            }
        }
    }
}

/// The company-year of the information rows of B3 (Quality and Risk, 2026-12-22): FCNCA 2023, ROE +130%, probably the gain on a
/// purchase below book value. The rows without it have no pass rule.
pub const INFO_WITHOUT: (&str, i32) = ("FCNCA", 2023);

/// The scores of one company at a cut. The model of each base year is made as `build_excess` makes it: the own numbers from
/// the window up to the base year, the class numbers of the cut.
pub fn company_scores(years: &[BankYear], class: &BankClass, cut: i32, paths: usize, seed: u64, rules: &Rules, without: Option<i32>) -> Scores {
    let mut s = Scores::default();
    for mut o in origins(years, cut, rules) {
        if let Some(y) = without {
            o.without(y);
        }
        let fit = own_fit_capped(&window(years, o.b), &class.base, Some(class.slope));
        // the cost of equity and the growth cap are not read: the paths of the ROE and of the book equity do not depend on them
        let ex = Excess { b0: o.b0, r0: o.r0, mu: fit.mu, phi: class.base.phi, sigma: class.base.sigma, sigma_x: class.sigma_x, payout: fit.payout, payout_yield: None, k: 0.08, g_cap: 0.03, years: rules.years.max(PIT_H) };
        let sim = ex.shocked_paths(paths, seed);
        let band = |f: &dyn Fn(&RoeEquity) -> f64| {
            let v = sorted_copy(&sim.iter().map(f).collect::<Vec<_>>());
            [percentile(&v, 10.0), percentile(&v, 50.0), percentile(&v, 90.0)]
        };
        for h in 0..PIT_H {
            let roe = band(&|p| p.0[h]);
            let growth = band(&|p| p.1[h + 1] / p.1[0] - 1.0);
            if let Some(real) = o.roe[h] {
                s.cells[0][h].add(real, roe);
                for (i, forecast) in [roe[1], o.r0, class.base.median_roe].into_iter().enumerate() {
                    s.abs[i][h] += (forecast - real).abs();
                }
                s.n[h] += 1;
            }
            if let Some(real) = o.star[h] {
                s.cells[1][h].add(real, growth);
            }
            if let Some(real) = o.equity[h] {
                s.cells[2][h].add(real, growth);
            }
        }
    }
    s
}

/// All fiscal years of a ticker from its facts, with the template of each year (no per-share value is scored).
fn load_years(registry: &Registry, cache: &Path, ticker: &str) -> Option<Vec<(&'static str, BankYear)>> {
    let facts = mapcheck::run::read_facts(&mapcheck::run::facts_path(cache, ticker)?).ok()?;
    if !facts.has_us_gaap() {
        return None;
    }
    let basis = super::share_basis::Basis { splits: &[], ticker, to: "" };
    let ends = mapcheck::facts::period_ends(&facts, &registry.anchors, mapcheck::facts::Forms::Annual, None);
    Some(
        ends.iter()
            .map(|end| {
                let p = mapcheck::mapper::resolve_period_with(registry, &facts, end, mapcheck::facts::Forms::Annual, None);
                (filer_template(registry, &p), BankYear::from_period(registry, &p, &basis))
            })
            .collect(),
    )
}

/// A ticker of the lists with a SIC code of the set: the ticker, the code, and all fiscal years with their template.
type Loaded = (String, Option<u32>, Vec<(&'static str, BankYear)>);

/// The set of one cut: the members with all their fiscal years, and the companies with a SIC code of the set that are not in
/// it, with the reason.
type CutSet = (Vec<(String, Vec<BankYear>)>, Vec<(String, String)>);

/// The rules of the set on the last fiscal year with a label year up to the cut.
fn members_at(loaded: &[Loaded], cut: i32) -> CutSet {
    let (mut members, mut out) = (Vec::new(), Vec::new());
    for (ticker, sic, years) in loaded {
        let Some((template, last)) = years.iter().rfind(|(_, y)| up_to(&y.y.end, cut)) else {
            out.push((ticker.clone(), format!("no fiscal year up to {cut}")));
            continue;
        };
        match set_rule(template, *sic, Some(last)) {
            Ok(()) => members.push((ticker.clone(), years.iter().map(|(_, y)| y.clone()).collect())),
            Err(why) => out.push((ticker.clone(), why)),
        }
    }
    (members, out)
}

/// ROE ratios up to the cut that are outside `limits`, and all ratios (a count only; the ratios of `roe_years` without its limits).
fn outside(members: &[(String, Vec<BankYear>)], cut: i32, limits: (f64, f64)) -> (usize, usize) {
    let (mut out, mut all) = (0, 0);
    for (_, years) in members {
        for w in years.windows(2) {
            let sequence = gap_days(&w[0].y.end, &w[1].y.end).is_some_and(|g| (350..=380).contains(&g));
            if let (true, Some(n), Some(b)) = (sequence && up_to(&w[1].y.end, cut), w[1].y.net_income_common, w[0].y.equity_common.filter(|b| *b > 0.0)) {
                all += 1;
                out += usize::from(n / b <= limits.0 || n / b >= limits.1);
            }
        }
    }
    (out, all)
}

fn pct(x: f64) -> String {
    format!("{:.2}", x * 100.0)
}

/// The label of the row of the three horizons together (no pass rule).
const POOLED: &str = "1 to 3";

/// The tables of B3 and B4 for one set of scores. `judge`: print the pass rule (one cut); the pooled rows have none.
fn tables(s: &mut String, scores: &Scores, judge: bool) {
    b3_table(s, scores, judge);
    b4_table(s, scores);
}

fn b3_table(s: &mut String, scores: &Scores, judge: bool) {
    let _ = writeln!(s, "\nB3 | quantity | T+h | tests | below P10 % | inside P10-P90 % | above P90 % | below P50 % | pass rule (inside 75-85, each tail 5-15)");
    for (q, name) in QUANTITIES.iter().enumerate() {
        let mut total = Cell::default();
        let rows = scores.cells[q].iter().enumerate().map(|(h, c)| (format!("{}", h + 1), *c));
        for c in &scores.cells[q] {
            total.n += c.n;
            total.below += c.below;
            total.inside += c.inside;
            total.above += c.above;
            total.below_p50 += c.below_p50;
        }
        for (h, c) in rows.chain(std::iter::once((POOLED.to_string(), total))) {
            let p = |x: usize| x as f64 / c.n.max(1) as f64 * 100.0;
            let verdict = if q == 2 || !judge || h == POOLED { "none" } else if c.passes() { "pass" } else { "FAIL" };
            let _ = writeln!(s, "B3 | {name} | {h} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {verdict}", c.n, p(c.below), p(c.inside), p(c.above), p(c.below_p50));
        }
    }
}

fn b4_table(s: &mut String, scores: &Scores) {
    let _ = writeln!(s, "\nB4 | mean absolute error of the ROE, points | T+h | company-years | {}", FORECASTS.join(" | "));
    for h in 0..PIT_H {
        let _ = writeln!(s, "B4 | | {} | {} | {} | {} | {}", h + 1, scores.n[h], pct(scores.mae(0, h)), pct(scores.mae(1, h)), pct(scores.mae(2, h)));
    }
    let _ = writeln!(s, "B4 | | mean 1 to 3 | {} | {} | {} | {}", scores.n.iter().sum::<usize>(), pct(scores.mae_all(0)), pct(scores.mae_all(1)), pct(scores.mae_all(2)));
}

/// The text of `fa dcf pit --template bank`.
pub fn pit_report(cache: &Path, cuts: &[i32], paths: usize, seed: u64, rules: &Rules, counts_only: bool) -> R<String> {
    for cut in cuts {
        super::blind::guard_scored_years("fa dcf pit --template bank", Some(*cut), None)?;
    }
    let registry = Registry::embedded().map_err(DcfError)?;
    let loaded: Vec<Loaded> = universe_tickers()
        .par_iter()
        .filter_map(|t| {
            let sic = sic_of(cache, t);
            sic_rule(sic).ok()?;
            load_years(&registry, cache, t).map(|y| (t.clone(), sic, y))
        })
        .collect();
    let mut s = String::new();
    let _ = writeln!(s, "POINT-IN-TIME TEST of the bank model (B3 and B4){}. OUT OF SAMPLE: the class numbers of a cut come from the fiscal years up to the cut only; the base years are the cut and later.", if counts_only { ", COUNTS ONLY: no score is computed" } else { "" });
    let _ = writeln!(s, "Command: fa dcf pit --template bank{} --paths {paths} --seed {seed}{}", if cuts.len() == 1 { format!(" --cut {}", cuts[0]) } else { String::new() }, if counts_only { " --counts-only" } else { "" });
    let mut pooled = Scores::default();
    let (mut b3, mut b4) = (Vec::new(), Vec::new());
    for &cut in cuts {
        let (members, rejected) = members_at(&loaded, cut);
        let base: Vec<Vec<Origin>> = members.iter().map(|(_, y)| origins(y, cut, rules)).collect();
        let _ = writeln!(s, "\n=== CUT {cut} ===");
        let _ = writeln!(s, "{} banks in the set: {}", members.len(), members.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" "));
        let _ = writeln!(s, "SIC 6021 or 6022 and not in the set at the cut: {}", if rejected.is_empty() { "none".to_string() } else { rejected.iter().map(|(t, why)| format!("{t} ({why})")).collect::<Vec<_>>().join("; ") });
        let mut years: BTreeMap<i32, usize> = BTreeMap::new();
        for o in base.iter().flatten() {
            *years.entry(o.year).or_default() += 1;
        }
        let _ = writeln!(s, "Base years (label year: companies): {}; total {}", years.iter().map(|(y, n)| format!("{y}: {n}")).collect::<Vec<_>>().join(", "), years.values().sum::<usize>());
        if counts_only {
            for (name, get) in [("ROE", 0), ("B*", 1), ("equity as filed", 2)] {
                let count = |h: usize| base.iter().flatten().filter(|o| [o.roe, o.star, o.equity][get][h].is_some()).count();
                let _ = writeln!(s, "Observations of {name}: T+1 {}, T+2 {}, T+3 {}", count(0), count(1), count(2));
            }
            for limits in [ROE_LIMITS, BANK_ROE_LIMITS] {
                let (out, all) = outside(&members, cut, limits);
                let _ = writeln!(s, "ROE ratios up to the cut outside {:.0}% to {:.0}%: {out} of {all}", limits.0 * 100.0, limits.1 * 100.0);
            }
            continue;
        }
        let set: Vec<(String, Vec<BankRow>)> = members.iter().map(|(t, y)| (t.clone(), bank_rows(y))).collect();
        let class = bank_class(&set, None, Some(cut)).ok_or_else(|| DcfError(format!("no class numbers from the fiscal years up to {cut}")))?;
        let _ = writeln!(s, "Class numbers at the cut: {}", class.base.text());
        let _ = writeln!(s, "  sigma_x {:.2}%; {}", class.sigma_x * 100.0, class.slope_text());
        let _ = writeln!(s, "  {}", class.x_text());
        let score = |leave_out: bool| {
            let results: Vec<Scores> = members.par_iter().map(|(t, y)| company_scores(y, &class, cut, paths, seed, rules, (leave_out && t == INFO_WITHOUT.0).then_some(INFO_WITHOUT.1))).collect();
            let mut total = Scores::default();
            results.iter().for_each(|r| total.add(r));
            total
        };
        let total = score(false);
        tables(&mut s, &total, true);
        let _ = writeln!(s, "B3 at the cut {cut}: each horizon of (a) and (b) passes: {}", if total.b3() { "yes" } else { "NO" });
        b3.push(total.b3());
        let _ = writeln!(s, "Information, no pass rule: B3 without {} {}", INFO_WITHOUT.0, INFO_WITHOUT.1);
        b3_table(&mut s, &score(true), false);
        let _ = writeln!(s, "B4 at the cut {cut}: the median of the model has a lower error than each of the two simple rules (mean of T+1 to T+3): {}", if total.b4() { "yes" } else { "NO" });
        b4.push(total.b4());
        pooled.add(&total);
    }
    if !counts_only && cuts.len() > 1 {
        let _ = writeln!(s, "\n=== ALL CUTS POOLED (a company-year of both cuts counts two times; no pass rule is on this table) ===");
        tables(&mut s, &pooled, false);
        let _ = writeln!(s, "B3 (at BOTH cuts): {}", if b3.iter().all(|x| *x) { "pass" } else { "FAIL" });
        let _ = writeln!(s, "B4 (at BOTH cuts): {}", if b4.iter().all(|x| *x) { "pass" } else { "FAIL" });
    }
    let _ = writeln!(s, "\nLIMITS");
    let _ = writeln!(s, "  - The class is the names of today (survivor bias: a bank that failed or was bought is not in it); the SIC code is the code of today.");
    let _ = writeln!(s, "  - The facts have restated values for earlier years (`docs/HIDDEN-ASSUMPTIONS.md` #4). The cut is by fiscal-year label, not by filing date: the fiscal year of the cut is treated as known at the cut.");
    let _ = writeln!(s, "  - The company-years of one year move together (2022: the rate rise), so the number of independent observations is close to the number of years. A pass is weak evidence.");
    let _ = writeln!(s, "  - B3(a) is not blind: the study of 2026-11-20 saw the ROE bands on the same banks and years.");
    Ok(s)
}
