//! `fa dcf rollscore`: the score of the base at the last quarter (`Rules::base_roll`) against the base at the last fiscal year.
//! Tests Q4, Q4b, Q5 and Q6 of `analysis/priors/base_four_quarters_design_2026-12-22.md`. No price enters.

use super::auto::{build, ytd_years, AutoInputs, AutoModel, BuildOptions, Market, Rules, YearData};
use super::auto_pit::{fcff_of_rules, parse_rules, pit_setup, HORIZON};
use super::auto_roll::{roll_one, NoRoll, RollLimits, YtdYear};
use super::calibrate::{FadeCell, ProcessTable};
use super::paths::{Mods, PathEngine, F_FCFF, F_REV};
use super::process::PathsSpec;
use super::share_basis::Basis;
use super::stats::{percentile, sorted_copy};
use super::DcfError;
use crate::args::opt;
use mapcheck::facts::{period_ends, CompanyFacts, Forms};
use mapcheck::mapper::{first_10q, resolve_period_with, ytd_chain};
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::path::{Path, PathBuf};

type R<T> = Result<T, DcfError>;

pub const USAGE: &str = "\
fa dcf rollscore [--cache DIR] [--rules K=V,..] [--paths N] [--seed S] [--limit N] [--out FILE]
  Test of the base at the last 10-Q (rule base_roll) against the base at the last fiscal year. For each first, second and third
  quarter from 2017 (the reserved base years are not scored): both models are made from the facts filed on or before the filing date
  of the 10-Q; the P50 at 1 and 2 years after the quarter is scored against the real four quarters. No price.
  --cache DIR     company facts (default data/raw)
  --limit N       the first N companies only: the counts, no score (a check of the code)
  --paths N       paths of each model (2000)       --seed S (7)
  --out FILE      one CSV row for each base";

/// The last fiscal year of the parameter table, and the first calendar year of a base.
const TABLE_TO: i32 = 2015;
const FIRST_BASE: i32 = 2017;
/// A 10-Q filed later than this after the quarter end is not a base.
const MAX_FILING_DAYS: i64 = 100;
/// A calendar year counts as a group with this many companies.
const MIN_COMPANIES: usize = 20;
/// Fiscal years that the mapping reads for a model (as `auto_cli::MAP_PERIODS`).
const YEARS_READ: usize = super::auto_cli::MAP_PERIODS;

/// The scores of one base. Index: the years after the base less 1.
#[derive(Debug, Clone)]
pub struct Base {
    pub ticker: String,
    pub end: String,
    pub year: i32,
    /// The absolute error of ln(revenue): the rolled model, the old model at the same date, the old model with its level moved.
    pub rev: [Option<[f64; 3]>; 2],
    /// The absolute error of the free cash flow divided by the base revenue: the rolled model, the old model.
    pub fcf: [Option<[f64; 2]>; 2],
    /// The place of the real value in P10 to P90 (-1 below, 0 inside, 1 above): rolled revenue, old revenue, rolled cash flow, old cash flow.
    pub place: [[Option<i8>; HORIZON]; 4],
    /// The factors on the older years of its history that are not 1 (`auto_roll::factors`).
    pub factors: Vec<f64>,
}

/// P10, P50 and P90 of the revenue and of the free cash flow of the years 1 to `HORIZON`.
type Bands = [[[f64; 3]; HORIZON]; 2];

fn bands(m: &AutoModel, paths: usize, seed: u64) -> Option<Bands> {
    let mut spec = PathsSpec::from_toml(&m.toml).ok()?;
    spec.projection_years = HORIZON;
    let sim = PathEngine::new(&spec).ok()?.simulate_one_thread(paths, seed, &Mods::default(), true).ok()?;
    let q = |t: usize, f: usize| {
        let s = sorted_copy(&sim.column(t, f));
        [percentile(&s, 10.0), percentile(&s, 50.0), percentile(&s, 90.0)]
    };
    let mut out = [[[0.0; 3]; HORIZON]; 2];
    for (k, f) in [F_REV, F_FCFF].into_iter().enumerate() {
        for (t, cell) in out[k].iter_mut().enumerate() {
            *cell = q(t, f);
        }
    }
    Some(out)
}

fn place(actual: Option<f64>, b: &[f64; 3]) -> Option<i8> {
    actual.map(|a| if a < b[0] { -1 } else if a > b[2] { 1 } else { 0 })
}

/// The errors of the revenue P50 at `h` years after the quarter (`h` from 1): rolled, old at the same date, old with its level moved.
/// `w`: the part of the year from the fiscal year end to the quarter end. `level`: the rolled revenue / the fiscal-year revenue.
pub fn revenue_errors(new: &[f64], old: &[f64], h: usize, w: f64, level: f64, actual: f64) -> [f64; 3] {
    let err = |p: f64| (p / actual).ln().abs();
    let same_date = ((1.0 - w) * old[h - 1].ln() + w * old[h].ln()).exp();
    [err(new[h - 1]), err(same_date), err(old[h - 1] * level)]
}

/// The 97.5% point of Student's t.
pub fn t975(df: usize) -> f64 {
    const T: [f64; 15] = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160, 2.145, 2.131];
    if df == 0 { f64::INFINITY } else { T.get(df - 1).copied().unwrap_or(2.131) }
}

/// The t test of the design: one mean for each calendar year with `MIN_COMPANIES` or more companies, then a t test on these means.
#[derive(Debug, Clone, PartialEq)]
pub struct YearTest {
    pub groups: Vec<(i32, usize, f64)>,
    pub mean: f64,
    pub t: f64,
    pub limit: f64,
}

pub fn year_test(rows: &[(i32, &str, f64)], min_companies: usize) -> Option<YearTest> {
    let mut by: BTreeMap<i32, (std::collections::HashSet<&str>, Vec<f64>)> = BTreeMap::new();
    for (y, t, v) in rows {
        let e = by.entry(*y).or_default();
        e.0.insert(t);
        e.1.push(*v);
    }
    let groups: Vec<(i32, usize, f64)> = by.into_iter().filter(|(_, (c, _))| c.len() >= min_companies).map(|(y, (c, v))| (y, c.len(), v.iter().sum::<f64>() / v.len() as f64)).collect();
    let n = groups.len();
    if n < 2 {
        return None;
    }
    let mean = groups.iter().map(|g| g.2).sum::<f64>() / n as f64;
    let sd = (groups.iter().map(|g| (g.2 - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt();
    Some(YearTest { groups, mean, t: mean / (sd / (n as f64).sqrt()), limit: t975(n - 1) })
}

/// The label of a fiscal year, as in the panel: the calendar year of its middle.
fn fiscal_label(end: &str) -> Option<i32> {
    super::backtest::add_days(end, -182).get(..4)?.parse().ok()
}

fn day(x: &str) -> Option<i64> {
    mapcheck::dates::parse(x)
}

/// The company facts with only the tags of the registry (the filter by date copies the facts for each base).
fn prune(registry: &Registry, mut facts: CompanyFacts) -> CompanyFacts {
    for (ns, m) in facts.facts.iter_mut() {
        m.retain(|name, _| registry.canonical.contains(&format!("{ns}/{name}")));
    }
    facts
}

struct Job<'a> {
    registry: &'a Registry,
    table: &'a ProcessTable,
    fade: &'a [FadeCell],
    rules: &'a Rules,
    paths: usize,
    seed: u64,
}

#[derive(Default)]
struct Out {
    bases: Vec<Base>,
    /// Bases that do not roll, by reason; and bases where a model refuses.
    no_roll: BTreeMap<NoRoll, usize>,
    refused: usize,
}

fn company(job: &Job, ticker: &str, facts: &CompanyFacts) -> Out {
    let mut out = Out::default();
    let reg = job.registry;
    let basis = Basis { splits: &[], ticker, to: "" };
    let map_years = |f: &CompanyFacts, ends: &[String]| -> Vec<YearData> { ends.iter().map(|e| YearData::from_period(reg, &resolve_period_with(reg, f, e, Forms::Annual, None), &basis)).collect() };
    let ends = period_ends(facts, &reg.anchors, Forms::Annual, None);
    let quarters = period_ends(facts, &reg.anchors, Forms::Quarterly, None);
    let days: Vec<i64> = ends.iter().filter_map(|e| day(e)).collect();
    if days.len() != ends.len() || ends.is_empty() {
        return out;
    }
    let all_years = map_years(facts, &ends);
    let limits = RollLimits::default();
    // the real four quarters to the quarter end `q` after the fiscal year `k`, from the facts of today
    let mut known: HashMap<(usize, String), Option<YearData>> = HashMap::new();
    let mut actual = |k: usize, length: i64| -> Option<YearData> {
        let (_, q) = quarters.iter().filter_map(|q| day(q).map(|d| (d, q))).filter(|(d, _)| *d > *days.get(k).unwrap_or(&i64::MAX)).min_by_key(|(d, _)| (d - days[k] - length).abs())?;
        known
            .entry((k, q.clone()))
            .or_insert_with(|| {
                let y: Vec<Option<YtdYear>> = ytd_years(reg, &ytd_chain(reg, facts, &ends[k.saturating_sub(1)..=k], q), &basis);
                // two scopes: no actual value (design, section 3)
                y.get(1)?.as_ref()?.to_scope_of(all_years[k].revenue, &limits).filter(|f| *f == 1.0)?;
                roll_one(&all_years[k], y.first()?.as_ref(), y.get(1)?.as_ref(), false, &limits).ok()
            })
            .clone()
    };
    for q in &quarters {
        let (Some(qd), Some(year)) = (day(q), q.get(..4).and_then(|y| y.parse::<i32>().ok())) else { continue };
        let Some(j) = days.iter().rposition(|d| *d < qd) else { continue };
        let length = qd - days[j];
        if year < FIRST_BASE || !(45..=320).contains(&length) || fiscal_label(&ends[j]).is_none_or(|y| y < FIRST_BASE - 1) {
            continue;
        }
        // the real revenue one year later must exist, else there is nothing to score
        if actual(j + 1, length).is_none() {
            continue;
        }
        let Some(filed) = first_10q(reg, facts, q).filter(|f| day(f).is_some_and(|d| d - qd <= MAX_FILING_DAYS)) else { continue };
        let public = facts.filed_up_to(&filed);
        let seen = period_ends(&public, &reg.anchors, Forms::Annual, Some(YEARS_READ));
        if seen.last() != Some(&ends[j]) {
            continue; // the 10-K of the year before is not public
        }
        let inputs = AutoInputs {
            ticker: ticker.into(),
            template: "standard".into(),
            status: "PASS".into(),
            years: map_years(&public, &seen),
            ytd: ytd_years(reg, &ytd_chain(reg, &public, &seen, q), &basis),
            ..Default::default()
        };
        let on = Rules { base_roll: true, ..job.rules.clone() };
        let rolled = match super::auto_roll::roll(&inputs.years, &inputs.ytd, on.min_years, &on.roll_limits, &super::auto::chain_len) {
            Ok(y) => y.len(),
            Err(why) => {
                *out.no_roll.entry(why).or_default() += 1;
                continue;
            }
        };
        let factors = super::auto_roll::factors(&inputs.years, &inputs.ytd, rolled, &on.roll_limits).into_iter().filter(|f| *f != 1.0).collect();
        let model = |r: &Rules| build(&inputs, job.table, job.fade, &Market::default(), r, BuildOptions { valuation: false }).ok();
        let (Some(new), Some(old)) = (model(&on), model(&Rules { base_roll: false, ..job.rules.clone() })) else {
            out.refused += 1;
            continue;
        };
        let (Some(bn), Some(bo)) = (bands(&new, job.paths, job.seed), bands(&old, job.paths, job.seed)) else {
            out.refused += 1;
            continue;
        };
        let w = length as f64 / 365.25;
        let (rn, ro) = (new.summary.base_revenue, old.summary.base_revenue);
        let p50 = |b: &Bands, k: usize| -> Vec<f64> { b[k].iter().map(|x| x[1]).collect() };
        let mut row = Base { ticker: ticker.into(), end: q.clone(), year, rev: [None; 2], fcf: [None; 2], place: [[None; HORIZON]; 4], factors };
        for h in 1..=HORIZON {
            let real = actual(j + h, length);
            let real_rev = real.as_ref().and_then(|y| y.revenue).filter(|r| *r > 0.0);
            let real_fcf = |tax: f64| real.as_ref().and_then(|y| fcff_of_rules(y, tax, job.rules));
            let fy = all_years.get(j + h);
            row.place[0][h - 1] = place(real_rev, &bn[0][h - 1]);
            row.place[1][h - 1] = place(fy.and_then(|y| y.revenue), &bo[0][h - 1]);
            row.place[2][h - 1] = place(real_fcf(new.summary.tax), &bn[1][h - 1]);
            row.place[3][h - 1] = place(fy.and_then(|y| fcff_of_rules(y, old.summary.tax, job.rules)), &bo[1][h - 1]);
            if h <= 2 {
                row.rev[h - 1] = real_rev.map(|a| revenue_errors(&p50(&bn, 0), &p50(&bo, 0), h, w, rn / ro, a));
                let (n, o) = (p50(&bn, 1), p50(&bo, 1));
                row.fcf[h - 1] = real_fcf(new.summary.tax).zip(real_fcf(old.summary.tax)).map(|(an, ao)| [(n[h - 1] - an).abs() / rn, ((1.0 - w) * o[h - 1] + w * o[h] - ao).abs() / rn]);
            }
        }
        out.bases.push(row);
    }
    out
}

fn verdict(ok: bool) -> &'static str {
    if ok { "PASS" } else { "FAIL" }
}

/// The report: the groups first, then the tests with their pass rules.
fn report(bases: &[Base]) -> String {
    let mut s = String::new();
    let finite = |v: f64| v.is_finite();
    let test = |f: &dyn Fn(&Base) -> Option<f64>| -> Option<YearTest> {
        let rows: Vec<(i32, &str, f64)> = bases.iter().filter_map(|b| f(b).filter(|v| finite(*v)).map(|v| (b.year, b.ticker.as_str(), v))).collect();
        year_test(&rows, MIN_COMPANIES)
    };
    let mean = |f: &dyn Fn(&Base) -> Option<f64>| -> f64 {
        let v: Vec<f64> = bases.iter().filter_map(f).filter(|v| finite(*v)).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    // the groups before the scores
    for h in 0..2 {
        if let Some(t) = test(&|b| b.rev[h].map(|e| e[0] - e[1])) {
            let _ = writeln!(s, "groups at {} year(s): G = {}, limit t = {:.3}: {}", h + 1, t.groups.len(), t.limit, t.groups.iter().map(|(y, n, _)| format!("{y} ({n})")).collect::<Vec<_>>().join(", "));
        }
    }
    let mut line = |name: &str, h: usize, a: f64, b: f64, t: Option<YearTest>, better: bool| {
        let Some(t) = t else {
            let _ = writeln!(s, "{name} at {h} year(s): fewer than 2 groups, no test");
            return;
        };
        let ok = if better { t.t < -t.limit } else { t.t <= t.limit };
        let years = t.groups.iter().map(|(y, _, m)| format!("{y} {m:+.4}")).collect::<Vec<_>>().join(", ");
        let _ = writeln!(s, "{name} at {h} year(s): mean error {a:.4} against {b:.4}; difference by year {:+.4}, t {:+.2} (limit {:.3}): {}\n    {years}", t.mean, t.t, t.limit, verdict(ok));
    };
    for h in 0..2 {
        line("Q4  revenue, new - old", h + 1, mean(&|b| b.rev[h].map(|e| e[0])), mean(&|b| b.rev[h].map(|e| e[1])), test(&|b| b.rev[h].map(|e| e[0] - e[1])), h == 0);
    }
    for h in 0..2 {
        line("Q4b revenue, new - level moved", h + 1, mean(&|b| b.rev[h].map(|e| e[0])), mean(&|b| b.rev[h].map(|e| e[2])), test(&|b| b.rev[h].map(|e| e[0] - e[2])), false);
    }
    for h in 0..2 {
        line("Q5  free cash flow, new - old", h + 1, mean(&|b| b.fcf[h].map(|e| e[0])), mean(&|b| b.fcf[h].map(|e| e[1])), test(&|b| b.fcf[h].map(|e| e[0] - e[1])), false);
    }
    for (name, n, o) in [("revenue", 0, 1), ("free cash flow", 2, 3)] {
        for h in 0..HORIZON {
            // the same companies and dates in both
            let both: Vec<(i8, i8)> = bases.iter().filter_map(|b| b.place[n][h].zip(b.place[o][h])).collect();
            let share = |f: &dyn Fn(&(i8, i8)) -> bool| 100.0 * both.iter().filter(|x| f(x)).count() as f64 / both.len().max(1) as f64;
            let (a, b) = (share(&|x| x.0 == 0), share(&|x| x.1 == 0));
            let ok = (a - 80.0).abs() <= (b - 80.0).abs() + 2.0;
            let _ = writeln!(
                s,
                "Q6  {name} at {} year(s), n {}: new below/inside/above {:.1}/{a:.1}/{:.1}; old {:.1}/{b:.1}/{:.1}: {}",
                h + 1,
                both.len(),
                share(&|x| x.0 < 0),
                share(&|x| x.0 > 0),
                share(&|x| x.1 < 0),
                share(&|x| x.1 > 0),
                verdict(ok)
            );
        }
    }
    s
}

/// The bases with a factor on an older year, and the size of these factors.
fn factor_line(bases: &[Base]) -> String {
    let f = sorted_copy(&bases.iter().flat_map(|b| b.factors.iter().copied()).collect::<Vec<_>>());
    let n = bases.iter().filter(|b| !b.factors.is_empty()).count();
    if f.is_empty() {
        return "bases with a factor not equal to 1 on an older year: 0".into();
    }
    format!("bases with a factor not equal to 1 on an older year: {n}; these {} factors: P10 {:.3}, P50 {:.3}, P90 {:.3}", f.len(), percentile(&f, 10.0), percentile(&f, 50.0), percentile(&f, 90.0))
}

fn csv(bases: &[Base]) -> String {
    let mut s = String::from("ticker,quarter_end,rev1_new,rev1_old,rev1_level,rev2_new,rev2_old,rev2_level,fcf1_new,fcf1_old,fcf2_new,fcf2_old\n");
    let c = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.6}"));
    for b in bases {
        let mut cells = vec![b.ticker.clone(), b.end.clone()];
        for h in 0..2 {
            cells.extend((0..3).map(|k| c(b.rev[h].map(|e| e[k]))));
        }
        for h in 0..2 {
            cells.extend((0..2).map(|k| c(b.fcf[h].map(|e| e[k]))));
        }
        s.push_str(&cells.join(","));
        s.push('\n');
    }
    s
}

pub fn command(repo: &Path, args: &[String]) -> u8 {
    match run(repo, args) {
        Ok(()) => 0,
        Err(x) => {
            eprintln!("fa: {x}");
            2
        }
    }
}

fn run(repo: &Path, args: &[String]) -> R<()> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }
    for (i, a) in args.iter().enumerate() {
        if i % 2 == 0 && !["--cache", "--rules", "--paths", "--seed", "--limit", "--out"].contains(&a.as_str()) {
            return Err(DcfError(format!("unknown option '{a}'")));
        }
    }
    // the old model of a base in `FIRST_BASE` starts from the fiscal year before
    super::blind::guard_scored_years("fa dcf rollscore", Some(FIRST_BASE - 1), None)?;
    let cache = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let num = |k: &str, d: usize| -> R<usize> { opt(args, k).map_or(Ok(d), |v| v.parse().map_err(|_| DcfError(format!("bad {k} '{v}'")))) };
    let (paths, seed) = (num("--paths", 2000)?, num("--seed", 7)? as u64);
    let limit = opt(args, "--limit").map(|_| num("--limit", 0)).transpose()?;
    let rules = parse_rules(opt(args, "--rules").unwrap_or(""))?;
    let setup = pit_setup(&cache, Path::new(""), Some(TABLE_TO), limit, None, None)?;
    let registry = Registry::embedded().map_err(DcfError)?;
    let job = Job { registry: &registry, table: &setup.table, fade: &setup.fade, rules: &rules, paths, seed };
    let outs: Vec<Out> = setup
        .companies
        .par_iter()
        .filter_map(|(t, _)| {
            let facts = mapcheck::run::read_facts(&mapcheck::run::facts_path(&cache, t)?).ok()?;
            Some(company(&job, t, &prune(&registry, facts)))
        })
        .collect();
    let mut no_roll: BTreeMap<NoRoll, usize> = BTreeMap::new();
    outs.iter().flat_map(|o| &o.no_roll).for_each(|(k, n)| *no_roll.entry(*k).or_default() += n);
    let refused: usize = outs.iter().map(|o| o.refused).sum();
    let bases: Vec<Base> = outs.into_iter().flat_map(|o| o.bases).collect();
    println!("fa dcf rollscore: {} companies of the template standard; table to {TABLE_TO}; bases from {FIRST_BASE}; paths {paths}; seed {seed}{}", setup.companies.len(), if limit.is_some() { "; LIMITED RUN" } else { "" });
    println!("bases that roll and are scored: {}; a model refuses: {refused}; bases that do not roll: {}", bases.len(), no_roll.values().sum::<usize>());
    for (why, n) in &no_roll {
        println!("  {n}: {}", why.text());
    }
    println!("{}", factor_line(&bases));
    if limit.is_some() {
        println!("no scores: the score is read one time, on all companies");
        return Ok(());
    }
    print!("{}", report(&bases));
    // a report with no pass rule (condition of Quality and Risk): Q4 and Q4b on the bases with no factor
    let plain: Vec<Base> = bases.iter().filter(|b| b.factors.is_empty()).cloned().collect();
    println!("report only, no pass rule: the {} bases with every factor equal to 1", plain.len());
    report(&plain).lines().skip_while(|l| !l.starts_with("Q4")).take_while(|l| !l.starts_with("Q5")).for_each(|l| println!("  {}", l.replace(": PASS", "").replace(": FAIL", "")));
    if let Some(f) = opt(args, "--out") {
        std::fs::write(f, csv(&bases)).map_err(|x| DcfError(format!("{f}: {x}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand: the old P50 at half a year between 100 and 121 is 110; the level moved by 1.2 is 120; the real value is 110.
    #[test]
    fn the_three_errors() {
        let e = revenue_errors(&[99.0, 0.0], &[100.0, 121.0], 1, 0.5, 1.2, 110.0);
        assert!((e[0] - (110.0f64 / 99.0).ln()).abs() < 1e-12);
        assert!(e[1].abs() < 1e-12);
        assert!((e[2] - (120.0f64 / 110.0).ln()).abs() < 1e-12);
    }

    /// Year means -1, -2, -3: mean -2, standard deviation 1, t = -2 x sqrt(3); a year with one company is not a group.
    #[test]
    fn the_test_on_the_year_means() {
        let rows = [(2017, "A", -0.5), (2017, "B", -1.5), (2018, "A", -2.0), (2018, "B", -2.0), (2019, "A", -4.0), (2019, "B", -2.0), (2020, "A", 50.0)];
        let t = year_test(&rows, 2).unwrap();
        assert_eq!(t.groups, vec![(2017, 2, -1.0), (2018, 2, -2.0), (2019, 2, -3.0)]);
        assert!((t.mean + 2.0).abs() < 1e-12 && (t.t + 2.0 * 3f64.sqrt()).abs() < 1e-12);
        assert_eq!(t.limit, 4.303);
        assert_eq!((t975(8), t975(7), t975(0)), (2.306, 2.365, f64::INFINITY));
    }

    /// The bases do not touch the reserved years.
    #[test]
    fn the_scored_years_are_outside_the_reserved_years() {
        assert!(super::super::blind::guard_scored_years("x", Some(FIRST_BASE - 1), None).is_ok());
        assert!(super::super::blind::guard_scored_years("x", Some(FIRST_BASE - 2), None).is_err());
        // a fiscal year to April 2016 has the label 2015 (reserved); to December 2016 it has 2016
        assert_eq!((fiscal_label("2016-04-30"), fiscal_label("2016-12-31")), (Some(2015), Some(2016)));
    }
}
