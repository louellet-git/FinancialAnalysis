//! The commands of the utility evaluator: the report of `fa dcf utility`, the output of `fa dcf auto` for a utility, and the
//! point-in-time test of the ROE and the book equity of the utilities (`fa dcf pit --template utility`). Ticket
//! `T-20261120-evaluator-utility`; the tests U3, U4 and U6 of the design.

use super::auto::*;
use super::auto_cli::{as_of_of, cache_dir, curve_and_index, jobs_of, map_inputs_raw, num, Opts};
use super::auto_utility::*;
use super::stats::{percentile, sorted_copy};
use super::DcfError;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::fmt::Write;
use std::path::Path;

type R<T> = Result<T, DcfError>;

fn e<T>(m: impl Into<String>) -> R<T> {
    Err(DcfError(m.into()))
}

pub const USAGE: &str = "\
fa dcf utility [TICKER ... | --tickers-file FILE] [OPTIONS]
  The excess-return value of the regulated utilities (template `utility`) and the class numbers behind it. Without a ticker:
  all utilities of the two universe lists (sp500.txt and next500.txt). The class numbers are computed from the company-years of
  the utilities filed on or before the date. One row for each utility: the value at the means, P10, P50, P90 (ROE shocks),
  value over book, the share of the value from the terminal value, k, g, the value at k - 1 point and k + 1 point, the flags
  (terminal share above 60%, k - g below 2 points) or the refusal. The price is shown for comparison only; it is never an input.
  --cache DIR     company facts (default <repo>/data/raw)
  --as-of DATE    date of the model, of the curve and of the class numbers (default today). With a date, the facts and the
                  close are those of the date, as for `fa dcf auto`
  --sims N (4000) paths for each ticker       --seed S (7)
  --rules K=V,..  change a rule (the list: fa dcf auto --help); the rules that a utility reads: years, erp, beta_weight, rf, long_run
  --class-only    print the class numbers only
  --out FILE      write the text to FILE";

/// The output of `fa dcf auto` for a utility (a value from the excess-return model). Returns after the text.
pub fn print_auto(ticker: &str, m: &AutoModel, price: Option<f64>, sims: usize, seed: u64, json: bool, explain: bool) -> R<()> {
    let u = m.utility.as_ref().ok_or_else(|| DcfError("no utility model".into()))?;
    let v = u.evaluate(sims, seed).map_err(|x| DcfError(x.to_string()))?;
    let bank = m.summary.size == "bank";
    // design B6 of the bank model: the value with a full fade, for each share
    let insurer = m.summary.size == "insurer";
    let fade = (bank || insurer).then(|| super::auto_bank::full_fade(&u.ex) / u.shares);
    if json {
        let shifted = |r: &Result<f64, String>| r.as_ref().ok().copied();
        let mut out = serde_json::json!({
            "ticker": ticker, "model": "excess_return", "value_at_means": v.at_means, "p10": v.p10, "p50": v.p50, "p90": v.p90, "mean": v.mean,
            "book": v.book, "pv_spreads": v.pv_spreads, "pv_terminal": v.pv_terminal, "terminal_share": v.terminal_share,
            "k": u.ex.k, "g": u.ex.growth(), "value_k_minus_1": shifted(&v.k_minus), "value_k_plus_1": shifted(&v.k_plus),
            "price": price, "seed": seed, "paths": sims, "flags": v.flags(), "warnings": m.warnings,
        });
        if let Some(f) = fade {
            out["value_over_book"] = serde_json::json!(v.at_means / v.book);
            out["value_full_fade"] = serde_json::json!(f);
        }
        if let Some(a) = u.aoci {
            out["value_with_aoci"] = serde_json::json!(with_aoci(u, a));
        }
        println!("{out}");
        return Ok(());
    }
    if explain {
        println!("\nTHE NUMBERS OF THE MODEL (value, source, rule)");
        for r in &m.rows {
            println!("  {}: {}\n      source: {}\n      rule:   {}", r.input, r.value, r.source, r.rule);
        }
    }
    if !m.warnings.is_empty() {
        println!("\nWARNINGS");
        for w in &m.warnings {
            println!("  - {w}");
        }
    }
    if insurer {
        println!("\nINSURER VALUE: excess return on common equity without AOCI (pairs of past shocks, {sims} paths, seed {seed}); there is no path model file for this template");
        println!("  {}", super::auto_insurer::BANNER_INSURER);
    } else if bank {
        println!("\nBANK VALUE: excess return on common equity (ROE and x shocks, {sims} paths, seed {seed}); there is no path model file for this template");
        println!("  {}", super::auto_bank::BANNER_BANK);
    } else {
        println!("\nUTILITY VALUE: excess return on common equity (ROE shocks, {sims} paths, seed {seed}); there is no path model file for this template");
        println!("  {BANNER_UTILITY}");
    }
    println!("  value at the means ${:.2} for each share: book ${:.2} + PV of the spreads ${:.2} + PV of the terminal value ${:.2} (terminal share {:.1}%)", v.at_means, v.book, v.pv_spreads, v.pv_terminal, v.terminal_share * 100.0);
    let show = |r: &Result<f64, String>| r.as_ref().map_or_else(|x| format!("no value ({x})"), |x| format!("${x:.2}"));
    // the band of the ROE shocks next to the band of the cost of equity (the larger one; the flags rarely fire)
    let shocks = if insurer { "ROE and payout shocks" } else if bank { "ROE and x shocks" } else { "ROE shocks only" };
    println!("  value over book {:.2}; P10 ${:.2} | P50 ${:.2} | P90 ${:.2} | mean ${:.2} ({shocks}); value at k + 1 point {} | at k - 1 point {} (the cost of equity)", v.at_means / v.book, v.p10, v.p50, v.p90, v.mean, show(&v.k_plus), show(&v.k_minus));
    if let Some(f) = fade {
        println!("  value with a full fade (the ROE goes to k in a straight line over the years, no terminal value) ${f:.2}");
    }
    if let Some(x) = u.aoci.and_then(|a| with_aoci(u, a)) {
        println!("  value with AOCI in the book equity (information only) ${x:.2}");
    }
    println!("  k {:.2}%, g {:.2}%, k - g {:.2} points", u.ex.k * 100.0, u.ex.growth() * 100.0, v.spread * 100.0);
    for f in v.flags() {
        println!("  FLAG: {f}");
    }
    if let Some(p) = price {
        println!("  for comparison only: the price ${p:.2}; value at the means over price {:.2}; the price is not an input", v.at_means / p);
    }
    Ok(())
}

/// The value at the means for each share with the AOCI in `B(0)` (insurer model; information only).
fn with_aoci(u: &UtilityModel, aoci: f64) -> Option<f64> {
    let ex = super::excess_return::Excess { b0: u.ex.b0 + aoci, ..u.ex };
    ex.at_means().ok().map(|p| p.value / u.shares)
}

fn universe_or_given(o: &Opts) -> R<Vec<String>> {
    let mut tickers: Vec<String> = o.positional.iter().map(|t| t.to_uppercase()).collect();
    if let Some(f) = o.get("--tickers-file") {
        tickers.extend(mapcheck::cli::read_ticker_file(f).map_err(DcfError)?);
    }
    Ok(tickers)
}

/// `fa dcf utility`. Returns the exit code.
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
    let o = Opts::parse(args, &["--cache", "--as-of", "--sims", "--seed", "--rules", "--tickers-file", "--out", "--jobs"], &["--class-only"])?;
    let cache = cache_dir(repo, &o);
    let (as_of, as_of_day) = as_of_of(&o)?;
    let cut = o.get("--as-of");
    if cut.is_some() {
        eprintln!("{}", super::auto_cli::as_of_note(&as_of, None));
    }
    let (sims, seed): (usize, u64) = (o.num("--sims", 4000)?, o.num("--seed", 7)?);
    let jobs = jobs_of(&o)?;
    let rules = super::auto_pit::parse_rules(o.get("--rules").unwrap_or(""))?;
    let mut out = String::new();
    let _ = writeln!(out, "UTILITIES: excess return on common equity, as of {as_of}, {sims} paths, seed {seed}, store {}. {BANNER_UTILITY}", cache.display());

    // the class numbers: the utilities of the two universe lists, fiscal years filed on or before the date
    let series = utility_series(&cache, &universe_tickers(), as_of_day, jobs)?;
    let class = class_numbers(&series, Some(&as_of), None, None);
    let _ = writeln!(out, "\nCLASS NUMBERS (all fiscal years filed on or before {as_of}; {} utilities in the lists)", series.len());
    match &class {
        Some(c) => {
            let _ = writeln!(out, "  all years:  {}", c.text());
            if let Some(c14) = class_numbers(&series, Some(&as_of), Some(2014), None) {
                let _ = writeln!(out, "  from 2014 (the years of the study): {}", c14.text());
            }
        }
        None => {
            let _ = writeln!(out, "  not available: fewer company-years than the least cell of the table");
        }
    }
    let _ = writeln!(out, "  The study (B4, fiscal years 2014 to 2025, 34 utilities): median ROE 10.1%, payout (dividends + buybacks) P10 0.48 and P90 1.04, phi 0.20, sigma 5.8 points, tau 0.7 points, weight of the own mean 0.10. A check, not an input.");
    if o.flag("--class-only") {
        print!("{out}");
        return finish(&o, &out);
    }
    let Some(class) = class else { return e("no class numbers: no value for any utility") };

    // the models
    let given = universe_or_given(&o)?;
    let members: Vec<String> = if given.is_empty() { series.iter().map(|(t, _)| t.clone()).collect() } else { given };
    let (mut inputs, _) = map_inputs_raw(&cache, &members, as_of_day, cut, super::auto_cli::MAP_PERIODS, jobs)?;
    for i in inputs.iter_mut().filter(|i| i.template == "utility") {
        i.utility_class = Some(class.clone());
    }
    let (curve, index) = curve_and_index(&cache, &as_of);
    let rows: Vec<Row> = inputs
        .par_iter()
        .map(|inp| {
            let market = market_at(&cache, &inp.ticker, &as_of, None, cut, &rules, curve.as_ref(), index.as_deref());
            let res = if inp.template != "utility" {
                Err(format!("template {}: not a utility by the rule", inp.template))
            } else {
                build_utility(inp, &market, &rules)
                    .map_err(|r| r.to_string())
                    .and_then(|m| m.utility.map(|u| *u).ok_or_else(|| "no utility model".to_string()))
                    .and_then(|u| u.evaluate(sims, seed).map(|v| (u, v)).map_err(|x| x.to_string()))
            };
            (inp.ticker.clone(), inp.status.clone(), res, market.price)
        })
        .collect();
    let _ = writeln!(out, "\nVALUES (US$ for each share; k - 1 and k + 1: the value at the means with the cost of equity one point lower and higher)");
    let _ = writeln!(out, "ticker,status,value_at_means,p10,p50,p90,book_per_share,value_over_book,terminal_share,k,g,k_minus_g,value_k_minus_1,value_k_plus_1,price,flags_or_refusal");
    let (mut vob, mut tshare, mut positive, mut flagged) = (Vec::new(), Vec::new(), 0usize, 0usize);
    let mut valued = 0usize;
    for (t, status, res, price) in &rows {
        match res {
            Ok((u, v)) => {
                valued += 1;
                positive += usize::from(v.at_means > 0.0);
                vob.push(v.at_means / v.book);
                tshare.push(v.terminal_share);
                let flags = v.flags();
                flagged += usize::from(!flags.is_empty());
                let sh = |r: &Result<f64, String>| r.as_ref().map_or("no value".to_string(), |x| num(*x, 2));
                let _ = writeln!(
                    out,
                    "{t},{status},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    num(v.at_means, 2), num(v.p10, 2), num(v.p50, 2), num(v.p90, 2), num(v.book, 2), num(v.at_means / v.book, 2), num(v.terminal_share, 3),
                    num(u.ex.k, 4), num(u.ex.growth(), 4), num(v.spread, 4), sh(&v.k_minus), sh(&v.k_plus), price.map_or(String::new(), |p| num(p, 2)), flags.join("; ")
                );
            }
            Err(why) => {
                let _ = writeln!(out, "{t},{status},,,,,,,,,,,,,{},{}", price.map_or(String::new(), |p| num(p, 2)), why.replace(',', ";"));
            }
        }
    }
    let q = |v: &[f64]| {
        let s = sorted_copy(&v.iter().copied().filter(|x| x.is_finite()).collect::<Vec<_>>());
        if s.is_empty() { "no values".to_string() } else { format!("P10 {:.2} | P25 {:.2} | P50 {:.2} | P75 {:.2} | P90 {:.2} (n = {})", percentile(&s, 10.0), percentile(&s, 25.0), percentile(&s, 50.0), percentile(&s, 75.0), percentile(&s, 90.0), s.len()) }
    };
    let _ = writeln!(out, "\nRESULT: {} tickers, {valued} with a value, {positive} with a value above 0, {flagged} with a flag", rows.len());
    let _ = writeln!(out, "  value over book: {}", q(&vob));
    let _ = writeln!(out, "  share of the value from the terminal value: {}", q(&tshare));
    let _ = writeln!(out, "  The mixed holding companies (an unregulated part in the equity) are valued as if the whole equity were regulated (design 2c).");
    print!("{out}");
    finish(&o, &out)
}

const BANNER_UTILITY: &str = "U3 failed: B(t) is not validated; about half of the value rests on it; a screen, not for a decision. The price is for comparison only.";

fn finish(o: &Opts, text: &str) -> R<()> {
    if let Some(path) = o.get("--out") {
        std::fs::write(path, text).map_err(|x| DcfError(format!("{path}: {x}")))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// The point-in-time test (U3)
// ---------------------------------------------------------------------------------------------

/// Horizons of the test: T+1 to T+3.
pub const PIT_H: usize = 3;

/// The result of one company: for each base year, the label year and the cells of the ROE, of the book value for each share, and of the total common equity.
type BaseYearCells = Vec<(i32, [[Cell; PIT_H]; 3])>;
/// The fiscal years of a ticker with the template of each year.
type TemplatedYears = Vec<(String, YearData)>;
/// One row of the report: the ticker, the status, the model with its value (or the refusal text), and the price.
type Row = (String, String, Result<(UtilityModel, UtilityValue), String>, Option<f64>);

/// One cell of the test: the real value against the band of the model (P10, P50, P90).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cell {
    pub n: usize,
    pub below: usize,
    pub inside: usize,
    pub above: usize,
    pub below_p50: usize,
}

impl Cell {
    pub(super) fn add(&mut self, actual: f64, q: [f64; 3]) {
        self.n += 1;
        if actual < q[0] {
            self.below += 1;
        } else if actual > q[2] {
            self.above += 1;
        } else {
            self.inside += 1;
        }
        self.below_p50 += usize::from(actual < q[1]);
    }

    /// The pass rule of the design (3a): inside 75% to 85%, each tail 5% to 15%.
    pub fn passes(&self) -> bool {
        let s = |x: usize| x as f64 / self.n.max(1) as f64 * 100.0;
        (75.0..=85.0).contains(&s(self.inside)) && (5.0..=15.0).contains(&s(self.below)) && (5.0..=15.0).contains(&s(self.above))
    }
}

/// The observations of one company: for each base year with the ROE and the equity of the next `PIT_H` years, the cells of the
/// ROE and of the growth of the common equity. The model is made from the years up to the base year only, with the class numbers
/// of `class` (made from the years up to the cut).
pub fn company_cells(years: &[YearData], class: &UtilityClass, cut: i32, paths: usize, seed: u64, rules: &Rules) -> (BaseYearCells, usize) {
    let all = roe_years(years);
    let mut out = Vec::new();
    let mut origins = 0usize;
    for b in 0..all.len() {
        if all[b].year < cut || b + PIT_H >= all.len() {
            continue;
        }
        let later = &all[b + 1..=b + PIT_H];
        // the years after the base year are in sequence with it
        let chain: Vec<&RoeYear> = std::iter::once(&all[b]).chain(later.iter()).collect();
        if !chain.windows(2).all(|w| gap_ok(&w[0].end, &w[1].end)) {
            continue;
        }
        let history = &all[..=b];
        let fit = own_fit(history, class);
        let (Some(r0), Some(b0)) = (fit.r0, all[b].equity.filter(|x| *x > 0.0)) else { continue };
        // the cost of equity and the growth cap are not read: the paths of the ROE and of the book equity do not depend on them
        let ex = super::excess_return::Excess { b0, r0, mu: fit.mu, phi: class.phi, sigma: class.sigma, sigma_x: 0.0, payout: fit.payout, payout_yield: None, k: 0.08, g_cap: 0.03, years: rules.years.max(PIT_H) };
        let sim = ex.shocked_paths(paths, seed);
        let band = |f: &dyn Fn(&super::excess_return::RoeEquity) -> f64| {
            let s = sorted_copy(&sim.iter().map(f).collect::<Vec<_>>());
            [percentile(&s, 10.0), percentile(&s, 50.0), percentile(&s, 90.0)]
        };
        let mut cells = [[Cell::default(); PIT_H]; 3];
        let per_share = |i: usize| all[i].equity.zip(all[i].shares).filter(|(e, s)| *e > 0.0 && *s > 0.0).map(|(e, s)| e / s);
        let mut any = false;
        for h in 0..PIT_H {
            if let Some(real) = later[h].roe {
                cells[0][h].add(real, band(&|p| p.0[h]));
                any = true;
            }
            // the model's quantity: the book equity of the paths on the shares of the base year (a constant count)
            if let (Some(bv0), Some(bvh)) = (per_share(b), per_share(b + 1 + h)) {
                cells[1][h].add(bvh / bv0 - 1.0, band(&|p| p.1[h + 1] / p.1[0] - 1.0));
                any = true;
            }
            if let Some(real) = later[h].equity.filter(|x| *x > 0.0) {
                cells[2][h].add(real / b0 - 1.0, band(&|p| p.1[h + 1] / p.1[0] - 1.0));
                any = true;
            }
        }
        if any {
            origins += 1;
            out.push((all[b].year, cells));
        }
    }
    (out, origins)
}

fn gap_ok(from: &str, to: &str) -> bool {
    match (mapcheck::dates::parse(from.get(..10).unwrap_or("")), mapcheck::dates::parse(to.get(..10).unwrap_or(""))) {
        (Some(a), Some(b)) => (350..=380).contains(&(b - a)),
        _ => false,
    }
}

/// The fiscal years of a ticker with the template of each year (from the facts of the year): all years, no split factor (no
/// per-share value is scored).
fn load_years(registry: &Registry, cache: &Path, ticker: &str) -> Option<TemplatedYears> {
    let path = mapcheck::run::facts_path(cache, ticker)?;
    let facts = mapcheck::run::read_facts(&path).ok()?;
    if !facts.has_us_gaap() {
        return None;
    }
    let ends = mapcheck::facts::period_ends(&facts, &registry.anchors, mapcheck::facts::Forms::Annual, None);
    let basis = super::share_basis::Basis { splits: &[], ticker, to: "" };
    Some(
        ends.iter()
            .map(|end| {
                let p = mapcheck::mapper::resolve_period_with(registry, &facts, end, mapcheck::facts::Forms::Annual, None);
                (mapcheck::checks::filer_template(registry, &p).to_string(), YearData::from_period(registry, &p, &basis))
            })
            .collect(),
    )
}

/// The result text of the point-in-time test of the utilities at `cut`: the class numbers from the fiscal years up to `cut`
/// (label year), the base years from `cut` on, the bands of the ROE and of the growth of the book value for each share at T+1 to T+3 (and of the total equity as a second row).
pub fn pit_report(cache: &Path, cut: i32, paths: usize, seed: u64, rules: &Rules) -> R<String> {
    let registry = Registry::embedded().map_err(DcfError)?;
    let tickers = universe_tickers();
    let loaded: Vec<(String, TemplatedYears)> = tickers.par_iter().filter_map(|t| load_years(&registry, cache, t).map(|y| (t.clone(), y))).collect();
    // a member: the template of its last fiscal year with a label year up to the cut is `utility`
    let members: Vec<(String, Vec<YearData>)> = loaded
        .into_iter()
        .filter(|(_, ys)| ys.iter().rfind(|(_, y)| super::panel::label_year(&y.end).is_some_and(|l| l <= cut)).is_some_and(|(tpl, _)| tpl == "utility"))
        .map(|(t, ys)| (t, ys.into_iter().map(|(_, y)| y).collect()))
        .collect();
    let set: Vec<(String, Vec<RoeYear>)> = members.iter().map(|(t, y)| (t.clone(), roe_years(y))).collect();
    let class = class_numbers(&set, None, None, Some(cut)).ok_or_else(|| DcfError(format!("no class numbers from the fiscal years up to {cut}")))?;
    let results: Vec<(String, BaseYearCells, usize)> = members.par_iter().map(|(t, y)| {
        let (cells, origins) = company_cells(y, &class, cut, paths, seed, rules);
        (t.clone(), cells, origins)
    }).collect();
    let mut tot = [[Cell::default(); PIT_H]; 3];
    let mut years: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
    for (_, cells, _) in &results {
        for (year, c) in cells {
            *years.entry(*year).or_default() += 1;
            for (q, row) in c.iter().enumerate() {
                for (h, src) in row.iter().enumerate() {
                    let dst = &mut tot[q][h];
                    dst.n += src.n;
                    dst.below += src.below;
                    dst.inside += src.inside;
                    dst.above += src.above;
                    dst.below_p50 += src.below_p50;
                }
            }
        }
    }
    let mut s = String::new();
    let _ = writeln!(s, "POINT-IN-TIME TEST of the utility model (ROE and book value for each share). OUT OF SAMPLE: the class numbers come from the fiscal years up to {cut} only; base years {cut} and later.");
    let _ = writeln!(s, "Command: fa dcf pit --template utility --cut {cut} --paths {paths} --seed {seed}");
    let _ = writeln!(s, "{} utilities of the two universe lists (members by the template of the last fiscal year up to {cut}); {} base years; {paths} paths each.", members.len(), years.values().sum::<usize>());
    let _ = writeln!(s, "Members: {}", members.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(" "));
    let _ = writeln!(s, "Class numbers at the cut: {}", class.text());
    let _ = writeln!(s, "Base years (label year: companies): {}", years.iter().map(|(y, n)| format!("{y}: {n}")).collect::<Vec<_>>().join(", "));
    let _ = writeln!(s, "\nQuantity | T+h | tests | below P10 % | inside P10-P90 % | above P90 % | below P50 % | pass rule (inside 75-85, each tail 5-15)");
    for (name, cells) in [
        ("ROE", &tot[0]),
        ("growth of book value for each share (common equity / diluted shares) between T and T+h", &tot[1]),
        ("total equity (includes share issues; not the model's quantity): B(T+h)/B(T) - 1", &tot[2]),
    ] {
        for (h, c) in cells.iter().enumerate() {
            let p = |x: usize| x as f64 / c.n.max(1) as f64 * 100.0;
            let _ = writeln!(s, "{name} | {} | {} | {:.1} | {:.1} | {:.1} | {:.1} | {}", h + 1, c.n, p(c.below), p(c.inside), p(c.above), p(c.below_p50), if c.passes() { "pass" } else { "FAIL" });
        }
    }
    let _ = writeln!(s, "\nLIMITS");
    let _ = writeln!(s, "  - Survivorship: the universe is today's members of the two lists. The members at the cut are judged by the template of the facts of the cache (restated values, not the values known on the date: `docs/HIDDEN-ASSUMPTIONS.md` #4).");
    let _ = writeln!(s, "  - The class numbers are filtered by fiscal year (label year up to the cut), as `fa dcf pit --cut`, not by filing date.");
    let _ = writeln!(s, "  - The tests of one base year are correlated (a common year effect): the cells have no independent standard error. The first model of the design has no shock of the clean-surplus gap (acquisitions that use shares, other comprehensive income): the equity band can be too narrow.");
    let _ = writeln!(s, "  - No parameter table of the path model is read; the value is not tested here, the bands of the ROE and of the equity are.");
    Ok(s)
}
