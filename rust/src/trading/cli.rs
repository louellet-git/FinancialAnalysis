//! The command `fa trade backtest`.

use super::algo::report_form::{self, finite, Code, Kind, Line, LinePrices, Prices, ReportForm, Verdict, VerdictResult};
use super::bots;
use super::calendar::{iso, parse_iso};
use super::grids;
use super::data::{load_market, MarketData, Store};
use super::engine::{run, BacktestResult, RiskConfig};
use super::metrics::{cut_index, format_summary, summarize, Split, Summary};
use super::stats;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

pub const USAGE: &str = "\
fa trade backtest - backtest the SPY/QQQ option bots on the cached market data

USAGE:
  fa trade backtest [--bot ID]... [--max-risk DOLLARS] [--risk FRACTION] [--equity DOLLARS]
                    [--commission DOLLARS] [--start D] [--end D] [--is-fraction F | --oos-from D]
                    [--spread-mult X] [--skew-mult X] [--atm-mult X] [--mid-fill] [--trials N] [--sr-var V]
                    [--include-templates] [--out FILE] [--trades-dir DIR] [--report-out FILE] [-v]
  fa trade backtest --bot ID --cut-scan [--step DAYS] [--span DAYS]
  fa trade backtest --bot ID --price-grid

  --bot ID          run this bot only (repeat the option for more bots; default: all bots)
  --max-risk N      the maximum loss of one trade is N dollars (for example 250); it replaces --risk
  --risk F          the maximum loss of one trade as a fraction of equity (default 0.03)
  --equity N        the starting equity (default 2000)
  --commission N    dollars for each contract (default 0.65)
  --start, --end    first and last date of the data, YYYY-MM-DD
  --is-fraction F   the first part of the bars that is in-sample (default 0.7)
  --oos-from D      the out-of-sample part starts at the first bar on or after D, the same date for each bot (replaces
                    --is-fraction; not for --cut-scan and --price-grid). The authors of the bots saw all bars: a date
                    chosen after the results is not a clean test either (A-147)
  --spread-mult X  multiply the model half-spread by X (default 1)
  --skew-mult X    multiply the model skew slope and curve by X (default 1)
  --atm-mult X     a further multiplier of the ATM volatility, on top of the scale of the symbol (SPY 0.95, QQQ 1.03; default 1; A-140)
  --mid-fill       fill at the mid price (no spread): a better price, a reference only
  --trials N       print the out-of-sample t of the trade P&L and the deflated Sharpe ratio for N trials
  --sr-var V       variance of the daily Sharpe ratios of the trials (default 1/T, a proxy: the
                   sampling variance of one Sharpe ratio under no edge; the true V of the
                   trials is not known, and a low V makes the DSR too high)
  --out FILE        write the leaderboard as a CSV file (only if all bots run)
  --trades-dir DIR  write the trades and the equity curve of each bot as CSV files
  -v                print the last trades of each bot
  --report-out FILE write the report form of the run (schema 1, JSON; trading/runs/README.md). It needs one --bot; not
                    for --cut-scan and --price-grid. A file that exists is not replaced. The verdict is none and the
                    hypothesis is null: a run makes neither. With --trials N the form holds the deflated Sharpe ratio.
  --cut-scan        one bot: the OOS Sharpe and the t of the trade P&L at each cut (the in-sample fraction
                    moves the cut by --step days, up to --span days each way; defaults 7 and 42). Prints the
                    first bar date of the data and the default cut. Only this table is printed.
  --price-grid      one bot: the baseline and the price knobs of A-154 (spread x2, skew x1.5 and x0.5, mid
                    fill), one row each, with the change against the baseline and the mean P&L of a trade
                    that gives t = 2. The price options above are ignored for the grid. Only this table is printed.

The data are the CSV files in $TRADING_DATA_DIR, else in data/raw/trading/ of the repository.
They are stored files (no download since 2026-12-23). All option prices are model prices.";

#[derive(Debug, Default)]
struct Args {
    bots: Vec<String>,
    max_risk: Option<f64>,
    risk: Option<f64>,
    equity: Option<f64>,
    commission: Option<f64>,
    start: Option<String>,
    end: Option<String>,
    is_fraction: Option<f64>,
    oos_from: Option<String>,
    spread_mult: Option<f64>,
    skew_mult: Option<f64>,
    atm_mult: Option<f64>,
    mid_fill: bool,
    trials: Option<usize>,
    sr_var: Option<f64>,
    include_templates: bool,
    out: Option<PathBuf>,
    trades_dir: Option<PathBuf>,
    report_out: Option<PathBuf>,
    verbose: bool,
    cut_scan: bool,
    price_grid: bool,
    step: Option<f64>,
    span: Option<f64>,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = args.iter();
    let num = |name: &str, v: Option<&String>| -> Result<f64, String> {
        let v = v.ok_or_else(|| format!("{name} needs a value"))?;
        v.parse::<f64>().map_err(|_| format!("bad number for {name}: '{v}'"))
    };
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--bot" => a.bots.push(it.next().ok_or("--bot needs a bot name")?.clone()),
            "--max-risk" => a.max_risk = Some(num(arg, it.next())?),
            "--risk" => a.risk = Some(num(arg, it.next())?),
            "--equity" => a.equity = Some(num(arg, it.next())?),
            "--commission" => a.commission = Some(num(arg, it.next())?),
            "--is-fraction" => a.is_fraction = Some(num(arg, it.next())?),
            "--oos-from" => a.oos_from = Some(it.next().ok_or("--oos-from needs a date")?.clone()),
            "--spread-mult" => a.spread_mult = Some(num(arg, it.next())?),
            "--skew-mult" => a.skew_mult = Some(num(arg, it.next())?),
            "--atm-mult" => a.atm_mult = Some(num(arg, it.next())?),
            "--mid-fill" => a.mid_fill = true,
            "--trials" => a.trials = Some(num(arg, it.next())? as usize),
            "--sr-var" => a.sr_var = Some(num(arg, it.next())?),
            "--start" => a.start = Some(it.next().ok_or("--start needs a date")?.clone()),
            "--end" => a.end = Some(it.next().ok_or("--end needs a date")?.clone()),
            "--out" => a.out = Some(PathBuf::from(it.next().ok_or("--out needs a file")?)),
            "--trades-dir" => a.trades_dir = Some(PathBuf::from(it.next().ok_or("--trades-dir needs a directory")?)),
            "--report-out" => a.report_out = Some(PathBuf::from(it.next().ok_or("--report-out needs a file")?)),
            "--cut-scan" => a.cut_scan = true,
            "--price-grid" => a.price_grid = true,
            "--step" => a.step = Some(num(arg, it.next())?),
            "--span" => a.span = Some(num(arg, it.next())?),
            "--include-templates" => a.include_templates = true,
            "-v" | "--verbose" => a.verbose = true,
            other => return Err(format!("unknown option '{other}'")),
        }
    }
    Ok(a)
}

fn parse_date(name: &str, v: &Option<String>) -> Result<Option<i32>, String> {
    match v {
        None => Ok(None),
        Some(s) => parse_iso(s).map(Some).ok_or_else(|| format!("bad date for {name}: '{s}' (use YYYY-MM-DD)")),
    }
}

struct Done {
    summary: Summary,
    result: BacktestResult,
    secs: f64,
}

fn market_key(symbols: &[&str], interval: &str, start: Option<&str>) -> String {
    format!("{}|{}|{}", symbols.join(","), interval, start.unwrap_or(""))
}

/// The append-only log of the runs of `fa trade backtest` (the variant count), under the processed data of the repository.
pub const RUN_LOG: &str = "data/processed/trade_backtest_runs.jsonl";

/// The fixed label of every backtest result and run-log line (Q1 gate, condition 1): the ATM scale of A-140 is a fit
/// on 2024 to 2026 bar closes and prices every older trade.
pub const PRICE_LABEL: &str = "model prices; ATM scale fitted on 2024-2026 bar closes, extrapolated before 2024";

/// The report form of one bot: a copy of the numbers of the run. The prices of an option backtest are model prices; the
/// run makes no verdict and has no hypothesis. `bars`: the points of the equity curve (below 2 the run has no figure).
/// `trials` and `dsr` are the ones of `--trials` (the deflated Sharpe ratio of the out-of-sample days).
fn bot_form(s: &Summary, bars: usize, trials: Option<usize>, dsr: Option<f64>, code: Code, store_commit: Option<String>) -> ReportForm {
    let num = |x: f64| finite(x).filter(|_| bars >= 2);
    ReportForm {
        schema: report_form::SCHEMA,
        kind: Kind::OptionBot,
        strategy: s.strategy.to_string(),
        hypothesis: None,
        prices: Prices::Model,
        start: s.start.clone(),
        end: s.end.clone(),
        oos_start: Some(s.oos_start.clone()).filter(|d| !d.is_empty()),
        lines: vec![Line { name: s.strategy.to_string(), prices: LinePrices::Model, total_pct: num(s.all.return_pct), annual_pct: num(s.all.cagr_pct), max_dd_pct: num(s.all.max_dd_pct), sharpe: num(s.all.sharpe) }],
        excess_pct_yr: None,
        trades: Some(s.all.trades as u64),
        trials: trials.map(|n| n as u64),
        dsr: dsr.and_then(finite),
        psr: None,
        code,
        store_commit,
        verdict: Verdict { result: VerdictResult::NoVerdict, reason: "the run makes no verdict; the option prices are model prices".into() },
        insurance: None,
        worst_month: None,
        windows: Vec::new(),
        price_gap: None,
    }
}

/// Run the command on the cache of the repository. Returns the exit code. Each run is appended to `RUN_LOG`.
pub fn backtest(repo: &Path, args: &[String]) -> Result<i32, String> {
    run_logged(&Store::from_env(repo), args, Some(&repo.join(RUN_LOG)), Some(repo))
}

/// Run the command on a data cache, with no run log (the tests). Returns the exit code.
pub fn run_command(store: &Store, args: &[String]) -> Result<i32, String> {
    run_logged(store, args, None, None)
}

/// The text of one configuration of one bot. Two runs with the same text are the same variant. The time and the
/// output options are not in it.
fn variant_key(bot: &str, a: &Args, risk: &RiskConfig) -> String {
    let f = |x: Option<f64>| x.map_or("-".to_string(), |v| v.to_string());
    format!(
        "{bot}|start={}|end={}|is={}|oos_from={}|equity={}|risk={}|commission={}|max_risk={}|spread={}|skew={}|atm={}|mid={}",
        a.start.as_deref().unwrap_or("-"),
        a.end.as_deref().unwrap_or("-"),
        f(a.is_fraction),
        a.oos_from.as_deref().unwrap_or("-"),
        risk.starting_equity,
        risk.risk_per_trade,
        risk.commission_per_contract,
        f(a.max_risk),
        f(a.spread_mult),
        f(a.skew_mult),
        super::pricing::atm_mult(),
        a.mid_fill
    )
}

/// Append one line to the run log and return (variants in this run, new variants, distinct variants in the log).
fn log_run(path: &Path, kind: &str, keys: &[String], args: &[String]) -> Result<(usize, usize, usize), String> {
    use std::io::Write;
    let old: std::collections::BTreeSet<String> = std::fs::read_to_string(path)
        .map(|t| {
            t.lines()
                .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
                .flat_map(|v| v["variants"].as_array().cloned().unwrap_or_default())
                .filter_map(|k| k.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    let now = crate::market::alpaca::now_utc();
    let line = serde_json::json!({ "utc": super::calendar::iso(now.div_euclid(86_400) as i32), "unix": now, "kind": kind, "args": args, "variants": keys, "prices": PRICE_LABEL });
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(f, "{line}").map_err(|e| format!("{}: {e}", path.display()))?;
    let distinct_run: std::collections::BTreeSet<&String> = keys.iter().collect();
    let new = distinct_run.iter().filter(|k| !old.contains(**k)).count();
    Ok((keys.len(), new, old.len() + new))
}

/// The arguments for the run log: without `--report-out FILE`, so the log line is the same with and without the form.
fn log_line_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--report-out" {
            it.next();
        } else {
            out.push(a.clone());
        }
    }
    out
}

/// Run the command on a data cache; with a log path, append the run to the variant log. `repo` gives the state of the
/// code for `--report-out` (without it the form says dirty). Returns the exit code.
pub fn run_logged(store: &Store, args: &[String], log: Option<&Path>, repo: Option<&Path>) -> Result<i32, String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(0);
    }
    let a = parse_args(args)?;
    if let Some(path) = &a.report_out {
        if a.bots.len() != 1 || a.cut_scan || a.price_grid {
            return Err("--report-out needs exactly one --bot, and it does not work with --cut-scan and --price-grid".into());
        }
        report_form::may_write(path)?;
    }
    // The state of the code and of the store before the run writes any file.
    let provenance = a.report_out.as_ref().map(|_| {
        let dir = store.dir();
        let parent = dir.parent().filter(|_| dir.file_name().is_some_and(|n| n == "trading"));
        (report_form::code_of_run(repo), report_form::store_commit_of(dir).or_else(|| parent.and_then(report_form::store_commit_of)))
    });
    if let Some(f) = a.is_fraction {
        if !(f > 0.0 && f < 1.0) {
            return Err(format!("--is-fraction must be above 0 and below 1 (got {f}): it needs bars on both sides of the cut"));
        }
    }
    let known = bots::names(a.include_templates);
    let names: Vec<String> = if a.bots.is_empty() { known.iter().map(|s| s.to_string()).collect() } else { a.bots.clone() };
    let missing: Vec<&String> = names.iter().filter(|n| !known.contains(&n.as_str())).collect();
    if !missing.is_empty() {
        eprintln!("unknown bots: {missing:?}\navailable: {known:?}");
        return Ok(2);
    }
    let equity = a.equity.unwrap_or(2000.0);
    let commission = a.commission.unwrap_or(0.65);
    let risk = match a.max_risk {
        Some(m) if m != 0.0 => RiskConfig::with_max_risk(m, equity, commission),
        _ => RiskConfig { starting_equity: equity, risk_per_trade: a.risk.unwrap_or(0.03), commission_per_contract: commission, ..RiskConfig::default() },
    };
    parse_date("--start", &a.start)?;
    let cli_end = parse_date("--end", &a.end)?;
    let is_fraction = a.is_fraction.unwrap_or(0.7);
    let split = match &a.oos_from {
        Some(d) => {
            if a.is_fraction.is_some() {
                return Err("--oos-from and --is-fraction cannot be used together".into());
            }
            if a.cut_scan || a.price_grid {
                return Err("--oos-from does not work with --cut-scan and --price-grid (they move the cut by days from a fraction)".into());
            }
            Split::Date(parse_date("--oos-from", &a.oos_from)?.ok_or_else(|| format!("bad --oos-from date '{d}'"))?)
        }
        None => Split::Fraction(is_fraction),
    };
    super::pricing::set_price_knobs(a.spread_mult.unwrap_or(1.0), a.skew_mult.unwrap_or(1.0), a.mid_fill);
    if let Some(m) = a.atm_mult {
        super::pricing::set_atm_mult(m);
    }
    let t_all = Instant::now();

    // One market for each (symbols, interval, start): load it once and share it between bots.
    let mut wanted: BTreeMap<String, (Vec<&'static str>, super::data::Interval, Option<i32>)> = BTreeMap::new();
    for n in &names {
        let b = bots::make(n).expect("bot exists");
        let start_text = a.start.as_deref().or(b.start());
        let start = match start_text {
            Some(s) => Some(parse_iso(s).ok_or_else(|| format!("bad start date '{s}'"))?),
            None => None,
        };
        wanted.entry(market_key(b.symbols(), b.interval().label(), start_text)).or_insert((b.symbols().to_vec(), b.interval(), start));
    }
    let markets: Vec<(String, Result<Arc<MarketData>, String>)> = wanted
        .into_par_iter()
        .map(|(k, (syms, iv, start))| (k, load_market(store, &syms, iv, start, cli_end).map(Arc::new)))
        .collect();
    let markets: BTreeMap<String, Result<Arc<MarketData>, String>> = markets.into_iter().collect();

    if a.cut_scan || a.price_grid {
        if names.len() != 1 {
            return Err("--cut-scan and --price-grid need exactly one bot (--bot ID)".to_string());
        }
        let (step, span) = (a.step.unwrap_or(7.0), a.span.unwrap_or(42.0));
        let max = grids::MAX_SPAN as f64;
        if !(step >= 1.0 && span >= 0.0 && step.fract() == 0.0 && span.fract() == 0.0 && span <= max && step <= span.max(1.0)) {
            return Err(format!("--step needs a whole number of days from 1 to --span, and --span a whole number from 0 to {} (got step {step}, span {span})", grids::MAX_SPAN));
        }
        let knobs = (a.spread_mult.unwrap_or(1.0), a.skew_mult.unwrap_or(1.0), a.mid_fill);
        let code = grids_command(&names[0], &markets, &risk, a.start.as_deref(), is_fraction, (step as i32, span as i32), (a.cut_scan, a.price_grid), knobs)?;
        println!("prices: {PRICE_LABEL}");
        if let Some(path) = log {
            // A grid is several variants of one bot: the price grid has 5 rows; a cut scan has one run for each cut.
            let kind = if a.cut_scan { "cut-scan" } else { "price-grid" };
            let n = if a.cut_scan { 2 * (span as usize / step as usize) + 1 } else { 5 };
            let keys: Vec<String> = (0..n).map(|k| format!("{}|{kind}#{k}|step={step}|span={span}", variant_key(&names[0], &a, &risk))).collect();
            let (nv, new, total) = log_run(path, kind, &keys, args)?;
            println!("variant log: {nv} variants in this run ({new} new); {total} distinct variants in {}", path.display());
        }
        return Ok(code);
    }

    let outcomes: Vec<Result<Done, String>> = names
        .par_iter()
        .map(|n| {
            let t0 = Instant::now();
            let mut bot = bots::make(n).expect("bot exists");
            let start_text = a.start.as_deref().or(bot.start());
            let md = markets.get(&market_key(bot.symbols(), bot.interval().label(), start_text)).expect("market was loaded").clone()?;
            let result = run(bot.as_mut(), &md, risk.clone())?;
            let summary = summarize(&result, bot.interval().label(), split);
            Ok(Done { summary, result, secs: t0.elapsed().as_secs_f64() })
        })
        .collect();

    if let Some(dir) = &a.trades_dir {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let tag = match a.max_risk {
        Some(m) if m != 0.0 => format!("_risk{}", m as i64),
        _ => String::new(),
    };
    let mut rows: Vec<Summary> = Vec::new();
    let mut form: Option<ReportForm> = None;
    let mut failed = 0;
    for (n, out) in names.iter().zip(outcomes) {
        match out {
            Err(e) => {
                eprintln!("[{n}] FAILED: {e}");
                failed += 1;
            }
            Ok(d) => {
                println!("{}\n  time {:.1}s", format_summary(&d.summary), d.secs);
                if !d.result.rejections.is_empty() {
                    let items: Vec<String> = d.result.rejections.iter().map(|(k, v)| format!("'{k}': {v}")).collect();
                    println!("  rejections: {{{}}}", items.join(", "));
                }
                if let Some(dir) = &a.trades_dir {
                    write_trades(dir, n, &tag, &d.result)?;
                }
                if a.verbose {
                    print_trades(&d.result);
                }
                let dsr = a.trials.and_then(|nt| print_robust(&d.result, split, nt, a.sr_var));
                if let Some((code, store_commit)) = &provenance {
                    form = Some(bot_form(&d.summary, d.result.equity.len(), a.trials, dsr, code.clone(), store_commit.clone()));
                }
                println!();
                rows.push(d.summary);
            }
        }
    }
    if !rows.is_empty() {
        rows.sort_by(|x, y| y.oos.sharpe.partial_cmp(&x.oos.sharpe).unwrap_or(std::cmp::Ordering::Equal));
        if let (Some(out), true) = (&a.out, a.bots.is_empty()) {
            std::fs::write(out, leaderboard_csv(&rows)).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        println!("LEADERBOARD (sorted by out-of-sample Sharpe; option prices are model-priced)");
        println!("prices: {PRICE_LABEL}");
        print!("{}", leaderboard_table(&rows));
    }
    if let Some(path) = log {
        let keys: Vec<String> = names.iter().map(|n| variant_key(n, &a, &risk)).collect();
        let (nv, new, total) = log_run(path, "backtest", &keys, &log_line_args(args))?;
        println!("variant log: {nv} bot variants in this run ({new} new); {total} distinct variants in {} (every distinct bot and setting that was run counts: the out-of-sample columns are not a clean test, A-147)", path.display());
    }
    if let (Some(path), Some(form)) = (&a.report_out, &form) {
        form.write_new(path)?;
        println!("report form: {}", path.display());
        for fault in form.check() {
            eprintln!("report form fault: {fault}");
        }
    }
    println!("total time {:.1}s", t_all.elapsed().as_secs_f64());
    Ok(if failed > 0 { 1 } else { 0 })
}

/// The tables of `--cut-scan` and `--price-grid` for one bot. The market is loaded already.
fn grids_command(
    name: &str,
    markets: &BTreeMap<String, Result<Arc<MarketData>, String>>,
    risk: &RiskConfig,
    start: Option<&str>,
    is_fraction: f64,
    (step, span): (i32, i32),
    (cut_scan, price_grid): (bool, bool),
    knobs: (f64, f64, bool),
) -> Result<i32, String> {
    let probe = bots::make(name).expect("bot exists");
    let interval = probe.interval().label();
    let md = markets.get(&market_key(probe.symbols(), interval, start.or(probe.start()))).expect("market was loaded").clone()?;
    let mut run_one = || {
        let mut bot = bots::make(name).expect("bot exists");
        run(bot.as_mut(), &md, risk.clone())
    };
    if cut_scan {
        let r = run_one()?;
        if r.equity.len() < 2 {
            return Err(format!("{name}: fewer than 2 bars, no cut scan"));
        }
        println!("CUT SCAN of {name} ({interval} bars, {} to {}, default in-sample fraction {is_fraction}); OOS result at each cut; model prices", iso(r.date[0]), iso(r.date[r.date.len() - 1]));
        let default_cut = r.date[cut_index(r.equity.len(), is_fraction)];
        print!("{}", grids::format_cut_scan(r.date[0], default_cut, &grids::cut_scan(&r, interval, is_fraction, step, span), step, span));
    }
    if price_grid {
        if cut_scan {
            println!();
        }
        println!("PRICE GRID of {name} ({interval} bars, in-sample fraction {is_fraction}); OOS columns; model prices; the knobs of A-154, reset after each run");
        let rows = grids::price_grid(&super::pricing::set_price_knobs, knobs, &mut run_one, interval, is_fraction)?;
        print!("{}", grids::format_price_grid(&rows));
    }
    Ok(0)
}

/// Out-of-sample t of the mean trade P&L (dollars, and as a share of the max loss) and the deflated Sharpe ratio. Returns
/// the deflated Sharpe ratio (`None`: too few days).
fn print_robust(r: &BacktestResult, split: Split, n_trials: usize, sr_var: Option<f64>) -> Option<f64> {
    let n = r.equity.len();
    let cut = if n == 0 { 0 } else { r.date[split.index(r)] as i64 * 1440 + r.minute[split.index(r)] as i64 };
    let oos: Vec<&super::engine::Trade> = r.trades.iter().filter(|t| t.entry_time.key() >= cut).collect();
    let pnl: Vec<f64> = oos.iter().map(|t| t.pnl).collect();
    let all_pnl: Vec<f64> = r.trades.iter().map(|t| t.pnl).collect();
    let rel: Vec<f64> = oos.iter().filter(|t| t.max_loss > 0.0).map(|t| t.pnl / t.max_loss).collect();
    let rets = super::metrics::daily_returns(r, split, true);
    if rets.len() < 3 {
        println!("  ROBUST: too few days");
        return None;
    }
    let sr = stats::mean(&rets) / stats::std(&rets, 1);
    let (sk, ku) = stats::skew_kurt(&rets);
    let var = sr_var.unwrap_or(1.0 / rets.len() as f64);
    let (sr0, p) = stats::deflated_sharpe(sr, rets.len(), sk, ku, n_trials, var);
    println!(
        "  ROBUST (OOS, model prices): trades {}  mean P&L ${:.2}  t(P&L) {:.2}  t(P&L/maxloss) {:.2}  daily SR (gross) {:.4} (annual {:.2})  days {}  skew {:.1} kurt {:.1}  trials {}  SR0 {:.4}  DSR {:.3}  | all-trades t(P&L) {:.2} (n {})",
        pnl.len(), if pnl.is_empty() { 0.0 } else { stats::mean(&pnl) }, stats::t_mean(&pnl), stats::t_mean(&rel), sr, sr * 252f64.sqrt(), rets.len(), sk, ku, n_trials, sr0, p, stats::t_mean(&all_pnl), all_pnl.len()
    );
    Some(p)
}

fn print_trades(r: &BacktestResult) {
    let from = r.trades.len().saturating_sub(60);
    for t in &r.trades[from..] {
        println!(
            "  {} {}  {:<20} x{:<3} {:>8.2} {:>8.2} {:>9.2}  {}",
            clock(t.entry_time),
            clock(t.exit_time),
            t.structure,
            t.units,
            t.entry_net,
            t.exit_net,
            t.pnl,
            t.exit_reason
        );
    }
}

fn clock(t: super::engine::Time) -> String {
    format!("{} {:02}:{:02}", super::calendar::iso(t.date), t.minute / 60, t.minute % 60)
}

fn write_trades(dir: &Path, name: &str, tag: &str, r: &BacktestResult) -> Result<(), String> {
    let mut t = String::from("id,strategy,symbol,structure,description,tag,units,entry_time,exit_time,entry_net,exit_net,max_loss,pnl,exit_reason\n");
    for x in &r.trades {
        t.push_str(&format!(
            "{},{},{},{},\"{}\",\"{}\",{},{},{},{:?},{:?},{:?},{:?},{}\n",
            x.id, x.strategy, x.symbol, x.structure, x.description, x.tag, x.units, clock(x.entry_time), clock(x.exit_time), x.entry_net, x.exit_net, x.max_loss, x.pnl, x.exit_reason
        ));
    }
    let p = dir.join(format!("{name}{tag}_trades.csv"));
    std::fs::write(&p, t).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut e = String::from("time,equity\n");
    for k in 0..r.equity.len() {
        e.push_str(&format!("{} {:02}:{:02},{:?}\n", super::calendar::iso(r.date[k]), r.minute[k] / 60, r.minute[k] % 60, r.equity[k]));
    }
    let p = dir.join(format!("{name}{tag}_equity.csv"));
    std::fs::write(&p, e).map_err(|e| format!("{}: {e}", p.display()))
}

const COLS: [&str; 19] = [
    "strategy", "interval", "start", "end", "final_equity", "all_return_pct", "all_max_dd_pct", "all_sharpe", "all_trades", "all_win_rate_pct",
    "all_profit_factor", "oos_return_pct", "oos_max_dd_pct", "oos_sharpe", "oos_trades", "oos_win_rate_pct", "oos_profit_factor", "rejected", "pdt_blocks",
];

fn cells(s: &Summary, csv: bool) -> Vec<String> {
    let f = |x: f64| if csv { format!("{x:?}") } else { format!("{x:.2}") };
    vec![
        s.strategy.to_string(), s.interval.to_string(), s.start.clone(), s.end.clone(), f(s.final_equity),
        f(s.all.return_pct), f(s.all.max_dd_pct), f(s.all.sharpe), s.all.trades.to_string(), f(s.all.win_rate_pct), f(s.all.profit_factor),
        f(s.oos.return_pct), f(s.oos.max_dd_pct), f(s.oos.sharpe), s.oos.trades.to_string(), f(s.oos.win_rate_pct), f(s.oos.profit_factor),
        s.rejected.to_string(), s.pdt_blocks.to_string(),
    ]
}

fn leaderboard_csv(rows: &[Summary]) -> String {
    let mut t = COLS.join(",");
    t.push('\n');
    for r in rows {
        t.push_str(&cells(r, true).join(","));
        t.push('\n');
    }
    t
}

fn leaderboard_table(rows: &[Summary]) -> String {
    let body: Vec<Vec<String>> = rows.iter().map(|r| cells(r, false)).collect();
    let widths: Vec<usize> = (0..COLS.len()).map(|c| body.iter().map(|r| r[c].len()).chain([COLS[c].len()]).max().unwrap_or(0)).collect();
    let line = |v: Vec<String>| -> String {
        let parts: Vec<String> = v.iter().enumerate().map(|(c, s)| if c < 2 { format!("{s:<w$}", w = widths[c]) } else { format!("{s:>w$}", w = widths[c]) }).collect();
        parts.join("  ") + "\n"
    };
    let mut out = line(COLS.iter().map(|s| s.to_string()).collect());
    for r in body {
        out.push_str(&line(r));
    }
    out
}


#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::trading::calendar::{busday_offset, days_from_civil, iso};
    use crate::trading::data::Interval;

    fn f2(x: f64) -> f64 {
        format!("{x:.2}").parse().expect("number")
    }

    /// 150 daily bars from 2024-03-11 (all in daylight saving time, offset -04:00) of a smooth price path,
    /// with the vol indexes and the short rate. The expected numbers in the tests below come from the
    /// Python backtester on the same files.
    pub(crate) fn write_fixture(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        let first = days_from_civil(2024, 3, 11);
        let dates: Vec<String> = (0..150).map(|k| iso(busday_offset(first, k, true))).collect();
        let close: Vec<f64> = (0..150).map(|i| f2(480.0 + 0.15 * i as f64 + 15.0 * (i as f64 / 11.0).sin())).collect();
        let file = |name: &str, rows: Vec<[f64; 5]>| {
            let mut t = String::from("Date,open,high,low,close,volume\n");
            for (d, r) in dates.iter().zip(rows) {
                t.push_str(&format!("{d} 00:00:00-04:00,{:.2},{:.2},{:.2},{:.2},{}\n", r[0], r[1], r[2], r[3], r[4]));
            }
            std::fs::write(dir.join(name), t).unwrap();
        };
        let spy = (0..150)
            .map(|i| {
                let o = if i > 0 { f2(close[i - 1] + 0.1) } else { close[0] };
                [o, o.max(close[i]) + 0.5, o.min(close[i]) - 0.5, close[i], 1000.0]
            })
            .collect();
        file("SPY_1d.csv", spy);
        let flat = |f: &dyn Fn(f64) -> f64| (0..150).map(|i| f2(f(i as f64))).map(|v| [v, v, v, v, 0.0]).collect::<Vec<_>>();
        file("_VIX_1d.csv", flat(&|i| 16.0 + 4.0 * (i / 7.0).sin()));
        file("_VIX1D_1d.csv", flat(&|i| 12.0 + 5.0 * (i / 5.0 + 1.0).sin()));
        file("_IRX_1d.csv", flat(&|_| 4.3));
    }

    #[test]
    fn end_to_end_on_a_fixture_cache() {
        let dir = std::env::temp_dir().join(format!("fa-trading-e2e-{}", std::process::id()));
        write_fixture(&dir);
        let store = Store::new(dir.clone());
        let md = load_market(&store, &["SPY"], Interval::Daily, None, None).unwrap();
        assert_eq!(md.len(), 150);
        let mut bot = bots::make("baseline_weekly_call_spread").unwrap();
        let r = run(bot.as_mut(), &md, RiskConfig::default()).unwrap();
        // Re-pinned on 2026-11-30 (Q1: dividend yield B1, holiday calendar and listed expiries B3, ATM scale B2, Sharpe net of
        // the risk-free rate B4). Before that the Rust values matched the Python backtester on these files (29 trades, total
        // P&L -111.59, final equity 1888.41); the new pricer has no Python twin. These are regression values of the code
        // as it is, not independent answers: the fixed answers of the parts are in the tests of `pricing.rs` and `calendar.rs`.
        assert_eq!(r.trades.len(), 24);
        let total: f64 = r.trades.iter().map(|t| t.pnl).sum();
        assert!((total + 83.756_826_942_259_55).abs() < 1e-8, "{total}");
        assert!((r.equity[149] - 1_916.243_173_057_741).abs() < 1e-8);
        let t = &r.trades[0];
        assert_eq!((iso(t.entry_time.date), t.entry_time.minute, iso(t.exit_time.date), t.exit_reason.as_str()), ("2024-03-18".to_string(), 570, "2024-03-22".to_string(), "dte_exit"));
        assert!((t.entry_net - 0.460_282_076_625_833_1).abs() < 1e-12 && (t.exit_net - 0.756_528_771_737_254).abs() < 1e-12);
        assert!((t.pnl - 27.024_669_511_142_086).abs() < 1e-9);
        assert_eq!(r.trades[2].exit_reason, "stop_loss");
        assert!(r.rejections.is_empty() && r.pdt_blocks == 0);
        let s = summarize(&r, "1d", 0.7);
        assert!((s.all.return_pct + 4.187_841_347_112_952).abs() < 1e-9);
        assert!((s.all.max_dd_pct + 12.855_748_111_756_126).abs() < 1e-9);
        // The fixture rate is 4.3% a year: the net Sharpe is below the gross one.
        assert!((s.all.sharpe_gross + 1.307_433_536_878_090_7).abs() < 1e-9);
        assert!((s.all.sharpe + 2.100_576_067_998_389).abs() < 1e-9);
        assert!((s.all.win_rate_pct - 41.666_666_666_666_67).abs() < 1e-9);
        assert!((s.all.profit_factor - 0.779_171_201_409_361_4).abs() < 1e-9);
        assert!((s.all.cagr_pct + 7.270_732_882_975_772).abs() < 1e-7);

        // The report form copies these numbers (and adds none).
        let code = Code { commit: Some("abc123".into()), dirty: false };
        let form = bot_form(&s, r.equity.len(), None, None, code.clone(), None);
        assert_eq!(form.check(), Vec::<String>::new());
        assert_eq!((form.kind, form.prices, form.strategy.as_str(), form.trades, form.trials, form.dsr), (Kind::OptionBot, Prices::Model, "baseline_weekly_call_spread", Some(24), None, None));
        assert_eq!((form.start.as_str(), form.end.as_str(), form.oos_start.clone()), ("2024-03-11", s.end.as_str(), Some(s.oos_start.clone())));
        assert_eq!(form.lines.len(), 1);
        let l = &form.lines[0];
        assert!((l.total_pct.unwrap() + 4.187_841_347_112_952).abs() < 1e-9);
        assert!((l.total_pct.unwrap() - 100.0 * (1_916.243_173_057_741 / 2000.0 - 1.0)).abs() < 1e-9, "the final equity");
        assert!((l.annual_pct.unwrap() + 7.270_732_882_975_772).abs() < 1e-7);
        assert!((l.max_dd_pct.unwrap() + 12.855_748_111_756_126).abs() < 1e-9);
        assert!((l.sharpe.unwrap() + 2.100_576_067_998_389).abs() < 1e-9);
        assert_eq!((form.hypothesis.as_deref(), form.excess_pct_yr, form.verdict.result), (None, None, VerdictResult::NoVerdict));
        // A run with fewer than 2 bars has no figure: null, not 0.
        let empty = bot_form(&s, 1, None, None, code, None);
        assert_eq!((empty.lines[0].total_pct, empty.lines[0].sharpe), (None, None));

        // `--report-out`: the file of the command holds the same lines; a second run does not replace it.
        let file = dir.join("form.json");
        let form_args: Vec<String> = ["--bot", "baseline_weekly_call_spread", "--include-templates", "--trials", "22", "--report-out", file.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        let (log_a, log_b) = (dir.join("log-a.jsonl"), dir.join("log-b.jsonl"));
        assert_eq!(run_logged(&store, &form_args, Some(&log_a), None).unwrap(), 0);
        let written = ReportForm::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(written.lines, form.lines);
        assert_eq!((written.trades, written.trials), (Some(24), Some(22)));
        assert!(written.dsr.is_some_and(|p| (0.0..=1.0).contains(&p)));
        assert!(written.code.dirty, "with no repository the state of the code is not known");
        assert!(run_logged(&store, &form_args, Some(&log_a), None).unwrap_err().contains("exists"));
        // The variant log is the same with and without the form (the time of the line apart).
        assert_eq!(run_logged(&store, &log_line_args(&form_args), Some(&log_b), None).unwrap(), 0);
        let strip = |p: &std::path::Path| {
            let mut v: serde_json::Value = serde_json::from_str(std::fs::read_to_string(p).unwrap().trim()).unwrap();
            v.as_object_mut().unwrap().retain(|k, _| k != "utc" && k != "unix");
            v.to_string()
        };
        assert_eq!(strip(&log_a), strip(&log_b));
        assert!(!strip(&log_a).contains("report-out"));
        // One bot only, and not with a grid.
        for bad in [&["--report-out", "x.json"][..], &["--bot", "s05_ic_0dte", "--bot", "s08_trend_regime", "--report-out", "x.json"], &["--bot", "s05_ic_0dte", "--cut-scan", "--report-out", "x.json"]] {
            let args: Vec<String> = bad.iter().map(|s| s.to_string()).collect();
            assert!(run_command(&store, &args).unwrap_err().contains("exactly one --bot"), "{bad:?}");
        }

        // The command: one bot, trade files, and the printed leaderboard path.
        let out = dir.join("out");
        let args: Vec<String> = ["--bot", "baseline_weekly_call_spread", "--include-templates", "--trades-dir", out.to_str().unwrap()].iter().map(|s| s.to_string()).collect();
        assert_eq!(run_command(&store, &args).unwrap(), 0);
        let trades = std::fs::read_to_string(out.join("baseline_weekly_call_spread_trades.csv")).unwrap();
        assert_eq!(trades.lines().count(), 25);
        assert!(trades.lines().nth(1).unwrap().contains("SPY 2024-03-"), "{trades}");
        let equity = std::fs::read_to_string(out.join("baseline_weekly_call_spread_equity.csv")).unwrap();
        assert_eq!(equity.lines().count(), 151);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn arguments_and_errors() {
        let a = parse_args(&["--bot".into(), "s05_ic_0dte".into(), "--max-risk".into(), "250".into(), "-v".into()]).unwrap();
        assert_eq!((a.bots.as_slice(), a.max_risk, a.verbose), (&["s05_ic_0dte".to_string()][..], Some(250.0), true));
        let g = parse_args(&["--cut-scan".into(), "--price-grid".into(), "--step".into(), "3".into(), "--span".into(), "30".into()]).unwrap();
        assert!(g.cut_scan && g.price_grid && g.step == Some(3.0) && g.span == Some(30.0));
        assert!(parse_args(&["--step".into()]).is_err());
        assert!(parse_args(&["--bogus".into()]).is_err());
        assert!(parse_args(&["--max-risk".into()]).is_err());
        assert!(parse_args(&["--max-risk".into(), "abc".into()]).is_err());
        assert!(parse_date("--start", &Some("2024-13-1".into())).is_err());
        // A fraction outside (0, 1) is an error with a message, not a panic.
        let store0 = Store::new(std::env::temp_dir().join("fa-no-such-cache"));
        for bad in ["1", "0", "1.5", "-0.2"] {
            let e = run_command(&store0, &["--is-fraction".into(), bad.into()]).unwrap_err();
            assert!(e.contains("--is-fraction"), "{e}");
        }
        // An unknown bot gives exit code 2 before any data is read.
        let store = Store::new(std::env::temp_dir().join("fa-no-such-cache"));
        assert_eq!(run_command(&store, &["--bot".into(), "nope".into()]).unwrap(), 2);
        // A missing cache fails the bot with a message, and the exit code is 1.
        assert_eq!(run_command(&store, &["--bot".into(), "s08_trend_regime".into()]).unwrap(), 1);
    }

    #[test]
    fn the_grid_options_need_one_bot_and_good_numbers() {
        let store = Store::new(std::env::temp_dir().join("fa-no-such-cache"));
        let e = run_command(&store, &["--cut-scan".into()]).unwrap_err();
        assert!(e.contains("exactly one bot"), "{e}");
        let e = run_command(&store, &["--bot".into(), "s05_ic_0dte".into(), "--price-grid".into(), "--bot".into(), "s08_trend_regime".into()]).unwrap_err();
        assert!(e.contains("exactly one bot"), "{e}");
        for bad in ["0", "2.5", "-1", "50"] {
            let e = run_command(&store, &["--bot".into(), "s05_ic_0dte".into(), "--cut-scan".into(), "--step".into(), bad.into(), "--span".into(), "30".into()]).unwrap_err();
            assert!(e.contains("--step"), "{e}");
        }
        let e = run_command(&store, &["--bot".into(), "s05_ic_0dte".into(), "--cut-scan".into(), "--span".into(), "400".into()]).unwrap_err();
        assert!(e.contains("--span"), "{e}");
    }

    #[test]
    fn cut_scan_runs_on_the_fixture_cache() {
        let dir = std::env::temp_dir().join(format!("fa-trading-cutscan-{}", std::process::id()));
        write_fixture(&dir);
        let store = Store::new(dir.clone());
        let args: Vec<String> = ["--bot", "baseline_weekly_call_spread", "--include-templates", "--cut-scan", "--step", "14", "--span", "28"].iter().map(|s| s.to_string()).collect();
        assert_eq!(run_command(&store, &args).unwrap(), 0);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_run_log_counts_distinct_variants_and_only_appends() {
        let dir = std::env::temp_dir().join(format!("fa_runlog_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = dir.join("runs.jsonl");
        let a = parse_args(&["--bot".into(), "s05_ic_0dte".into()]).unwrap();
        let risk = RiskConfig::default();
        let k1 = variant_key("s05_ic_0dte", &a, &risk);
        let b = parse_args(&["--bot".into(), "s05_ic_0dte".into(), "--skew-mult".into(), "0.5".into()]).unwrap();
        let k2 = variant_key("s05_ic_0dte", &b, &risk);
        assert_ne!(k1, k2);
        assert_eq!(log_run(&log, "backtest", std::slice::from_ref(&k1), &[]).unwrap(), (1, 1, 1));
        // The same variant again: the run is logged, the distinct count stays.
        assert_eq!(log_run(&log, "backtest", std::slice::from_ref(&k1), &[]).unwrap(), (1, 0, 1));
        assert_eq!(log_run(&log, "backtest", &[k1, k2], &[]).unwrap(), (2, 1, 2));
        assert_eq!(std::fs::read_to_string(&log).unwrap().lines().count(), 3);
        // Each line carries the fixed price label (Q1 gate, condition 1).
        for l in std::fs::read_to_string(&log).unwrap().lines() {
            let v: serde_json::Value = serde_json::from_str(l).unwrap();
            assert_eq!(v["prices"], "model prices; ATM scale fitted on 2024-2026 bar closes, extrapolated before 2024");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn oos_from_needs_a_date_and_not_a_fraction() {
        let store = Store::new(std::env::temp_dir().join("fa_none"));
        let e = run_command(&store, &["--oos-from".into(), "2020-13-01".into()]).unwrap_err();
        assert!(e.contains("--oos-from"), "{e}");
        let e = run_command(&store, &["--oos-from".into(), "2020-01-01".into(), "--is-fraction".into(), "0.5".into()]).unwrap_err();
        assert!(e.contains("cannot be used together"), "{e}");
        let e = run_command(&store, &["--oos-from".into(), "2020-01-01".into(), "--bot".into(), "s05_ic_0dte".into(), "--cut-scan".into()]).unwrap_err();
        assert!(e.contains("--cut-scan"), "{e}");
    }

    #[test]
    fn all_22_bots_are_registered() {
        let names = bots::names(false);
        assert_eq!(names.len(), 22);
        assert!(names.contains(&"s14b_spy_trend_calls") && names.contains(&"s21_bollinger_fade"));
    }
}
