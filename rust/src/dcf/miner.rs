//! `fa dcf miner --plan FILE --as-of D`: the value of a miner from the mine plan of its technical report, on random
//! paths of the commodity price (design `analysis/priors/miner_value_model_design_2026-11-25.md`).
//!
//! The main output is the commodity price that the stock price needs. It is a measurement: the close of the stock is
//! read only for it, and no input of the value reads a stock price. The plan file holds the typed inputs, each with
//! its source.

use super::DcfError;
use serde::Deserialize;
use std::path::Path;

type R<T> = Result<T, DcfError>;

fn e<T>(m: impl Into<String>) -> R<T> {
    Err(DcfError(m.into()))
}

const KG_PER_LB: f64 = 0.453_592_37;

#[derive(Debug, Clone, Deserialize)]
pub struct Plan {
    pub company: Company,
    pub study: Study,
    pub update: Option<Update>,
    pub valuation: Valuation,
    #[serde(default)]
    pub spot: Vec<Spot>,
    #[serde(default)]
    pub fx: Vec<Fx>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Company {
    pub ticker: String,
    pub name: String,
    pub shares: f64,
    pub balance_date: String,
    pub filed: String,
    pub cash: f64,
    pub short_term_investments: f64,
    pub debt_usd: f64,
    pub uranium_held_mlb: f64,
    pub other_assets: f64,
    pub corporate_cost_year: f64,
    #[serde(default)]
    pub minorities: f64,
    #[serde(default)]
    pub closure_no_plan: f64,
}

/// The technical report: its base case and its yearly rows.
#[derive(Debug, Clone, Deserialize)]
pub struct Study {
    pub name: String,
    pub filed: String,
    pub price_usd: f64,
    pub fx_usd_per_cad: f64,
    pub discount_real: f64,
    pub npv_after_tax: f64,
    pub npv_pre_tax: f64,
    pub gross_royalty: f64,
    pub profit_royalty_low: f64,
    pub profit_royalty_high: f64,
    pub profit_royalty_tier_cad_per_kg: f64,
    pub income_tax: f64,
    #[serde(default)]
    pub opening_tax_pool: f64,
    #[serde(default)]
    pub opening_royalty_pool: f64,
    /// year, klb, operating cost, project capital, working capital, sustaining capital, salvage, depreciation.
    pub rows: Vec<[f64; 8]>,
}

/// A later cost estimate: factors on the rows of the study, and its printed values at each price.
#[derive(Debug, Clone, Deserialize)]
pub struct Update {
    pub name: String,
    pub filed: String,
    pub capital_factor: f64,
    pub opex_factor: f64,
    pub sustaining_factor: f64,
    pub fx_usd_per_cad: f64,
    #[serde(default)]
    pub npv8: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Valuation {
    pub construction_start: String,
    pub permit_probability: f64,
    #[serde(default)]
    pub resources_outside_plan: f64,
    pub volatility: f64,
    pub erp: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Spot {
    pub date: String,
    pub usd: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Fx {
    pub date: String,
    pub cad_per_usd: f64,
}

/// The cost factors on the rows of the study (1, 1, 1: the study itself).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Factors {
    pub capital: f64,
    pub opex: f64,
    pub sustaining: f64,
}

impl Factors {
    pub const STUDY: Factors = Factors { capital: 1.0, opex: 1.0, sustaining: 1.0 };
    pub fn of(u: &Update) -> Factors {
        Factors { capital: u.capital_factor, opex: u.opex_factor, sustaining: u.sustaining_factor }
    }
}

/// The cash flows of one year of the plan (C$ million).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Year {
    pub revenue: f64,
    pub gross_royalty: f64,
    pub profit_royalty: f64,
    pub income_tax: f64,
    pub pre_tax: f64,
    pub after_tax: f64,
}

/// The cash flows of the plan, one for each row, at the price of each row (US$/lb) and the exchange rate
/// (US$ for C$1). The pools of the study (spending before it) are used when `pools` is true.
pub fn cash_flows(s: &Study, f: Factors, prices: &[f64], fx_usd_per_cad: f64, pools: bool) -> Vec<Year> {
    let mut royalty_pool = if pools { s.opening_royalty_pool } else { 0.0 };
    let mut tax_loss = if pools { s.opening_tax_pool } else { 0.0 };
    let mut out = Vec::with_capacity(s.rows.len());
    for (r, &price) in s.rows.iter().zip(prices) {
        let [_, klb, opex, project, wc, sustaining, salvage, depreciation] = *r;
        let (opex, project, wc) = (opex * f.opex, project * f.capital, wc * f.opex);
        let (sustaining, salvage, depreciation) = (sustaining * f.sustaining, salvage * f.sustaining, depreciation * f.capital);
        let revenue = klb * price / 1000.0 / fx_usd_per_cad;
        let gross_royalty = s.gross_royalty * revenue;
        // profit royalty: the capital (not the working capital) is deducted, the rest carries to the next year
        royalty_pool += project + sustaining + salvage;
        let base = revenue - opex;
        let used = royalty_pool.min(base.max(0.0));
        royalty_pool -= used;
        let profit = (base - used).max(0.0);
        let tier = s.profit_royalty_tier_cad_per_kg * klb * 1000.0 * KG_PER_LB / 1e6;
        let profit_royalty = s.profit_royalty_low * profit.min(tier) + s.profit_royalty_high * (profit - tier).max(0.0);
        // income tax: a loss carries forward
        let mut taxable = revenue - gross_royalty - opex - profit_royalty - depreciation;
        if taxable < 0.0 {
            tax_loss -= taxable;
            taxable = 0.0;
        } else {
            let u = tax_loss.min(taxable);
            tax_loss -= u;
            taxable -= u;
        }
        let income_tax = s.income_tax * taxable;
        let pre_tax = revenue - gross_royalty - opex - (project + wc + sustaining + salvage);
        out.push(Year { revenue, gross_royalty, profit_royalty, income_tax, pre_tax, after_tax: pre_tax - income_tax - profit_royalty });
    }
    out
}

/// The present value at the start of the first row: each row at its middle (row i at i + 0.5 years).
pub fn npv_report(flows: &[f64], rate: f64) -> f64 {
    flows.iter().enumerate().map(|(i, c)| c / (1.0 + rate).powf(i as f64 + 0.5)).sum()
}

/// The after-tax and pre-tax value of the plan at the start of the first row, on one flat price.
pub fn report_values(s: &Study, f: Factors, price: f64, fx_usd_per_cad: f64, rate: f64, pools: bool) -> (f64, f64) {
    let y = cash_flows(s, f, &vec![price; s.rows.len()], fx_usd_per_cad, pools);
    (npv_report(&y.iter().map(|x| x.after_tax).collect::<Vec<_>>(), rate), npv_report(&y.iter().map(|x| x.pre_tax).collect::<Vec<_>>(), rate))
}

fn day(s: &str) -> R<i64> {
    crate::curve::parse_iso(s).ok_or_else(|| DcfError(format!("bad date '{s}'")))
}

/// The dated inputs of one valuation date (each the last on or before the date).
#[derive(Debug, Clone, PartialEq)]
pub struct Dated {
    pub as_of: String,
    pub spot: (String, f64),
    pub fx: (String, f64),
    pub real_rate: (String, f64),
    pub beta: f64,
    pub beta_note: String,
}

/// The value blocks (C$ million) and the value for each share.
#[derive(Debug, Clone, PartialEq)]
pub struct Blocks {
    pub mine: f64,
    pub resources: f64,
    pub uranium_held: f64,
    pub other_assets: f64,
    pub net_debt: f64,
    pub corporate: f64,
    pub closure_minorities: f64,
    pub total: f64,
    pub per_share_cad: f64,
    pub per_share_usd: f64,
}

/// The years from the valuation date to the middle of each row; a row whose middle is before the date is not in the value.
pub fn row_times(p: &Plan, as_of: &str) -> R<Vec<f64>> {
    let (start, at) = (day(&p.valuation.construction_start)?, day(as_of)?);
    Ok((0..p.study.rows.len()).map(|i| (start - at) as f64 / 365.25 + i as f64 + 0.5).collect())
}

/// The discount rate: the real 10-year Treasury yield plus the beta times the equity risk premium.
pub fn discount(p: &Plan, d: &Dated) -> f64 {
    d.real_rate.1 + d.beta * p.valuation.erp
}

/// The blocks on one price path (the price of each row, US$/lb).
pub fn blocks(p: &Plan, d: &Dated, prices: &[f64]) -> Blocks {
    let f = p.update.as_ref().map(Factors::of).unwrap_or(Factors::STUDY);
    let fx_usd_per_cad = 1.0 / d.fx.1;
    let rate = discount(p, d);
    let times = row_times(p, &d.as_of).unwrap_or_default();
    let y = cash_flows(&p.study, f, prices, fx_usd_per_cad, true);
    let pv = |t: f64| 1.0 / (1.0 + rate).powf(t);
    let mine = p.valuation.permit_probability * y.iter().zip(&times).filter(|(_, t)| **t >= 0.0).map(|(x, t)| x.after_tax * pv(*t)).sum::<f64>();
    // corporate costs to the last year of production; after tax from the first year of production
    let first = p.study.rows.iter().position(|r| r[1] > 0.0).unwrap_or(0);
    let last = p.study.rows.iter().rposition(|r| r[1] > 0.0).unwrap_or(0);
    let corporate = (0..=last).filter(|i| times[*i] >= 0.0).map(|i| p.company.corporate_cost_year * if i >= first { 1.0 - p.study.income_tax } else { 1.0 } * pv(times[i])).sum::<f64>();
    let uranium_held = p.company.uranium_held_mlb * d.spot.1 * d.fx.1;
    let net_debt = p.company.debt_usd * d.fx.1 - p.company.cash - p.company.short_term_investments;
    let closure_minorities = p.company.closure_no_plan + p.company.minorities;
    let total = mine + p.valuation.resources_outside_plan + uranium_held + p.company.other_assets - net_debt - corporate - closure_minorities;
    let per_share_cad = total * 1e6 / p.company.shares;
    Blocks { mine, resources: p.valuation.resources_outside_plan, uranium_held, other_assets: p.company.other_assets, net_debt, corporate, closure_minorities, total, per_share_cad, per_share_usd: per_share_cad / d.fx.1 }
}

/// The value for each share (US$) on one flat price.
pub fn flat_value(p: &Plan, d: &Dated, price: f64) -> f64 {
    blocks(p, d, &vec![price; p.study.rows.len()]).per_share_usd
}

/// The flat price (US$/lb) at which the value for each share is `target` (US$); `None` if it is not between 1 and 1000.
pub fn needed_price(p: &Plan, d: &Dated, target: f64) -> Option<f64> {
    let (mut lo, mut hi) = (1.0, 1000.0);
    if flat_value(p, d, lo) > target || flat_value(p, d, hi) < target {
        return None;
    }
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        if flat_value(p, d, mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

/// The second reading of the needed price: the flat price at which the company's own after-tax value of the update
/// (`update.npv8`, linear between its printed prices) plus the other blocks at the spot gives `target` (US$ a share).
/// `None` outside the printed prices. It uses the rate, the date and the exchange rate of the company, not ours.
pub fn grid_price(p: &Plan, d: &Dated, target: f64) -> Option<f64> {
    let u = p.update.as_ref()?;
    let b = blocks(p, d, &vec![d.spot.1; p.study.rows.len()]);
    let need = (target * d.fx.1 * p.company.shares / 1e6 - (b.total - b.mine)) / 1000.0;
    let mut g = u.npv8.clone();
    g.sort_by(|a, b| a[0].total_cmp(&b[0]));
    g.windows(2).find(|w| w[0][1] <= need && need <= w[1][1]).map(|w| w[0][0] + (need - w[0][1]) / (w[1][1] - w[0][1]) * (w[1][0] - w[0][0]))
}

/// Driftless real price paths from the spot: P(t) = spot * exp(sigma W(t) - sigma^2 t / 2), at the time of each row
/// (a row before the date takes the spot). Returns P10, P50, P90 and the mean of the value for each share (US$).
pub fn path_values(p: &Plan, d: &Dated, n: usize, seed: u64) -> R<([f64; 3], f64)> {
    let times = row_times(p, &d.as_of)?;
    let sigma = p.valuation.volatility;
    let mut rng = super::nprandom::Pcg64::new(seed);
    let mut values = Vec::with_capacity(n);
    for _ in 0..n {
        let (mut w, mut t0) = (0.0_f64, 0.0_f64);
        let mut prices = Vec::with_capacity(times.len());
        for &t in &times {
            let t = t.max(0.0);
            w += (t - t0).sqrt() * rng.standard_normal();
            t0 = t;
            prices.push(d.spot.1 * (sigma * w - 0.5 * sigma * sigma * t).exp());
        }
        values.push(blocks(p, d, &prices).per_share_usd);
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let q = |x: f64| values[((x * (n - 1) as f64).round() as usize).min(n - 1)];
    Ok(([q(0.10), q(0.50), q(0.90)], values.iter().sum::<f64>() / n as f64))
}

/// Refuse a plan with data filed after the valuation date (point in time).
pub fn check_dates(p: &Plan, as_of: &str) -> R<()> {
    let at = day(as_of)?;
    let mut late = Vec::new();
    // the construction start is an event of the plan (a future date is permitted); its source is the filing of the balance
    for (what, date) in [("study", &p.study.filed), ("company balance", &p.company.filed)] {
        if day(date)? > at {
            late.push(format!("{what} {date}"));
        }
    }
    if let Some(u) = &p.update {
        if day(&u.filed)? > at {
            late.push(format!("update {}", u.filed));
        }
    }
    if late.is_empty() {
        Ok(())
    } else {
        e(format!("the plan has data after {as_of}: {} (point in time)", late.join(", ")))
    }
}

/// The last dated value on or before `as_of`.
fn last_on_or_before<'a, T>(rows: &'a [T], date_of: impl Fn(&T) -> &str, as_of: &str) -> Option<&'a T> {
    rows.iter().filter(|r| date_of(r) <= as_of).max_by(|a, b| date_of(a).cmp(date_of(b)))
}

/// The real 10-year Treasury yield of the last day on or before `as_of` (`rates/treasury_real_<year>.csv`).
pub fn real_10y(cache: &Path, as_of: &str) -> R<(String, f64)> {
    let at = day(as_of)?;
    let year: i32 = as_of[..4].parse().map_err(|_| DcfError(format!("bad date '{as_of}'")))?;
    let mut best: Option<(i64, f64)> = None;
    for y in [year - 1, year] {
        let Ok(text) = std::fs::read_to_string(cache.join("rates").join(format!("treasury_real_{y}.csv"))) else { continue };
        let curve = crate::rates::parse_treasury_csv(&text).map_err(DcfError)?;
        if let Some((d, v)) = curve.range(..=at).rev().find_map(|(d, t)| t.get("10Y").map(|v| (*d, *v))) {
            if best.is_none_or(|b| d > b.0) {
                best = Some((d, v));
            }
        }
    }
    best.map(|(d, v)| (crate::curve::iso(d), v)).ok_or_else(|| DcfError(format!("no real 10-year yield on or before {as_of} in {}", cache.join("rates").display())))
}

/// The dated inputs from the plan and the cache. The beta reads weekly returns of the stock (design, Table 2), not
/// its price level.
pub fn dated(p: &Plan, cache: &Path, as_of: &str) -> R<Dated> {
    let spot = last_on_or_before(&p.spot, |s| s.date.as_str(), as_of).ok_or_else(|| DcfError(format!("no spot price on or before {as_of}")))?;
    let fx = last_on_or_before(&p.fx, |s| s.date.as_str(), as_of).ok_or_else(|| DcfError(format!("no exchange rate on or before {as_of}")))?;
    let real_rate = real_10y(cache, as_of)?;
    let stock = super::auto::price_series(cache, &p.company.ticker).ok_or_else(|| DcfError(format!("{}: no price file in the cache (for the beta)", p.company.ticker)))?;
    let index = super::auto::index_from_cache(cache).ok_or_else(|| DcfError("no index series in the cache (for the beta)".into()))?;
    let weight = super::auto::Rules::default().beta_weight;
    let fit = super::auto::regression_beta(&stock, &index, as_of, 260, weight, "SPY").ok_or_else(|| DcfError(format!("{}: fewer than 104 weekly returns for the beta", p.company.ticker)))?;
    let beta_note = format!("{:.2} (raw {:.2}, {} weeks {} to {}, shrunk {:.2} raw + {:.2} one)", fit.adjusted, fit.raw, fit.weeks, fit.first, fit.last, weight, 1.0 - weight);
    Ok(Dated { as_of: as_of.to_string(), spot: (spot.date.clone(), spot.usd), fx: (fx.date.clone(), fx.cad_per_usd), real_rate, beta: fit.adjusted, beta_note })
}

pub fn load_plan(path: &Path) -> R<Plan> {
    let text = std::fs::read_to_string(path).map_err(|x| DcfError(format!("{}: {x}", path.display())))?;
    let p: Plan = toml::from_str(&text).map_err(|x| DcfError(format!("{}: {x}", path.display())))?;
    if p.study.rows.is_empty() || p.company.shares <= 0.0 {
        return e(format!("{}: no rows or no shares", path.display()));
    }
    Ok(p)
}

/// The replication lines (test T1): the study on its own price, rate and tax; the update at each of its prices.
pub fn replication(p: &Plan) -> Vec<String> {
    let s = &p.study;
    let (a, b) = report_values(s, Factors::STUDY, s.price_usd, s.fx_usd_per_cad, s.discount_real, true);
    let (a0, _) = report_values(s, Factors::STUDY, s.price_usd, s.fx_usd_per_cad, s.discount_real, false);
    let pct = |x: f64, y: f64| 100.0 * (x / y - 1.0);
    let mut out = vec![
        format!("Study, after tax: {a:.1} against {:.1} ({:+.2}%); pre-tax: {b:.1} against {:.1} ({:+.2}%)", s.npv_after_tax, pct(a, s.npv_after_tax), s.npv_pre_tax, pct(b, s.npv_pre_tax)),
        format!("Study, after tax without the pools of spending before the study: {a0:.1} ({:+.2}%). T1 passes with the two pools fitted to the printed year-1 rows of the study (not to the price)", pct(a0, s.npv_after_tax)),
    ];
    if let Some(u) = &p.update {
        for [price, npv] in &u.npv8 {
            let (v, _) = report_values(s, Factors::of(u), *price, u.fx_usd_per_cad, 0.08, true);
            out.push(format!("Update at US${price:.0}: {:.2} against {npv:.2} C$ billion ({:+.1}%)", v / 1000.0, pct(v / 1000.0, *npv)));
        }
    }
    out
}

const USAGE: &str = "usage: fa dcf miner --plan FILE --as-of YYYY-MM-DD --spot DATE=USD_PER_LB --fx DATE=CAD_PER_USD [--cache DIR] [--paths N] [--seed S] [--out FILE]";

/// `DATE=VALUE` -> (date, value). The date is checked; the value is positive.
pub fn dated_value(text: &str) -> R<(String, f64)> {
    let (d, v) = text.split_once('=').ok_or_else(|| DcfError(format!("'{text}': need DATE=VALUE")))?;
    day(d)?;
    let v: f64 = v.parse().map_err(|_| DcfError(format!("'{text}': the value is not a number")))?;
    if !(v.is_finite() && v > 0.0) {
        return e(format!("'{text}': the value must be above 0"));
    }
    Ok((d.to_string(), v))
}

pub fn command(repo: &Path, args: &[String]) -> u8 {
    match run(repo, args) {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(x) => {
            eprintln!("fa: {x}\n{USAGE}");
            1
        }
    }
}

fn run(repo: &Path, args: &[String]) -> R<String> {
    let (mut plan, mut as_of, mut cache, mut paths, mut seed, mut out) = (None, None, repo.join("data").join("raw"), 10_000usize, 7u64, None);
    let (mut spots, mut fxs) = (Vec::new(), Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| DcfError(format!("{a} needs a value")));
        match a.as_str() {
            "--plan" => plan = Some(val()?),
            "--as-of" => as_of = Some(val()?),
            "--cache" => cache = val()?.into(),
            "--paths" => paths = val()?.parse().map_err(|_| DcfError("--paths needs a number".into()))?,
            "--seed" => seed = val()?.parse().map_err(|_| DcfError("--seed needs a number".into()))?,
            "--out" => out = Some(val()?),
            "--spot" => spots.push(dated_value(&val()?)?),
            "--fx" => fxs.push(dated_value(&val()?)?),
            other => return e(format!("unknown option {other}")),
        }
    }
    let (Some(plan), Some(as_of)) = (plan, as_of) else { return e("--plan and --as-of are necessary") };
    let mut p = load_plan(Path::new(&plan))?;
    // the dated values of outside sources come from the command line, not from a stored copy
    p.spot.extend(spots.into_iter().map(|(date, usd)| Spot { date, usd }));
    p.fx.extend(fxs.into_iter().map(|(date, cad_per_usd)| Fx { date, cad_per_usd }));
    check_dates(&p, &as_of)?;
    let d = dated(&p, &cache, &as_of)?;
    let text = page(&p, &d, &cache, paths.max(100), seed)?;
    if let Some(o) = out {
        std::fs::write(&o, &text).map_err(|x| DcfError(format!("{o}: {x}")))?;
    }
    Ok(text)
}

/// The text page of one valuation.
pub fn page(p: &Plan, d: &Dated, cache: &Path, n: usize, seed: u64) -> R<String> {
    use std::fmt::Write;
    let mut s = String::new();
    let c = &p.company;
    let b = blocks(p, d, &vec![d.spot.1; p.study.rows.len()]);
    let ([p10, p50, p90], mean) = path_values(p, d, n, seed)?;
    let _ = writeln!(s, "{} ({}): miner value model on {} (a screen of the plan, not a reviewed valuation)", c.name, c.ticker, d.as_of);
    let _ = writeln!(s, "Plan: {}{}", p.study.name, p.update.as_ref().map(|u| format!("; costs of {}", u.name)).unwrap_or_default());
    let _ = writeln!(s, "Spot US${:.2}/lb ({}); US$1 = C${:.4} ({}); real 10Y {:.2}% ({}); beta {}; rate {:.2}% real", d.spot.1, d.spot.0, d.fx.1, d.fx.0, 100.0 * d.real_rate.1, d.real_rate.0, d.beta_note, 100.0 * discount(p, d));
    let _ = writeln!(s, "\nBlocks at the spot, flat (C$ million, the part of each in the total):");
    // each line is its signed part of the total
    let rows = [
        ("Mine with a plan (after tax)", b.mine),
        ("Resources outside the plan", b.resources),
        ("Uranium held, at the spot", b.uranium_held),
        ("Other assets", b.other_assets),
        ("Net cash (cash less debt)", -b.net_debt),
        ("Corporate costs (after tax from production)", -b.corporate),
        ("Closure without a plan, minorities", -b.closure_minorities),
    ];
    for (name, v) in rows {
        let _ = writeln!(s, "  {name:<48} {v:>+10.1}");
    }
    let _ = writeln!(s, "  {:<48} {:>10.1}", "= Total", b.total);
    let _ = writeln!(s, "  Value for each share: C${:.2} = US${:.2} ({:.0} shares)", b.per_share_cad, b.per_share_usd, c.shares);
    let _ = writeln!(s, "\nPaths ({n}, seed {seed}, volatility {:.2} a year, no drift from the spot): US$ a share P10 {p10:.2} / P50 {p50:.2} / P90 {p90:.2}; mean {mean:.2}", p.valuation.volatility);
    // the close is read only here, for the needed price (a measurement)
    let close = super::auto::price_series(cache, &c.ticker).and_then(|v| super::auto::close_on_or_before(&v, &d.as_of));
    match close {
        Some((day, px)) => match needed_price(p, d, px) {
            Some(u) => {
                let _ = writeln!(s, "\nThe stock price needs a flat uranium price of US${u:.1}/lb (close US${px:.2} of {day}; spot US${:.2}). A measurement, not an input.", d.spot.1);
                if let Some(g) = grid_price(p, d, px) {
                    let _ = writeln!(s, "Second reading, on the company's own after-tax values of the update (8%, its own date and exchange rate): US${g:.1}/lb.");
                }
            }
            None => {
                let _ = writeln!(s, "\nThe close US${px:.2} of {day} needs a flat price outside US$1 to US$1000.");
            }
        },
        None => {
            let _ = writeln!(s, "\nNo close on or before {} (no needed price).", d.as_of);
        }
    }
    let _ = writeln!(s, "Value at a flat price (US$ a share): {}", [40.0, 60.0, 80.0, 100.0, 120.0].iter().map(|x| format!("{x:.0}: {:.2}", flat_value(p, d, *x))).collect::<Vec<_>>().join(", "));
    let _ = writeln!(s, "\nReplication (test T1):");
    for line in replication(p) {
        let _ = writeln!(s, "  {line}");
    }
    Ok(s)
}
