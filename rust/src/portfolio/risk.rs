//! The risk outputs of a portfolio run (part 2 of the backtest environment): drawdown, exposure, concentration, tail
//! returns, stress windows, capital need, trade count, turnover, and the deflated Sharpe ratio. All figures come from the
//! daily value series and the holdings of one `Report`. The daily returns start at the second day (the move from the start
//! value 1 to the first value is the entry cost, not a return), as in `perf`.

use super::Report;
use serde_json::{json, Value};

/// The stress windows: name, first day, last day (ISO dates).
pub const STRESS: [(&str, &str, &str); 4] = [("2008-10", "2008-10-01", "2008-10-31"), ("2020-03", "2020-03-01", "2020-03-31"), ("2022", "2022-01-01", "2022-12-31"), ("2026-11", "2026-11-01", "2026-11-30")];

/// The fewest trading days of a stress window that a run must have for the window to count as covered.
const STRESS_MIN_DAYS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct Drawdown {
    pub depth: f64,
    pub peak: i64,
    pub trough: i64,
    /// The first day on or after the trough with a value at or above the peak (None: not recovered by the end of the run).
    pub recovery: Option<i64>,
    /// Calendar days from the peak to the trough.
    pub days_to_trough: i64,
    /// Calendar days from the peak to the recovery, or to the last day of the run if it did not recover.
    pub days_underwater: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Risk {
    pub drawdown: Drawdown,
    pub exposure_mean: f64,
    pub exposure_min: f64,
    pub exposure_max: f64,
    /// The largest value held in positions, in units of the start value (it includes the gains).
    pub gross_peak: f64,
    pub gross_mean: f64,
    /// Over the rebalances with a position: the largest single weight (mean and max), the share of the 10 largest weights
    /// (mean) and the effective number of names 1 / sum of w^2 of the weights rescaled to 1 (mean and min).
    pub largest_mean: f64,
    pub largest_max: f64,
    pub top10_mean: f64,
    pub eff_n_mean: f64,
    pub eff_n_min: f64,
    pub worst_day: f64,
    pub worst_day_date: i64,
    pub worst_5d: f64,
    /// The last day of the worst 5-day window.
    pub worst_5d_end: i64,
    pub cvar95: f64,
    pub cvar99: f64,
    /// Name, and the return in the window (None: not in the run) with the last day used.
    pub stress: Vec<(String, Option<(f64, i64)>)>,
    pub trades: usize,
    pub turnover_per_year: f64,
    pub n_returns: usize,
}

/// The daily returns of a value series (the first value has none).
pub fn daily_returns(nav: &[f64]) -> Vec<f64> {
    nav.windows(2).map(|w| w[1] / w[0] - 1.0).collect()
}

/// The maximum drawdown of a value series with its dates. The start value 1 (before the first day) is a peak that is dated
/// on the first day.
pub fn drawdown(nav: &[f64], days: &[i64]) -> Option<Drawdown> {
    if nav.is_empty() || nav.len() != days.len() {
        return None;
    }
    let (mut peak_v, mut peak_d) = (1.0f64, days[0]);
    let (mut depth, mut dd_peak, mut dd_trough) = (0.0f64, days[0], days[0]);
    let mut dd_peak_v = 1.0f64;
    for (v, d) in nav.iter().zip(days) {
        if *v > peak_v {
            peak_v = *v;
            peak_d = *d;
        }
        let x = v / peak_v - 1.0;
        if x < depth {
            depth = x;
            dd_peak = peak_d;
            dd_trough = *d;
            dd_peak_v = peak_v;
        }
    }
    let recovery = nav.iter().zip(days).find(|(v, d)| **d > dd_trough && **v >= dd_peak_v).map(|(_, d)| *d);
    let end = recovery.unwrap_or(days[days.len() - 1]);
    Some(Drawdown { depth, peak: dd_peak, trough: dd_trough, recovery, days_to_trough: dd_trough - dd_peak, days_underwater: end - dd_peak })
}

/// The mean of the worst `ceil(n * (1 - level))` returns (the expected shortfall, historical, a negative number for a loss).
pub fn cvar(rets: &[f64], level: f64) -> f64 {
    if rets.is_empty() {
        return f64::NAN;
    }
    let mut s = rets.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let k = (((s.len() as f64) * (1.0 - level)) - 1e-9).ceil().max(1.0) as usize;
    s[..k.min(s.len())].iter().sum::<f64>() / k.min(s.len()) as f64
}

/// The worst compound return over 5 consecutive daily returns: (return, index of the last return).
pub fn worst_5(rets: &[f64]) -> Option<(f64, usize)> {
    (4..rets.len()).map(|i| (rets[i - 4..=i].iter().map(|r| 1.0 + r).product::<f64>() - 1.0, i)).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The return of a value series in a stress window: from the last value before the window (the first value of the run if it
/// has none before: then the run starts inside the window and the window is not covered) to the last value in the window. None
/// if the run has fewer than `STRESS_MIN_DAYS` days in the window or no value before it.
pub fn stress_return(nav: &[f64], days: &[i64], from: i64, to: i64) -> Option<(f64, i64)> {
    let inside: Vec<usize> = (0..days.len()).filter(|&i| days[i] >= from && days[i] <= to).collect();
    if inside.len() < STRESS_MIN_DAYS {
        return None;
    }
    let before = (0..days.len()).rev().find(|&i| days[i] < from)?;
    let last = *inside.last()?;
    Some((nav[last] / nav[before] - 1.0, days[last]))
}

/// The concentration of one set of weights: (largest weight, share of the 10 largest, effective number of names). The weights are
/// rescaled to sum to 1 for the last two, so cash does not change them. None for an empty or all-zero set.
pub fn concentration(w: &[(String, f64)]) -> Option<(f64, f64, f64)> {
    let mut x: Vec<f64> = w.iter().map(|p| p.1).filter(|v| *v > 0.0).collect();
    let sum: f64 = x.iter().sum();
    if x.is_empty() || sum <= 0.0 {
        return None;
    }
    x.sort_by(|a, b| b.total_cmp(a));
    let top10 = x.iter().take(10).sum::<f64>() / sum;
    let hhi: f64 = x.iter().map(|v| (v / sum).powi(2)).sum();
    Some((x[0], top10, 1.0 / hhi))
}

pub fn risk(r: &Report) -> Option<Risk> {
    let rets = daily_returns(&r.nav);
    let (wd, wdi) = rets.iter().enumerate().map(|(i, x)| (*x, i + 1)).min_by(|a, b| a.0.total_cmp(&b.0))?;
    let (w5, w5i) = worst_5(&rets).map_or((f64::NAN, 0), |(x, i)| (x, i + 1));
    let drawdown = drawdown(&r.nav, &r.dates)?;
    let exposure: Vec<f64> = r.invested.iter().zip(&r.nav).map(|(i, n)| if *n > 0.0 { i / n } else { 0.0 }).collect();
    let n = exposure.len().max(1) as f64;
    let conc: Vec<(f64, f64, f64)> = r.holdings.iter().filter_map(|(_, w)| concentration(w)).collect();
    let c = conc.len().max(1) as f64;
    let years = r.years();
    Some(Risk {
        drawdown,
        exposure_mean: exposure.iter().sum::<f64>() / n,
        exposure_min: exposure.iter().copied().fold(f64::INFINITY, f64::min),
        exposure_max: exposure.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        gross_peak: r.invested.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        gross_mean: r.invested.iter().sum::<f64>() / n,
        largest_mean: conc.iter().map(|x| x.0).sum::<f64>() / c,
        largest_max: conc.iter().map(|x| x.0).fold(f64::NEG_INFINITY, f64::max),
        top10_mean: conc.iter().map(|x| x.1).sum::<f64>() / c,
        eff_n_mean: conc.iter().map(|x| x.2).sum::<f64>() / c,
        eff_n_min: conc.iter().map(|x| x.2).fold(f64::INFINITY, f64::min),
        worst_day: wd,
        worst_day_date: r.dates[wdi],
        worst_5d: w5,
        worst_5d_end: r.dates[w5i],
        cvar95: cvar(&rets, 0.95),
        cvar99: cvar(&rets, 0.99),
        stress: STRESS
            .iter()
            .map(|(name, a, b)| {
                let (a, b) = (mapcheck::dates::parse(a).unwrap_or(0), mapcheck::dates::parse(b).unwrap_or(0));
                (name.to_string(), stress_return(&r.nav, &r.dates, a, b))
            })
            .collect(),
        trades: r.trades.len(),
        turnover_per_year: if years > 0.0 { r.turnover_total / years } else { f64::NAN },
        n_returns: rets.len(),
    })
}

fn pct(x: f64) -> String {
    format!("{:+.2}%", 100.0 * x)
}

/// The text lines of the risk outputs. `bench` is the SPY figure for the stress lines (the return of the same windows).
pub fn render(k: &Risk, bench: Option<&Risk>) -> String {
    let d = &k.drawdown;
    let day = mapcheck::dates::format;
    let mut t = String::from("RISK OUTPUTS (daily returns of the run; historical, no model)\n");
    let rec = d.recovery.map_or(format!("not recovered by {} (the length counts to the last day)", day(d.peak + d.days_underwater)), |x| format!("recovered {}", day(x)));
    t.push_str(&format!(
        "max drawdown {:.1}%: peak {}, trough {} ({} calendar days down), {rec}; {} calendar days from the peak\n",
        100.0 * d.depth,
        day(d.peak),
        day(d.trough),
        d.days_to_trough,
        d.days_underwater
    ));
    t.push_str(&format!(
        "exposure (value in positions / portfolio value): mean {:.1}%, min {:.1}%; gross notional (value in positions, units of the start value, gains included): mean {:.2}, peak {:.2}\n",
        100.0 * k.exposure_mean,
        100.0 * k.exposure_min,
        k.gross_mean,
        k.gross_peak
    ));
    t.push_str(&format!(
        "concentration at the rebalances: largest weight mean {:.1}% max {:.1}%; top 10 share mean {:.1}%; effective N mean {:.1} min {:.1}\n",
        100.0 * k.largest_mean,
        100.0 * k.largest_max,
        100.0 * k.top10_mean,
        k.eff_n_mean,
        k.eff_n_min
    ));
    t.push_str(&format!(
        "worst day {} ({}); worst 5 days {} (ending {}); CVaR 95 {} and CVaR 99 {} (mean of the worst 5% and 1% of {} daily returns)\n",
        pct(k.worst_day),
        day(k.worst_day_date),
        pct(k.worst_5d),
        day(k.worst_5d_end),
        pct(k.cvar95),
        pct(k.cvar99),
        k.n_returns
    ));
    t.push_str(&format!("gross notional peak {:.2}: the largest value held in positions, in units of the start value; it includes the gains, so it is the portfolio value at its best, not the capital that the run needs (long only, no leverage, no added money: the start capital of 1.00 funds the largest exposure of {:.0}%); trades {}, turnover {:.2} a year (one way)\n", k.gross_peak, 100.0 * k.exposure_max, k.trades, k.turnover_per_year));
    t.push_str("stress windows (return from the close before the window to the last close in it; \"not in the run\": fewer than 5 days in the window or no day before it):\n");
    for (i, (name, v)) in k.stress.iter().enumerate() {
        let b = bench.and_then(|b| b.stress.get(i)).and_then(|x| x.1);
        let s = v.map_or("not in the run".to_string(), |(x, last)| format!("{} (to {})", pct(x), day(last)));
        let bs = b.map_or("not in the run".to_string(), |(x, _)| pct(x));
        t.push_str(&format!("  {name}: {s}; SPY {bs}\n"));
    }
    t
}

pub fn json(k: &Risk) -> Value {
    let day = mapcheck::dates::format;
    let d = &k.drawdown;
    json!({
        "max_drawdown": d.depth, "drawdown_peak": day(d.peak), "drawdown_trough": day(d.trough),
        "drawdown_recovery": d.recovery.map(day), "drawdown_days_to_trough": d.days_to_trough, "drawdown_days_underwater": d.days_underwater,
        "exposure_mean": k.exposure_mean, "exposure_min": k.exposure_min, "exposure_max": k.exposure_max, "gross_notional_mean": k.gross_mean, "gross_notional_peak": k.gross_peak,
        "largest_weight_mean": k.largest_mean, "largest_weight_max": k.largest_max, "top10_share_mean": k.top10_mean,
        "effective_n_mean": k.eff_n_mean, "effective_n_min": k.eff_n_min,
        "worst_day": k.worst_day, "worst_day_date": day(k.worst_day_date), "worst_5_days": k.worst_5d, "worst_5_days_end": day(k.worst_5d_end),
        "cvar_95": k.cvar95, "cvar_99": k.cvar99, "n_daily_returns": k.n_returns,
        "stress": k.stress.iter().map(|(n, v)| (n.clone(), v.map_or(json!("not in the run"), |(x, last)| json!({ "return": x, "to": day(last) })))).collect::<serde_json::Map<_, _>>(),
        "trades": k.trades, "turnover_per_year": k.turnover_per_year,
    })
}

// ---- the deflated Sharpe ratio ----

/// The deflated Sharpe ratio of Bailey and Lopez de Prado (2014), from the daily returns of a run. The implementation is
/// `trading::stats::deflated_sharpe` (the one copy; the option bots use it too).
#[derive(Debug, Clone, PartialEq)]
pub struct Dsr {
    /// The Sharpe ratio of a day (mean over standard deviation, ddof 1; no risk-free rate) and the annual one (times sqrt 252).
    pub sharpe_daily: f64,
    pub sharpe_annual: f64,
    pub skew: f64,
    pub kurt: f64,
    pub n_obs: usize,
    pub n_trials: usize,
    /// The variance of the daily Sharpe ratios of the trials, and where it came from.
    pub sr_var: f64,
    pub sr_var_source: String,
    /// The Sharpe ratio that the best of `n_trials` trials gives by chance (daily).
    pub sr0_daily: f64,
    pub sr0_annual: f64,
    /// The probability that the true Sharpe ratio is above SR0.
    pub prob: f64,
}

/// `trial_srs`: the daily Sharpe ratios of the other runs of the family that have a logged result (this run is added). With fewer
/// than 2 values in all, the variance is that of the estimate of this Sharpe ratio: (1 - skew SR + (kurt - 1)/4 SR^2) / (T - 1).
pub fn dsr(rets: &[f64], n_trials: usize, trial_srs: &[f64]) -> Option<Dsr> {
    use crate::trading::stats::{deflated_sharpe, skew_kurt, std};
    if rets.len() < 3 {
        return None;
    }
    let sd = std(rets, 1);
    let sr = crate::trading::stats::mean(rets) / sd;
    if !sr.is_finite() {
        return None;
    }
    let (skew, kurt) = skew_kurt(rets);
    let t = rets.len();
    let mut all: Vec<f64> = trial_srs.iter().copied().filter(|x| x.is_finite()).collect();
    all.push(sr);
    let (sr_var, source) = if all.len() >= 2 {
        let m = all.iter().sum::<f64>() / all.len() as f64;
        (all.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (all.len() as f64 - 1.0), format!("variance of the daily Sharpe ratios of {} logged runs of the family, this run included", all.len()))
    } else {
        ((1.0 - skew * sr + (kurt - 1.0) / 4.0 * sr * sr) / (t as f64 - 1.0), "no other logged result: the variance of the estimate of this Sharpe ratio".to_string())
    };
    let (sr0, prob) = deflated_sharpe(sr, t, skew, kurt, n_trials.max(1), sr_var);
    let a = 252f64.sqrt();
    Some(Dsr { sharpe_daily: sr, sharpe_annual: sr * a, skew, kurt, n_obs: t, n_trials: n_trials.max(1), sr_var, sr_var_source: source, sr0_daily: sr0, sr0_annual: sr0 * a, prob })
}

/// `deflated`: the run belongs to a hypothesis family and the trials are its variant count. Otherwise the figure is the probabilistic
/// Sharpe ratio (one trial, SR0 = 0): it has its own heading, and it is never a control for the search.
pub fn render_dsr(d: &Dsr, trials_from: &str, deflated: bool) -> String {
    let head = if deflated { "deflated Sharpe ratio, DSR (Bailey and Lopez de Prado 2014)" } else { "PSR (exploratory, not deflated; not a control for the search; Bailey and Lopez de Prado 2014)" };
    let tail = if deflated { "A probability below 0.95 means the result can come from the search." } else { "This is not a DSR: there is no hypothesis family, so the number of trials is not known." };
    format!(
        "{head}: Sharpe {:.2} a year ({:.4} a day, {} days, skew {:.2}, kurtosis {:.2}); trials {} ({trials_from}); \
         SR0 (the best Sharpe of that many trials by chance) {:.2} a year; probability that the true Sharpe is above SR0: {:.3} [{}]. \
         {tail}\n",
        d.sharpe_annual, d.sharpe_daily, d.n_obs, d.skew, d.kurt, d.n_trials, d.sr0_annual, d.prob, d.sr_var_source
    )
}

pub fn dsr_json(d: &Dsr, deflated: bool) -> Value {
    json!({
        "kind": if deflated { "dsr" } else { "psr" },
        "sharpe_daily": d.sharpe_daily, "sharpe_annual": d.sharpe_annual, "skew": d.skew, "kurtosis": d.kurt, "n_obs": d.n_obs,
        "n_trials": d.n_trials, "sr_variance": d.sr_var, "sr_variance_source": d.sr_var_source,
        "sr0_daily": d.sr0_daily, "sr0_annual": d.sr0_annual, "probability": d.prob,
    })
}

/// The daily Sharpe ratio of an earlier run log: the field `deflated_sharpe.sharpe_daily` if the log has it, else the annual
/// return over the volatility of the 1x result (old logs) divided by sqrt 252 (an approximation: the annual return is geometric).
pub fn logged_sharpe(v: &Value) -> Option<f64> {
    if let Some(x) = v["results"]["deflated_sharpe"]["sharpe_daily"].as_f64() {
        return Some(x);
    }
    let (a, s) = (v["results"]["cost_1x"]["annual"].as_f64()?, v["results"]["cost_1x"]["volatility"].as_f64()?);
    (s > 0.0).then(|| a / s / 252f64.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    fn report(nav: Vec<f64>, invested: Vec<f64>) -> Report {
        let dates: Vec<i64> = (0..nav.len() as i64).map(|i| 100 + i).collect();
        let p = super::super::Perf { total: 0.0, annual: 0.0, vol: 0.0, max_drawdown: 0.0 };
        Report {
            strategy: "t".into(),
            bench: nav.clone(),
            dates,
            nav,
            rebalances: 1,
            turnover_total: 1.0,
            cost_total: 0.0,
            skipped: 0,
            stale_sales: 0,
            cash_days: 0,
            scored: vec![],
            targets: vec![],
            trades: vec![],
            invested,
            signals: vec![],
            holdings: vec![(100, vec![("A".into(), 0.5), ("B".into(), 0.3), ("C".into(), 0.2)])],
            fund: p,
            bench_perf: p,
        }
    }

    #[test]
    fn drawdown_depth_dates_and_length_with_and_without_a_recovery() {
        // values 1.1, 1.21, 0.968, 1.0, 1.3 on days 0..5: the peak 1.21 (day 1), the trough 0.968 (day 2, -20%), the recovery day 4.
        let nav = [1.1, 1.21, 0.968, 1.0, 1.3];
        let days = [0, 1, 2, 3, 4];
        let d = drawdown(&nav, &days).unwrap();
        near(d.depth, -0.2);
        assert_eq!((d.peak, d.trough, d.recovery, d.days_to_trough, d.days_underwater), (1, 2, Some(4), 1, 3));
        // the same without the last day: not recovered, the length counts to the last day (day 3)
        let d = drawdown(&nav[..4], &days[..4]).unwrap();
        assert_eq!((d.recovery, d.days_underwater), (None, 2));
        // a series that only falls: the start value 1 is the peak, dated on the first day
        let d = drawdown(&[0.9, 0.8], &[10, 12]).unwrap();
        near(d.depth, -0.2);
        assert_eq!((d.peak, d.trough, d.recovery, d.days_underwater), (10, 12, None, 2));
    }

    #[test]
    fn cvar_is_the_mean_of_the_worst_tail() {
        let r: Vec<f64> = (1..=100).map(|i| i as f64 / 100.0 - 0.5).collect(); // -0.49 .. 0.50
        near(cvar(&r, 0.95), (-0.49 - 0.48 - 0.47 - 0.46 - 0.45) / 5.0);
        near(cvar(&r, 0.99), -0.49);
        // 10 returns: the worst 5% is ceil(0.5) = 1 return
        near(cvar(&r[..10], 0.95), -0.49);
        assert!(cvar(&[], 0.95).is_nan());
    }

    #[test]
    fn worst_day_and_worst_five_days() {
        let nav = [1.0, 1.1, 0.99, 1.0, 1.0, 1.0, 1.0, 1.05];
        let rets = daily_returns(&nav);
        near(rets[1], 0.99 / 1.1 - 1.0);
        let (w5, i) = worst_5(&rets).unwrap();
        // returns: +10%, -10%, +1.0101%, 0, 0, 0, +5%; the windows of 5 end at index 4 (0.0%), 5 (-9.09%) and 6 (+6.06%)
        near(w5, 1.0 / 1.1 - 1.0);
        assert_eq!(i, 5);
    }

    #[test]
    fn concentration_of_three_names_and_of_cash() {
        let w = [("A".to_string(), 0.5), ("B".to_string(), 0.3), ("C".to_string(), 0.2)];
        let (largest, top10, eff) = concentration(&w).unwrap();
        near(largest, 0.5);
        near(top10, 1.0);
        near(eff, 1.0 / (0.25 + 0.09 + 0.04));
        // half cash: the weights sum to 0.5; the largest is the raw weight, the shares are rescaled
        let h = [("A".to_string(), 0.25), ("B".to_string(), 0.25)];
        let (largest, _, eff) = concentration(&h).unwrap();
        near(largest, 0.25);
        near(eff, 2.0);
        assert_eq!(concentration(&[]), None);
    }

    #[test]
    fn stress_windows_are_covered_only_with_a_day_before_and_five_days_inside() {
        let days: Vec<i64> = (0..30).collect();
        let nav: Vec<f64> = days.iter().map(|d| 1.0 + *d as f64 / 100.0).collect();
        // window days 10..=19: from day 9 (1.09) to day 19 (1.19)
        let (x, last) = stress_return(&nav, &days, 10, 19).unwrap();
        near(x, 1.19 / 1.09 - 1.0);
        assert_eq!(last, 19);
        // the run starts inside the window: no day before it
        assert_eq!(stress_return(&nav, &days, 0, 19), None);
        // only 3 days of the window in the run
        assert_eq!(stress_return(&nav, &days, 27, 40), None);
        // a window before the run
        assert_eq!(stress_return(&nav, &days, -50, -20), None);
    }

    #[test]
    fn the_risk_figures_of_a_small_series() {
        let nav = vec![1.0, 1.1, 0.99, 1.0, 1.0, 1.0, 1.0, 1.05];
        let invested = vec![1.0, 1.1, 0.495, 0.5, 0.5, 0.5, 0.5, 0.525];
        let k = risk(&report(nav, invested)).unwrap();
        near(k.worst_day, 0.99 / 1.1 - 1.0);
        assert_eq!(k.worst_day_date, 102);
        near(k.exposure_min, 0.5);
        near(k.exposure_mean, (1.0 + 1.0 + 0.5 * 6.0) / 8.0);
        near(k.gross_peak, 1.1);
        near(k.exposure_max, 1.0);
        near(k.largest_max, 0.5);
        near(k.eff_n_mean, 1.0 / 0.38);
        near(k.turnover_per_year, 1.0 / (7.0 / 365.25));
        assert!(k.stress.iter().all(|s| s.1.is_none()));
        assert_eq!(k.n_returns, 7);
        let text = render(&k, None);
        assert!(text.contains("2008-10: not in the run") && text.contains("max drawdown -10.0%"), "{text}");
        assert_eq!(json(&k)["stress"]["2022"], "not in the run");
    }

    #[test]
    fn the_deflated_sharpe_matches_a_value_by_hand() {
        // 4 returns 0.02, 0, 0.02, 0: mean 0.01, sample sd 0.01 sqrt(4/3), Sharpe sqrt(0.75) = 0.866025; skew 0, kurtosis 1.
        // One trial: SR0 = 0; the denominator is 1; DSR = Phi(0.866025 * sqrt(3)) = Phi(1.5) = 0.933193.
        let r = [0.02, 0.0, 0.02, 0.0];
        let d = dsr(&r, 1, &[]).unwrap();
        near(d.sharpe_daily, 0.75f64.sqrt());
        near(d.kurt, 1.0);
        assert_eq!(d.sr0_daily, 0.0);
        assert!((d.prob - 0.933_193).abs() < 1e-5, "{}", d.prob);
        // Ten trials, variance of the Sharpe ratios 0.25. By hand: SR0 = 0.5 (0.422784 * 1.281552 + 0.577216 * 1.7894) = 0.7873;
        // DSR = Phi((0.866025 - 0.7873) * 1.732051) = Phi(0.1363) = 0.5542.
        let (sr0, p) = crate::trading::stats::deflated_sharpe(0.75f64.sqrt(), 4, 0.0, 1.0, 10, 0.25);
        assert!((sr0 - 0.7873).abs() < 5e-4, "{sr0}");
        assert!((p - 0.5542).abs() < 5e-4, "{p}");
        // The wrapper: trial values SR +- 0.5 and SR itself have the sample variance 0.25.
        let (a, b) = (0.75f64.sqrt() + 0.5, 0.75f64.sqrt() - 0.5);
        let d = dsr(&r, 10, &[a, b]).unwrap();
        near(d.sr_var, 0.25);
        assert!((d.prob - 0.5542).abs() < 5e-4, "{}", d.prob);
        // a flat series has no Sharpe ratio
        assert_eq!(dsr(&[0.01, 0.01, 0.01], 5, &[]), None);
    }

    #[test]
    fn an_exploratory_value_has_the_psr_heading_and_only_a_family_run_has_the_dsr_heading() {
        let r = [0.02, 0.0, 0.02, 0.0];
        let d = dsr(&r, 1, &[]).unwrap();
        let psr = render_dsr(&d, "exploratory", false);
        assert!(psr.starts_with("PSR (exploratory, not deflated; not a control for the search") && !psr.contains("deflated Sharpe ratio, DSR"), "{psr}");
        assert_eq!(dsr_json(&d, false)["kind"], "psr");
        let ds = render_dsr(&d, "family", true);
        assert!(ds.starts_with("deflated Sharpe ratio, DSR") && !ds.contains("PSR"), "{ds}");
        assert_eq!(dsr_json(&d, true)["kind"], "dsr");
    }

    #[test]
    fn an_old_run_log_gives_its_sharpe_from_the_annual_return_and_the_volatility() {
        let old = json!({ "results": { "cost_1x": { "annual": 0.126, "volatility": 0.2 } } });
        near(logged_sharpe(&old).unwrap(), 0.63 / 252f64.sqrt());
        let new = json!({ "results": { "deflated_sharpe": { "sharpe_daily": 0.05 }, "cost_1x": { "annual": 0.1, "volatility": 0.2 } } });
        near(logged_sharpe(&new).unwrap(), 0.05);
        assert_eq!(logged_sharpe(&json!({ "status": "started" })), None);
    }
}
