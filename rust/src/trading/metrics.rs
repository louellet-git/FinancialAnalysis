//! Performance statistics with an in-sample / out-of-sample split.
//!
//! The split is chronological: by a fraction of the bars (default 0.7), or by a date (`--oos-from`, the same
//! date for each bot). A bot is TUNED on in-sample data only. The authors saw all bars, so the out-of-sample
//! columns are not a clean test (A-147). The Sharpe is net of the risk-free rate (the model rate of the bar).

use super::calendar::iso;
use super::engine::{BacktestResult, Trade};
use super::pricing::TRADING_DAYS;
use super::stats;

#[derive(Debug, Clone, Copy, Default)]
pub struct Stats {
    pub return_pct: f64,
    pub cagr_pct: f64,
    pub max_dd_pct: f64,
    /// Annualized Sharpe of the daily returns minus the daily risk-free rate (rate / 252).
    pub sharpe: f64,
    /// The same with no risk-free rate subtracted (the old column).
    pub sharpe_gross: f64,
    pub trades: usize,
    pub win_rate_pct: f64,
    pub profit_factor: f64,
    pub avg_pnl: f64,
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub strategy: &'static str,
    pub interval: &'static str,
    pub start: String,
    pub end: String,
    pub oos_start: String,
    pub all: Stats,
    pub is: Stats,
    pub oos: Stats,
    pub final_equity: f64,
    pub rejected: u32,
    pub pdt_blocks: u32,
}

/// `equity` with the UTC second and the annual rate of each bar.
/// Returns (return %, CAGR %, max drawdown %, Sharpe net of the risk-free rate, Sharpe gross).
fn equity_stats(equity: &[f64], utc: &[i64], date: &[i32], rate: &[f64]) -> (f64, f64, f64, f64, f64) {
    if equity.len() < 2 {
        return (0.0, 0.0, 0.0, 0.0, 0.0);
    }
    // Last equity of each day, then the daily returns (pandas `pct_change().dropna()`). The rate of a day is the
    // rate of its last bar.
    let mut daily: Vec<f64> = Vec::new();
    let mut daily_rate: Vec<f64> = Vec::new();
    for k in 0..equity.len() {
        if k + 1 == equity.len() || date[k] != date[k + 1] {
            daily.push(equity[k]);
            daily_rate.push(rate.get(k).copied().unwrap_or(0.0));
        }
    }
    let mut rets: Vec<f64> = Vec::new();
    let mut excess: Vec<f64> = Vec::new();
    for (k, w) in daily.windows(2).enumerate() {
        let r = w[1] / w[0] - 1.0;
        if !r.is_nan() {
            rets.push(r);
            excess.push(r - daily_rate[k + 1] / TRADING_DAYS);
        }
    }
    let first = equity[0];
    let last = equity[equity.len() - 1];
    let total = last / first - 1.0;
    let days = (utc[utc.len() - 1] - utc[0]).div_euclid(86_400) as f64;
    let years = (days / 365.25).max(1.0 / 365.25);
    let cagr = if last > 0.0 { (last / first).powf(1.0 / years) - 1.0 } else { -1.0 };
    let mut peak = f64::NEG_INFINITY;
    let mut dd = f64::INFINITY;
    for &e in equity {
        peak = peak.max(e);
        dd = dd.min(e / peak - 1.0);
    }
    // A flat equity curve (no trade) has no volatility: its Sharpe is 0, net or gross (the net one would be the
    // constant -rf over a rounding error).
    let flat = rets.len() < 2 || stats::std(&rets, 1) <= 1e-12;
    let sharpe_of = |x: &[f64]| {
        let sd = if x.len() > 1 { stats::std(x, 1) } else { f64::NAN };
        if !flat && sd > 0.0 { stats::mean(x) / sd * 252f64.sqrt() } else { 0.0 }
    };
    (100.0 * total, 100.0 * cagr, 100.0 * dd, sharpe_of(&excess), sharpe_of(&rets))
}

fn trade_stats(trades: &[&Trade]) -> (usize, f64, f64, f64) {
    if trades.is_empty() {
        return (0, 0.0, 0.0, 0.0);
    }
    let pnl: Vec<f64> = trades.iter().map(|t| t.pnl).collect();
    let wins = stats::sum(&pnl.iter().copied().filter(|&p| p > 0.0).collect::<Vec<_>>());
    let losses = -stats::sum(&pnl.iter().copied().filter(|&p| p < 0.0).collect::<Vec<_>>());
    let win_share = pnl.iter().filter(|&&p| p > 0.0).count() as f64 / pnl.len() as f64;
    let pf = if losses > 0.0 {
        wins / losses
    } else if wins > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };
    (trades.len(), 100.0 * win_share, pf, stats::mean(&pnl))
}

fn part(r: &BacktestResult, from: usize, to: usize, trades: &[&Trade]) -> Stats {
    let rate = if r.rate.len() >= to { &r.rate[from..to] } else { &[][..] };
    let (return_pct, cagr_pct, max_dd_pct, sharpe, sharpe_gross) = equity_stats(&r.equity[from..to], &r.utc[from..to], &r.date[from..to], rate);
    let (n, win_rate_pct, profit_factor, avg_pnl) = trade_stats(trades);
    Stats { return_pct, cagr_pct, max_dd_pct, sharpe, sharpe_gross, trades: n, win_rate_pct, profit_factor, avg_pnl }
}

/// Index of the first out-of-sample bar. At most the last bar, so a fraction of 1 cannot index past the end.
pub fn cut_index(n: usize, is_fraction: f64) -> usize {
    ((n as f64 * is_fraction) as usize).min(n.saturating_sub(1))
}

/// Where the out-of-sample part starts: a fraction of the bars, or the first bar on or after a date.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Split {
    Fraction(f64),
    Date(i32),
}

impl From<f64> for Split {
    fn from(f: f64) -> Split {
        Split::Fraction(f)
    }
}

impl Split {
    /// Index of the first out-of-sample bar. A date after the last bar gives the last bar.
    pub fn index(&self, r: &BacktestResult) -> usize {
        let n = r.equity.len();
        match *self {
            Split::Fraction(f) => cut_index(n, f),
            Split::Date(d) => r.date.partition_point(|&x| x < d).min(n.saturating_sub(1)),
        }
    }
}

pub fn summarize(r: &BacktestResult, interval: &'static str, split: impl Into<Split>) -> Summary {
    let split = split.into();
    let n = r.equity.len();
    let cut_pos = if n == 0 { None } else { Some(split.index(r)) };
    let cut_key = cut_pos.map(|p| r.date[p] as i64 * 1440 + r.minute[p] as i64);
    let all_trades: Vec<&Trade> = r.trades.iter().collect();
    let is_trades: Vec<&Trade> = r.trades.iter().filter(|t| cut_key.is_none_or(|c| t.entry_time.key() < c)).collect();
    let oos_trades: Vec<&Trade> = r.trades.iter().filter(|t| cut_key.is_some_and(|c| t.entry_time.key() >= c)).collect();
    let (is_to, oos_from) = match cut_pos {
        Some(p) => (p, p),
        None => (n, n),
    };
    Summary {
        strategy: r.strategy,
        interval,
        start: if n > 0 { iso(r.date[0]) } else { String::new() },
        end: if n > 0 { iso(r.date[n - 1]) } else { String::new() },
        oos_start: cut_pos.map_or(String::new(), |p| iso(r.date[p])),
        all: part(r, 0, n, &all_trades),
        is: part(r, 0, is_to, &is_trades),
        oos: part(r, oos_from, n, &oos_trades),
        final_equity: if n > 0 { r.equity[n - 1] } else { r.risk.starting_equity },
        rejected: r.rejections.iter().map(|(_, c)| c).sum(),
        pdt_blocks: r.pdt_blocks,
    }
}

/// Python `f"{x:,.0f}"`.
fn thousands(x: f64) -> String {
    let s = format!("{:.0}", x.abs());
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if x < 0.0 && s != "0" {
        out.insert(0, '-');
    }
    out
}

pub fn format_summary(r: &Summary) -> String {
    format!(
        "{}: {}→{}  final ${}\n  ALL  ret {:+.1}%  CAGR {:+.1}%  maxDD {:.1}%  Sharpe(net of rf) {:.2} (gross {:.2})  trades {}  win {:.0}%  PF {:.2}\n  OOS (from {})  ret {:+.1}%  maxDD {:.1}%  Sharpe(net of rf) {:.2} (gross {:.2})  trades {}  win {:.0}%  PF {:.2}\n  rejected entries {}  PDT-blocked exits {}",
        r.strategy, r.start, r.end, thousands(r.final_equity),
        r.all.return_pct, r.all.cagr_pct, r.all.max_dd_pct, r.all.sharpe, r.all.sharpe_gross, r.all.trades, r.all.win_rate_pct, r.all.profit_factor,
        r.oos_start, r.oos.return_pct, r.oos.max_dd_pct, r.oos.sharpe, r.oos.sharpe_gross, r.oos.trades, r.oos.win_rate_pct, r.oos.profit_factor,
        r.rejected, r.pdt_blocks
    )
}

/// The daily returns of the equity curve for the bars from the in-sample cut to the end (the
/// out-of-sample part of `summarize`), or of all bars when `oos` is false.
pub fn daily_returns(r: &BacktestResult, split: impl Into<Split>, oos: bool) -> Vec<f64> {
    let n = r.equity.len();
    let from = if oos && n > 0 { split.into().index(r) } else { 0 };
    let mut daily: Vec<f64> = Vec::new();
    for k in from..n {
        if k + 1 == n || r.date[k] != r.date[k + 1] {
            daily.push(r.equity[k]);
        }
    }
    daily.windows(2).map(|w| w[1] / w[0] - 1.0).filter(|x| !x.is_nan()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trading::engine::RiskConfig;

    fn result(equity: &[f64], pnls: &[(f64, i64)]) -> BacktestResult {
        use crate::trading::engine::Time;
        let n = equity.len();
        let trades = pnls
            .iter()
            .enumerate()
            .map(|(k, &(pnl, key))| Trade {
                id: k as u64,
                strategy: "t",
                symbol: "SPY",
                structure: "x",
                description: String::new(),
                tag: String::new(),
                units: 1,
                entry_time: Time { date: (key / 1440) as i32, minute: (key % 1440) as i32 },
                exit_time: Time { date: (key / 1440) as i32, minute: 0 },
                entry_net: 0.0,
                exit_net: 0.0,
                max_loss: 0.0,
                pnl,
                exit_reason: "x".into(),
            })
            .collect();
        BacktestResult {
            strategy: "t",
            equity: equity.to_vec(),
            date: (0..n as i32).map(|d| 20_000 + d).collect(),
            minute: vec![0; n],
            utc: (0..n as i64).map(|d| (20_000 + d) * 86_400).collect(),
            rate: vec![0.0; n],
            trades,
            open_positions: vec![],
            pending: vec![],
            rejections: vec![("too_risky_for_account", 2), ("max_total_risk", 1)],
            pdt_blocks: 4,
            risk: RiskConfig::default(),
        }
    }

    #[test]
    fn equity_and_trade_statistics() {
        // 11 daily bars, +10% then -10% ... checked by hand.
        let eq = [100.0, 110.0, 99.0, 99.0, 120.0, 120.0, 120.0, 120.0, 120.0, 120.0, 120.0];
        let r = result(&eq, &[(10.0, 20_000 * 1440), (-5.0, 20_001 * 1440), (15.0, 20_009 * 1440)]);
        let s = summarize(&r, "1d", 0.7);
        assert!((s.all.return_pct - 20.0).abs() < 1e-12);
        // Peak 110, trough 99: drawdown -10%.
        assert!((s.all.max_dd_pct + 10.0).abs() < 1e-12);
        assert_eq!(s.all.trades, 3);
        assert!((s.all.win_rate_pct - 200.0 / 3.0).abs() < 1e-12);
        assert!((s.all.profit_factor - 5.0).abs() < 1e-12); // 25 / 5
        assert!((s.all.avg_pnl - 20.0 / 3.0).abs() < 1e-12);
        // Years: 10 days -> max(10/365.25, 1/365.25); CAGR = 1.2^(365.25/10) - 1.
        assert!((s.all.cagr_pct - 100.0 * (1.2f64.powf(365.25 / 10.0) - 1.0)).abs() < 1e-6);
        // The split is at bar 7 (int(11 * 0.7)): the third trade (bar 9) is out-of-sample.
        assert_eq!(s.oos_start, iso(20_007));
        assert_eq!(s.is.trades, 2);
        assert_eq!(s.oos.trades, 1);
        assert_eq!(s.rejected, 3);
        assert_eq!(s.pdt_blocks, 4);
        // Sharpe of the daily returns [0.1, -0.1, 0, 0.2121.., 0, ...].
        let rets = [110.0 / 100.0 - 1.0, 99.0 / 110.0 - 1.0, 0.0, 120.0 / 99.0 - 1.0];
        let rets: Vec<f64> = rets.iter().copied().chain(std::iter::repeat_n(0.0, 6)).collect();
        let m = rets.iter().sum::<f64>() / 10.0;
        let sd = (rets.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / 9.0).sqrt();
        assert!((s.all.sharpe - m / sd * 252f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn sharpe_is_net_of_the_risk_free_rate_and_the_split_can_be_a_date() {
        let eq = [100.0, 101.0, 100.5, 102.0, 103.0, 102.5, 104.0, 105.0, 104.0, 106.0];
        let mut r = result(&eq, &[(1.0, 20_002 * 1440), (2.0, 20_008 * 1440)]);
        // A rate of 25.2% a year is 0.001 for each day: the net daily returns are the gross ones minus 0.001.
        r.rate = vec![0.252; eq.len()];
        let s = summarize(&r, "1d", 0.5);
        let gross: Vec<f64> = eq.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
        let net: Vec<f64> = gross.iter().map(|x| x - 0.001).collect();
        let sh = |x: &[f64]| {
            let m = x.iter().sum::<f64>() / x.len() as f64;
            let sd = (x.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (x.len() - 1) as f64).sqrt();
            m / sd * 252f64.sqrt()
        };
        assert!((s.all.sharpe - sh(&net)).abs() < 1e-9, "{} vs {}", s.all.sharpe, sh(&net));
        assert!((s.all.sharpe_gross - sh(&gross)).abs() < 1e-9);
        assert!(s.all.sharpe < s.all.sharpe_gross);
        // The split by a date: the first bar on or after the date; a date after the end gives the last bar.
        let by_date = summarize(&r, "1d", Split::Date(20_004));
        assert_eq!(by_date.oos_start, iso(20_004));
        assert_eq!(by_date.is.trades + by_date.oos.trades, 2);
        assert_eq!(by_date.oos.trades, 1);
        assert_eq!(summarize(&r, "1d", Split::Date(30_000)).oos_start, iso(20_009));
        assert_eq!(summarize(&r, "1d", Split::Date(1)).oos_start, iso(20_000));
        assert_eq!(daily_returns(&r, Split::Date(20_008), true).len(), 1);
    }

    #[test]
    fn empty_and_flat_inputs() {
        let s = summarize(&result(&[], &[]), "1d", 0.7);
        assert_eq!(s.final_equity, 2000.0);
        assert_eq!(s.all.trades, 0);
        let flat = summarize(&result(&[100.0; 5], &[]), "1d", 0.7);
        assert_eq!(flat.all.sharpe, 0.0);
        let mut f2 = result(&[100.0; 5], &[]);
        f2.rate = vec![0.04; 5];
        assert_eq!(summarize(&f2, "1d", 0.7).all.sharpe, 0.0, "a flat curve has Sharpe 0 even with a risk-free rate");
        assert_eq!(flat.all.return_pct, 0.0);
    }

    #[test]
    fn a_fraction_of_one_does_not_index_past_the_end() {
        assert_eq!(cut_index(10, 0.7), 7);
        assert_eq!(cut_index(10, 1.0), 9);
        assert_eq!(cut_index(0, 0.7), 0);
        let s = summarize(&result(&[100.0, 101.0, 102.0], &[]), "1d", 1.0);
        assert_eq!(s.oos_start, s.end);
        assert_eq!(daily_returns(&result(&[100.0, 101.0, 102.0], &[]), 1.0, true).len(), 0);
    }

    #[test]
    fn number_format_like_python() {
        assert_eq!(thousands(1_234_567.4), "1,234,567");
        assert_eq!(thousands(999.5), "1,000");
        assert_eq!(thousands(-1500.0), "-1,500");
        assert_eq!(thousands(0.2), "0");
    }
}
