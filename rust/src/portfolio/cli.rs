//! The command `fa portfolio backtest`.

use super::harness::{self, Hypothesis, LastDay, Scope};
use super::strategies::{load_vintages_with, EqualWeight, Momentum, Pick, Signal, ValueRank, Vintages};
use super::{perf_line, Config, Prices, Rebalance, Report};
use crate::dcf::auto::{index_from_cache, DEFAULT_TABLE};
use crate::dcf::auto_returns::{beta_add, beta_reset, beta_warning};
use crate::dcf::auto_cli::load_table;
use crate::dcf::auto_pit::parse_rules;
use crate::dcf::auto_returns::RetParams;
use crate::market::splits::Split;
use mapcheck::registry::Registry;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
fa portfolio backtest --strategy NAME --start D [--end D] [OPTIONS]
  Backtest of a strategy as a portfolio: target weights on each rebalance date, daily value at the close, a cost on each
  traded value, SPY as the benchmark. The strategy sees the prices of the days before the rebalance date only; the
  engine trades at the close of the rebalance date. No network, no order. Price returns (no dividends).
  --strategy NAME    value-rank (automatic model value / price, equal weight in the top quintile)
                     value-rank-weekly (the rule of docs/assumptions/A-009: each week up to 3 new tickers, the highest
                       rank inside the sector, one for each sector, each in the top fifth of its sector, a hold of 13
                       weeks; the sector of each ticker is today's SIC code; use it with --rebalance weekly. The engine
                       trades each open position back to 1/39 at each rebalance (A-009 holds without a rebalance). The
                       data checks that need the mapping status and the share-count guard are not in the backtest.)
                     momentum (12-1 month price momentum, equal weight in the top quintile)
                     dcf-sleeve (the report of the rule dcf-sleeve-paper-v1 on a signal panel with --rebalance sleeve: 20 names, the data
                       check of rule 7, the benchmark of all eligible names; its own options: see below; not a hypothesis run)
  --cache DIR        company facts and prices (default <repo>/data/raw). The command only reads it.
  --live-closes      add the closes after the last store row from Alpaca (feed sip, one day late at most), in memory only; keys
                     APCA_API_KEY_ID and APCA_API_SECRET_KEY. Not with --hypothesis or dcf-sleeve. The files of --out, --trades and
                     --holdings then stay local (not in the data cache or a git work tree). Off: the store closes only.
  --start D          first day, YYYY-MM-DD
  --end D            last day (default: the last SPY day)
  --rebalance R      monthly (default) or quarterly: the first trading day of the month or the quarter; weekly: the Friday
                     (the last trading day of the week if Friday is not one); the strategy sees the closes before that day
  --cost-bp N (10)   cost in basis points of each traded value (buy and sell)
  --tickers-file F   the universe: one ticker at the start of each line (default: each ticker of the cache with a price file)
  --paths N (300)    value-rank: paths of each model (100 or more)     --seed S (7): a whole number
  --table FILE       value-rank: parameter table (default analysis/priors/process_priors_2026-11-19.toml)
  --neutral sector   value-rank: the top quintile inside each Fama-French 12 sector (today's SIC code of the cache),
                     with the sector weights of the scored list; the stock choice without the sector tilt
  --pick top|bottom  with value-rank --neutral sector: the top fifth (default) or the bottom fifth of each sector, held
                     long (the test of the short side of A-009: does the bottom fifth return less than the equal weight)
                     (--neutral, --pick and --hold are not given on the command line with --hypothesis: the file gives hold; --neutral and --pick are not parameters of a file)
  --hold true|false  (false) no rebalance: a held ticker that is still in the targets keeps its shares (no trade); a ticker that
                     leaves the targets is sold at that close; a new ticker gets its target weight of the value of that day after
                     the sales (scaled down together if the cash is not enough). Cost on the traded value only. A held name with no
                     fresh close on a rebalance day is sold at its stale close, and can be bought again the next week. For every strategy;
                     mainly value-rank-weekly (A-009 holds 13 weeks). The equal-weight line is not changed. A hypothesis file can
                     set it (params.hold).
  --out FILE         write the daily value as CSV with the columns date, portfolio, spy and equal_weight (the equal-weight line of the
                     list, on the dates of the strategy; empty where it has no value)
  --holdings FILE    write the target weights of each rebalance date as CSV (date,ticker,weight)
  --hypothesis FILE  a registered hypothesis (trading/hypotheses/<id>.toml, committed): the file gives strategy, params and tickers
                     file (a value of the command that differs from the file is an error); the run writes the add-only log
                     trading/runs/<id>/<UTC time>.json and prints the variant counts. No file: an exploratory run, no log.
  --panel FILE       value-rank: read the scores from a panel file (`fa portfolio panel`) and run no model. The command refuses a panel whose
                     store commit, score code, split table, tickers file, parameter table, paths, seed or dates differ from the run.
                     Not with --poison-check. The result is the same as without the panel.
  --signal NAME      value-rank: the column that the rank uses (higher = more attractive): p50_ratio (default, the score: model P50 over
                     the close), fcf_yield, earnings_yield or book_to_price (the rival ratios of the panel). Another name needs --panel.
                     A ticker with an empty cell in the column is not scored. It is an exploration of the rival signals, not a test.
  --shuffle SEED     value-rank: on each rebalance day, permute the score values across the scored tickers (seeded; a PLACEBO run: the
                     rank has no information, so the excess return is noise). The GATE line has shuffle=SEED.
  --trades FILE      write the trades as CSV: date, ticker, action, weight before and after, price, signal, filing accession
  --poison-check D[,D2]  run again with each close and each fact from D on multiplied by a factor that differs by ticker (D: a
                     rebalance day; use one in Feb-Mar and one in the second half of the year); fail if a target weight of a rebalance up to
                     D (D included) or a trade before D differs
  Each run prints the result at 0x, 1x and 2x the cost, and the flag oos-read (the end is after oos_start of the hypothesis).
  --read-window ID   only with no --hypothesis: permit the run to read the out-of-sample window of the registered hypothesis ID.
                     Give it one time for each window that the run reaches. An ID that the run does not reach is an error.
  --read-reason TEXT necessary with --read-window: why you read the window. It goes into the window-read record.
  The windows (no --hypothesis): the command refuses a run that reaches the window of a registered hypothesis of the same
  strategy (trading/hypotheses/*.toml) and does not name it. It refuses before it reads a price, and it writes nothing. With no
  --end, the run ends on the day before the first such window, and the output says so. The command also refuses if a
  hypothesis file cannot be read. A permitted read writes trading/runs/<id>/window-read-<UTC time>.json before the first
  price is read, and the file stays if the run fails: commit it.
  Survivorship: the lists of tickers are today's lists, so the result is too good. The output has an equal-weight line of
  the whole list for the comparison.";

pub const CALIBRATE_USAGE: &str = "\
fa portfolio calibrate --start D [--end D] [OPTIONS]
  The calibration of the weekly rule (A-009), tests T2 to T4 of PLANNING/board/T-20261121-blind-projection-test.md
  (Revision 1). Each week (the Friday) each scored ticker gets the rank inside its sector, made from the prices before the
  day and the SEC facts filed before it (the scorer of value-rank-weekly). Only then the outcome is read: the return from the
  close of that day to the close 91 days later, less the equal weight of the scored list of that week. The entries are those
  of value-rank-weekly (re-entries marked). The text on the screen has each test with its pass rule, its value, pass or
  fail, and the headline. No network, no order. Price returns, today's list.
  --cache DIR --tickers-file F --table FILE --paths N --seed S   as for backtest
  --ranks-out FILE     one row for each week and scored ticker: date, ticker, sector, rank, ratio, fwd_13w, excess_13w (T2)
  --entries-out FILE   the entries of the rule with the same columns and a reentry flag (T3)
  --block-weeks N (26) block of the circular bootstrap, in weeks (the checks 13 and 52 are also printed)
  --boot-seed S (7)    seed of the bootstrap          --reps N (10000): resamples
  --stress-file FILE   stress windows, one line name,start,end (analysis/macro/stress-windows.csv); descriptive only
  --read-window ID --read-reason TEXT   as for backtest: the windows of value-rank-weekly apply to this command. With no --end,
                       the measurement ends on the day before the first window that the call does not name.
  The command has no run log and no --hypothesis: it is an exploratory measurement, not a registered run.";

pub const LIMITS: &str = "\
LIMITS
  - Survivorship: the ticker list is today's list. A company that failed, was bought or left the index is not in it, and
    a company that joined the index after it grew (index addition) is in it for the whole test. The result is too good,
    for both strategies. Compare it with the equal-weight line of the list, not only with SPY. Do not use it as a forecast.
  - Price returns: the price files are adjusted for splits, not for dividends (997 of 999 files in the data store; the
    files of IBM and JNJ are Yahoo files adjusted for dividends). SPY is cap-weighted, has the same limit, and is bought
    with no cost.
  - Cost: only the basis points on each traded value. No tax, no short sale, no market impact, no limit on the size.
  - A ticker with no close for more than 10 days is not bought; a held ticker that stops trading is sold at its last close
    (the count is above): there is no failure loss.
  - value-rank: the SEC facts are cut by the filing date (a vintage for each rebalance date: a restatement filed later is
    not read). The template of the filer and the list of tickers with facts come from today's facts. The parameter table
    was estimated on all years of the cache: an in-sample parameter table, not out of sample.";

pub(super) use crate::args::opt;

pub(super) fn day_of(args: &[String], name: &str) -> Result<Option<i64>, String> {
    match opt(args, name) {
        None => Ok(None),
        Some(t) => mapcheck::dates::parse(t).map(Some).ok_or_else(|| format!("{name} '{t}' is not YYYY-MM-DD")),
    }
}

/// The tickers of a file: the first word of each line that does not start with `#`.
pub fn read_tickers(text: &str) -> Vec<String> {
    let mut v: Vec<String> = text.lines().filter(|l| !l.trim_start().starts_with('#')).filter_map(|l| l.split_whitespace().next()).map(str::to_uppercase).collect();
    v.sort();
    v.dedup();
    v
}

pub fn run(repo: &Path, args: &[String]) -> u8 {
    let sub = args.first().map(String::as_str);
    if !matches!(sub, Some("backtest" | "calibrate" | "panel" | "trades" | "walkforward")) || args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}\n\n{}\n\n{CALIBRATE_USAGE}\n\n{}\n\n{}\n\n{}", super::sleeve_report::USAGE, super::panel::USAGE, super::trades::USAGE, super::walkforward::USAGE);
        return u8::from(!matches!(sub, Some("backtest" | "calibrate" | "panel" | "trades" | "walkforward")) && !args.is_empty());
    }
    let result = match sub {
        Some("calibrate") => calibrate(repo, &args[1..]),
        Some("panel") => super::panel::command(repo, &args[1..]),
        Some("trades") => super::trades::command(repo, &args[1..]),
        Some("walkforward") => super::walkforward::command(repo, &args[1..]),
        _ => backtest(repo, &args[1..]),
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("fa: {e}");
            2
        }
    }
}

/// Each option that `backtest` knows. Each takes one value.
const KNOWN: [&str; 29] = [
    "--strategy", "--cache", "--start", "--end", "--rebalance", "--cost-bp", "--tickers-file", "--paths", "--seed", "--table", "--out", "--hypothesis", "--trades", "--poison-check", "--neutral", "--pick",
    "--holdings", "--hold", "--panel", "--signal", "--shuffle", "--checks-out", "--names-out", "--page", "--rule", "--placebo-seeds", "--factors", "--read-window", "--read-reason",
];

/// Each option that `calibrate` knows. Each takes one value.
const CALIBRATE_KNOWN: [&str; 15] =
    ["--cache", "--start", "--end", "--tickers-file", "--paths", "--seed", "--table", "--ranks-out", "--entries-out", "--block-weeks", "--boot-seed", "--reps", "--stress-file", "--read-window", "--read-reason"];

/// An option that the command does not know (a typo, or `--option=value`), or an option with no value, is an error. It runs before any work.
pub(super) fn check_options(args: &[String], known: &[&str]) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        if !known.contains(&args[i].as_str()) {
            return Err(format!("unknown option '{}' (fa portfolio --help)", args[i]));
        }
        match args.get(i + 1) {
            Some(v) if !v.starts_with("--") => {}
            _ => return Err(format!("option '{}' needs a value", args[i])),
        }
        i += 2;
    }
    Ok(())
}

/// The days of `--poison-check D1,D2`: (text, day number).
fn poison_days(args: &[String]) -> Result<Vec<(String, i64)>, String> {
    let Some(list) = opt(args, "--poison-check") else { return Ok(Vec::new()) };
    list.split(',').map(|t| mapcheck::dates::parse(t).map(|d| (t.to_string(), d)).ok_or_else(|| format!("--poison-check '{t}' is not YYYY-MM-DD (a list: D1,D2)"))).collect()
}

/// The files that the command writes (`--trades`, `--out`, ...) must not exist: it does not replace a file. Runs before any work.
pub(super) fn refuse_existing(args: &[String], names: &[&str]) -> Result<(), String> {
    for name in names {
        if let Some(p) = opt(args, name) {
            if Path::new(p).exists() {
                return Err(format!("{name} {p}: the file exists; the command does not replace a file"));
            }
        }
    }
    Ok(())
}

/// Close the run log, and only then give the text to the writer. If the log cannot be closed, nothing is written: no result is
/// visible that the log does not hold.
pub(super) fn publish(finish: impl FnOnce() -> Result<(), String>, text: &str, write: &mut dyn FnMut(&str)) -> Result<(), String> {
    finish()?;
    write(text);
    Ok(())
}

/// Write a new file. A file that exists is never replaced.
pub(super) fn write_new(path: &str, text: &str) -> Result<(), String> {
    use std::io::Write;
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| f.write_all(text.as_bytes())).map_err(|e| format!("{path}: {e} (the command does not replace a file)"))
}

/// The tickers and the closes that a command reads (`--tickers-file`, the cache).
pub(super) struct Inputs {
    /// The tickers with a price file (SPY is not in the list).
    pub(super) tickers: Vec<String>,
    pub(super) raw: BTreeMap<String, Vec<(String, f64)>>,
    pub(super) prices: Prices,
    /// The text of `--tickers-file` (the run log holds its hash).
    pub(super) universe_text: Option<String>,
    /// The daily rows (day, close, volume) of each ticker of `raw`.
    pub(super) bars: BTreeMap<String, Vec<super::panel::Bar>>,
}

/// The text of `--tickers-file` and the tickers of the run (without SPY): those of the file, else each ticker of the cache.
fn universe_of(args: &[String], cache: &Path) -> Result<(Option<String>, Vec<String>), String> {
    let universe_text = match opt(args, "--tickers-file") {
        Some(f) => Some(std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?),
        None => None,
    };
    let mut tickers = match &universe_text {
        Some(t) => read_tickers(t),
        None => crate::dcf::panel::cache_tickers(cache)?,
    };
    tickers.retain(|t| t != "SPY");
    Ok((universe_text, tickers))
}

/// `--live-closes`: one read of the closes after the store for the tickers of the run and SPY, before `load_inputs`.
pub(super) fn read_live(repo: &Path, args: &[String], cache: &Path) -> Result<crate::market::live_closes::Summary, String> {
    let mut names = universe_of(args, cache)?.1;
    names.push("SPY".into());
    crate::market::live_closes::read(repo, cache, &names)
}

pub(super) fn load_inputs(args: &[String], cache: &Path) -> Result<Inputs, String> {
    let (universe_text, mut tickers) = universe_of(args, cache)?;
    let mut names = tickers.clone();
    names.push("SPY".into());
    type Loaded = (String, Vec<(String, f64)>, Vec<super::panel::Bar>);
    let both: Vec<Loaded> = names
        .par_iter()
        .filter_map(|t| {
            let p = crate::market::prices::read_cache(&crate::market::prices::cache_path(cache, t)).ok()?;
            let bars = p.iter().filter_map(|x| Some((mapcheck::dates::parse(x.date.get(..10)?)?, x.close, x.volume))).collect();
            Some((t.clone(), p.into_iter().map(|x| (x.date, x.close)).collect(), bars))
        })
        .collect();
    let mut raw: BTreeMap<String, Vec<(String, f64)>> = BTreeMap::new();
    let mut bars: BTreeMap<String, Vec<super::panel::Bar>> = BTreeMap::new();
    for (t, r, b) in both {
        bars.insert(t.clone(), b);
        raw.insert(t, r);
    }
    if !raw.contains_key("SPY") {
        return Err(format!("no price file of SPY in {}", cache.display()));
    }
    tickers.retain(|t| raw.contains_key(t));
    let prices = Prices::from_raw(&raw);
    Ok(Inputs { tickers, raw, prices, universe_text, bars })
}

/// What a value-rank scorer needs besides the prices. One loader for `backtest`, the poison runs and `calibrate`.
pub(super) struct VrParts {
    pub(super) table: crate::dcf::calibrate::ProcessTable,
    pub(super) fade: Vec<crate::dcf::calibrate::FadeCell>,
    pub(super) registry: Registry,
    pub(super) rules: crate::dcf::auto::Rules,
    pub(super) curves: Option<crate::forwards::Dataset>,
    /// The split table: the closes are split-adjusted to the last date of each price file, and the share counts of each
    /// vintage go to the same basis. A missing file is an error.
    pub(super) splits: Vec<Split>,
    /// The check report of the split table for the tickers of the run (print it before the result).
    pub(super) split_note: String,
}

pub(super) fn table_file_of(repo: &Path, args: &[String]) -> PathBuf {
    opt(args, "--table").map(PathBuf::from).unwrap_or_else(|| repo.join(DEFAULT_TABLE))
}

pub(super) fn load_vr_parts(repo: &Path, args: &[String], cache: &Path, tickers: &[String]) -> Result<VrParts, String> {
    let (table, fade) = load_table(&table_file_of(repo, args)).map_err(|e| e.0)?;
    let registry = Registry::embedded()?;
    let rules = parse_rules("").map_err(|e| e.0)?;
    let curves = std::fs::read_to_string(cache.join("rates").join("gsw_feds200628.csv")).ok().and_then(|t| crate::forwards::parse_gsw(&t).ok());
    let splits = crate::market::splits::load_splits(cache)?;
    let split_note = crate::dcf::share_basis::check_report(&splits, tickers);
    Ok(VrParts { table, fade, registry, rules, curves, splits, split_note })
}

/// The vintages of the tickers with SEC facts of the standard template (split-corrected), and the scored universe.
/// `poison`: the day from which each fact is multiplied by a factor of its ticker (the poison check).
pub(super) fn value_rank_years(p: &VrParts, cache: &Path, tickers: &[String], start: i64, poison: Option<&str>) -> (BTreeMap<String, Vintages>, Vec<String>) {
    let years: BTreeMap<String, Vintages> = tickers
        .par_iter()
        .filter_map(|t| {
            let (tpl, y) = match poison {
                None => load_vintages_with(&p.registry, cache, t, start, &p.splits, |_| {})?,
                Some(day) => load_vintages_with(&p.registry, cache, t, start, &p.splits, |f| harness::poison_facts(f, day, harness::fact_factor(t)))?,
            };
            (tpl == "standard").then(|| (t.clone(), y))
        })
        .collect();
    let universe: Vec<String> = tickers.iter().filter(|t| years.contains_key(*t)).cloned().collect();
    (years, universe)
}

/// The Fama-French 12 sector of each ticker (today's SIC code of the cache); `None` mode: no sectors.
pub(super) fn sector_map(cache: &Path, universe: &[String], mode: Option<&str>) -> Result<Option<BTreeMap<String, String>>, String> {
    match mode {
        None => Ok(None),
        Some("sector") => Ok(Some(
            universe.iter().map(|t| (t.clone(), mapcheck::sec::company_sic(cache, t).map_or("Other", |(sic, _)| mapcheck::sec::ff12_sector(sic)).to_string())).collect(),
        )),
        Some(x) => Err(format!("--neutral '{x}': sector")),
    }
}

pub(super) fn calibrate(repo: &Path, args: &[String]) -> Result<(), String> {
    check_options(args, &CALIBRATE_KNOWN)?;
    refuse_existing(args, &["--ranks-out", "--entries-out"])?;
    let num = |name: &str, default: u64| -> Result<u64, String> { opt(args, name).map_or(Ok(default), |v| v.parse().map_err(|_| format!("{name} '{v}': a whole number"))) };
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let paths = num("--paths", 300)? as usize;
    if paths < 100 {
        return Err(format!("--paths {paths}: 100 or more"));
    }
    let seed = num("--seed", 7)?;
    let params = super::calibrate::StatParams { block_weeks: num("--block-weeks", 26)?.max(1) as usize, seed: num("--boot-seed", 7)?, reps: num("--reps", 10_000)?.max(1) as usize };
    let start = day_of(args, "--start")?.ok_or("--start is needed")?;
    let windows = match opt(args, "--stress-file") {
        Some(f) => super::calibrate::parse_windows(&std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?)?,
        None => Vec::new(),
    };
    // the registered windows of the weekly rule, before any price is read
    let asked_end = day_of(args, "--end")?;
    let permit = harness::guard_windows(repo, Scope::Strategy("value-rank-weekly"), start, asked_end.map_or(LastDay::Open, LastDay::Asked), args)?;
    // the record of each window that the run reads is written BEFORE the first price is read (also a run that fails leaves it)
    let read_files = if permit.reads.is_empty() {
        Vec::new()
    } else {
        let (code, dirty) = harness::code_state(repo);
        let run = serde_json::json!({
            "code": { "commit": code, "dirty": dirty },
            "run": { "start": mapcheck::dates::format(start), "end": permit.known_end(asked_end).map(mapcheck::dates::format) },
            "strategy": "value-rank-weekly", "command": harness::log_args(repo, args), "store": "<store>",
            "history_incomplete": harness::history_state(repo),
        });
        harness::record_window_reads(repo, &permit, &harness::utc_stamp(harness::now_secs()), &run)?
    };
    let Inputs { tickers, raw, prices, .. } = load_inputs(args, &cache)?;
    let spy_last = prices.0["SPY"].last().map(|x| x.0).ok_or("SPY has no prices")?;
    let (end, cut_note) = match asked_end {
        Some(d) => (d, None),
        None => permit.open_end(spy_last),
    };
    let cal: Vec<i64> = prices.0["SPY"].iter().map(|x| x.0).filter(|d| *d >= start && *d <= end).collect();
    let rdays = super::rebalance_days(&cal, start, end, Rebalance::Weekly);

    let parts = load_vr_parts(repo, args, &cache, &tickers)?;
    let (years, universe) = value_rank_years(&parts, &cache, &tickers, start, None);
    eprintln!("value-rank: {} of {} tickers have SEC facts with the standard template", universe.len(), tickers.len());
    let sectors = sector_map(&cache, &universe, Some("sector"))?.ok_or("the sector of each ticker is needed")?;
    let index = index_from_cache(&cache);
    beta_reset();
    let vparams = RetParams { table: &parts.table, fade: &parts.fade, rules: &parts.rules, curves: parts.curves.as_ref(), index: None, lag: 100, paths, seed };
    let s = ValueRank { years, series: &raw, index: index.as_deref(), params: vparams, scored: Default::default(), signals: Default::default(), sectors: Some(sectors.clone()), pick: Pick::Top, panel: None, signal: Signal::P50Ratio, shuffle: None };
    let (rows, entries) = super::calibrate::collect(&prices, &universe, &|v, u| s.score(v, u), &sectors, &rdays, end.min(spy_last));
    if let Some(f) = opt(args, "--ranks-out") {
        write_new(f, &super::calibrate::ranks_csv(&rows))?;
    }
    if let Some(f) = opt(args, "--entries-out") {
        write_new(f, &super::calibrate::entries_csv(&entries))?;
    }
    let beta_note = beta_warning(index.is_none()).unwrap_or_default();
    for line in cut_note.iter().cloned().chain(read_files.iter().map(|p| format!("window read recorded: {p} (commit it with your work)"))) {
        println!("{line}");
    }
    print!("{}{}{}", parts.split_note, beta_note, super::calibrate::summary(&rows, &entries, &windows, &params));
    Ok(())
}

/// What a finished run gives, to print and to log, after the log record exists.
struct Body {
    out: String,
    results: serde_json::Value,
    poison_lines: Vec<String>,
    poison_error: Option<String>,
    trades_csv: String,
    series_csv: String,
    holdings_csv: String,
    /// The last line of stdout for the gate (`gate_line`).
    gate: String,
}

pub(super) fn backtest(repo: &Path, given: &[String]) -> Result<(), String> {
    // `--live-closes` has no value: it goes out before the check of the options. The command line of the logs is `given`.
    let (without, live_on) = crate::market::live_closes::take_flag(given);
    let args_in: &[String] = &without;
    check_options(args_in, &KNOWN)?;
    if live_on {
        if let Some(x) = ["--hypothesis", "--rule"].iter().find(|x| opt(args_in, x).is_some()) {
            return Err(format!("--live-closes is not for a run with {x}: a run of record is from the store closes, so it can be made again"));
        }
        if opt(args_in, "--strategy") == Some("dcf-sleeve") {
            return Err("--live-closes is not for --strategy dcf-sleeve (the report of a registered rule is from the store closes)".into());
        }
    }
    refuse_existing(args_in, &["--trades", "--out", "--holdings", "--checks-out", "--names-out", "--page"])?;
    if opt(args_in, "--strategy") == Some("dcf-sleeve") {
        return super::sleeve_report::run(repo, args_in);
    }
    // the options of the report of the DCF sleeve only: another strategy refuses them (it would not use them)
    if let Some(x) = ["--checks-out", "--names-out", "--page", "--rule", "--placebo-seeds", "--factors"].iter().find(|x| opt(args_in, x).is_some()) {
        return Err(format!("{x} is an option of --strategy dcf-sleeve only"));
    }
    let hyp: Option<(Hypothesis, harness::FileProof)> = match opt(args_in, "--hypothesis") {
        Some(f) => {
            let file = PathBuf::from(f);
            let proof = harness::prove_committed(repo, &file)?;
            let h = Hypothesis::parse(&proof.text)?;
            if let Some(note) = h.power_note() {
                println!("{note}");
            }
            let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            if stem != h.id {
                return Err(format!("the id '{}' of the hypothesis is not the file name '{stem}'", h.id));
            }
            if h.strategy == harness::WALKFORWARD {
                return Err(format!("the hypothesis '{}' is for fa portfolio walkforward, not for fa portfolio backtest", h.id));
            }
            Some((h, proof))
        }
        None => None,
    };
    if hyp.is_some() {
        if let Some(x) = [harness::READ_WINDOW, harness::READ_REASON].iter().find(|x| opt(args_in, x).is_some()) {
            return Err(format!("{x} is for a run with no hypothesis file: a hypothesis run reads the window of its file"));
        }
        if let Some(x) = ["--neutral", "--pick", "--signal", "--shuffle"].iter().find(|x| opt(args_in, x).is_some()) {
            return Err(format!("{x} is not a parameter of a hypothesis file: the run would differ from the registered one"));
        }
        if opt(args_in, "--hold").is_some() {
            return Err("--hold is given by the hypothesis file (params.hold), not on the command line".into());
        }
        if let Some(why) = harness::history_state(repo) {
            return Err(format!("the git history of the run logs is incomplete ({why}): a hypothesis run is refused, because the variant count could be too low"));
        }
        // the run log gets its row in the list of the run records: check it before any price is read
        super::run_records::open_list(repo)?;
    }
    let merged: Vec<String> = match &hyp {
        Some((h, _)) => h.merge_args(args_in, repo)?,
        None => args_in.to_vec(),
    };
    let args = &merged[..];
    let strategy = opt(args, "--strategy").ok_or("--strategy is needed: value-rank, value-rank-weekly or momentum")?;
    let hold = match opt(args, "--hold").unwrap_or("false") {
        "true" => true,
        "false" => false,
        x => return Err(format!("--hold '{x}': true or false")),
    };
    let is_vr = strategy.starts_with("value-rank");
    let weekly = strategy == "value-rank-weekly";
    let cache: PathBuf = opt(args, "--cache").map(PathBuf::from).unwrap_or_else(|| repo.join("data").join("raw"));
    let rebalance = match opt(args, "--rebalance").unwrap_or("monthly") {
        "monthly" => Rebalance::Monthly,
        "quarterly" => Rebalance::Quarterly,
        "weekly" => Rebalance::Weekly,
        "sleeve" => Rebalance::Sleeve,
        x => return Err(format!("--rebalance '{x}': monthly, quarterly, weekly or sleeve")),
    };
    let pick = match opt(args, "--pick") {
        None | Some("top") => Pick::Top,
        Some("bottom") => Pick::Bottom,
        Some(x) => return Err(format!("--pick '{x}': top or bottom")),
    };
    if pick == Pick::Bottom && (weekly || opt(args, "--neutral").is_none()) {
        return Err("--pick bottom needs --strategy value-rank with --neutral sector".into());
    }
    if weekly && opt(args, "--neutral").is_some() {
        return Err("value-rank-weekly ranks inside the sector by its own rule: no --neutral".into());
    }
    if weekly && rebalance != Rebalance::Weekly {
        return Err("--strategy value-rank-weekly needs --rebalance weekly (the rule has a hold of 13 weeks and one entry step each week)".into());
    }
    if !is_vr && (opt(args, "--neutral").is_some() || opt(args, "--pick").is_some()) {
        return Err("--neutral and --pick are for the value-rank strategies".into());
    }
    let sector_mode = opt(args, "--neutral").or(weekly.then_some("sector"));
    let cost_bp: f64 = opt(args, "--cost-bp").map_or(Ok(10.0), |v| v.parse().map_err(|_| format!("bad number for --cost-bp: '{v}'")))?;
    if !(0.0..=1000.0).contains(&cost_bp) {
        return Err("--cost-bp is 0 to 1000".into());
    }
    let paths: usize = opt(args, "--paths").map_or(Ok(300), |v| v.parse().map_err(|_| format!("--paths '{v}': a whole number")))?;
    if paths < 100 {
        return Err(format!("--paths {paths}: 100 or more"));
    }
    let seed: u64 = opt(args, "--seed").map_or(Ok(7), |v| v.parse().map_err(|_| format!("--seed '{v}': a whole number")))?;
    let start = day_of(args, "--start")?.ok_or("--start is needed")?;
    let poisons = poison_days(args)?;
    let signal = Signal::parse(opt(args, "--signal").unwrap_or("p50_ratio"))?;
    let shuffle: Option<u64> = opt(args, "--shuffle").map(|v| v.parse().map_err(|_| format!("--shuffle '{v}': a whole number"))).transpose()?;
    if !is_vr && (opt(args, "--signal").is_some() || shuffle.is_some()) {
        return Err("--signal and --shuffle are for the value-rank strategies".into());
    }
    if signal != Signal::P50Ratio && opt(args, "--panel").is_none() {
        return Err(format!("--signal {} needs --panel (the ratios are columns of the panel)", signal.name()));
    }
    let panel_path = opt(args, "--panel").map(PathBuf::from);
    if panel_path.is_some() && (!is_vr || !poisons.is_empty()) {
        return Err("--panel is for the value-rank strategies, and not with --poison-check (a poison run must compute the models)".into());
    }

    // A run with no hypothesis file: the registered windows are checked before any price or model value is read.
    let asked_end = day_of(args, "--end")?;
    let permit = match &hyp {
        Some(_) => None,
        None => Some(harness::guard_windows(repo, Scope::Strategy(strategy), start, asked_end.map_or(LastDay::Open, LastDay::Asked), args)?),
    };

    // `--live-closes`: the files of the run are checked before the record, and the run-time read comes after the guard and the record.
    if live_on {
        let files: Vec<&str> = ["--trades", "--out", "--holdings"].iter().filter_map(|x| opt(args, x)).collect();
        crate::market::live_closes::refuse_tracked_output(&cache, &files)?;
    }
    // Each registered window that this run reads gets a record BEFORE the first price is read (also a run that fails leaves it).
    let explore_reads: Vec<harness::ExploreRead> = permit.as_ref().map(|p| p.reads.clone()).unwrap_or_default();
    let mut explore_files: Vec<String> = Vec::new();
    let mut explore_incomplete: Option<String> = None;
    if let Some(permit) = permit.as_ref().filter(|p| !p.reads.is_empty()) {
        explore_incomplete = harness::history_state(repo);
        let (code, dirty) = harness::code_state(repo);
        let run = serde_json::json!({
            "code": { "commit": code, "dirty": dirty },
            "run": { "start": mapcheck::dates::format(start), "end": permit.known_end(asked_end).map(mapcheck::dates::format) },
            "strategy": strategy,
            "command": harness::log_args(repo, given),
            "store": "<store>",
            "history_incomplete": explore_incomplete,
        });
        explore_files = harness::record_window_reads(repo, permit, &harness::utc_stamp(harness::now_secs()), &run)?;
    }
    let live = if live_on { Some(read_live(repo, args, &cache)?) } else { None };
    let live_text = live.as_ref().map(|s| s.text()).unwrap_or_default();

    let t0 = std::time::Instant::now();
    let Inputs { tickers, raw, prices, universe_text, .. } = load_inputs(args, &cache)?;
    let (end, cut_note) = match asked_end {
        Some(d) => (d, None),
        None => {
            let last = prices.0["SPY"].last().map(|x| x.0).ok_or("SPY has no prices")?;
            match &permit {
                Some(p) => p.open_end(last),
                None => (last, None),
            }
        }
    };
    let cfg = Config { start, end, rebalance, cost_bp };
    let late = tickers.iter().filter(|t| prices.0.get(*t).and_then(|s| s.first()).is_some_and(|f| f.0 > start)).count();

    // What a value-rank run needs besides the prices (loaded once; the poison runs use the same).
    let table_file = table_file_of(repo, args);
    let vr = if is_vr { Some(load_vr_parts(repo, args, &cache, &tickers)?) } else { None };
    let index = if vr.is_some() { index_from_cache(&cache) } else { None };
    let index_note = if vr.is_some() { index_warning(raw["SPY"].len(), index.is_some()) } else { None };
    if let Some(w) = &index_note {
        eprint!("{w}");
    }

    // The panel: the key is checked before any work and before the log record.
    let spy_days: Vec<i64> = prices.0["SPY"].iter().map(|x| x.0).collect();
    let rebalance_set: Vec<i64> = super::rebalance_days(&spy_days.iter().copied().filter(|d| *d >= start && *d <= end).collect::<Vec<_>>(), start, end, rebalance);
    let panel: Option<super::panel::Loaded> = match &panel_path {
        None => None,
        Some(f) => {
            let tickers_sha = harness::sha256_hex(universe_text.as_deref().ok_or("--panel needs --tickers-file (the panel is tied to its hash)")?.as_bytes());
            let now = super::panel::Provenance::current(&cache).with_live_closes(live_on);
            let want = super::panel::Want {
                tickers_sha256: tickers_sha,
                table_sha256: std::fs::read(&table_file).map(|b| harness::sha256_hex(&b)).unwrap_or_else(|_| "none".into()),
                paths,
                seed,
                start,
                end,
            };
            let loaded = super::panel::load_for_backtest(f, &now, &want, &spy_days, &rebalance_set)?;
            if let Some(t) = loaded.universe.iter().find(|t| !tickers.contains(t)) {
                return Err(format!("the panel has the ticker {t}, which has no price file in this run: the panel does not match the store"));
            }
            if loaded.rustc != super::panel::RUSTC {
                eprintln!("WARNING: the panel was built with {}, this binary with {}: the last digits of a score can differ.", loaded.rustc, super::panel::RUSTC);
            }
            eprintln!("panel: {} ({} days, {} tickers); no model is run", f.display(), loaded.scores.len(), loaded.universe.len());
            Some(loaded)
        }
    };

    // The record of the run is written BEFORE the first result exists: a run that stops leaves its trace (a counted variant).
    let (code, dirty) = harness::code_state(repo);
    let mut start_record = serde_json::Value::Null;
    let mut state: Option<(PathBuf, harness::Counts, bool, bool, Vec<String>, i64)> = None;
    if let Some((hy, proof)) = &hyp {
        let res = harness::resolve(repo, hy)?;
        let counts = harness::count_runs(repo, hy, &res);
        let read = harness::oos_read(end, res.window_start);
        let (clean, why) = harness::oos_clean(hy, &res.window_id, &counts.earlier_reads, &counts.exploratory_dates, is_vr);
        let (store, store_dirty) = harness::store_state(&cache);
        let stamp = harness::utc_stamp(harness::now_secs());
        let hash_of = |p: &Path| std::fs::read(p).ok().map(|b| harness::sha256_hex(&b));
        let table_json = is_vr.then(|| {
            serde_json::json!({
                "file": harness::rel_path(repo, &table_file.to_string_lossy()), "sha256": hash_of(&table_file),
                "fit_window": "all fiscal years of the data store at the table date (2026-11-19), through 2025: in-sample for any window from 2023 on",
            })
        });
        start_record = serde_json::json!({
            "schema": 2,
            "scope_label": harness::SCOPE_LABEL,
            "status": "started",
            "id": hy.id,
            "strategy": hy.strategy,
            "family": res.family,
            "parent": hy.parent,
            "ancestors": res.chain,
            "run_time_utc": stamp,
            "labels": { "universe": harness::UNIVERSE_LABEL, "prices": harness::PRICE_LABEL },
            "code": { "commit": code, "dirty": dirty },
            "build": { "commit": harness::BUILD_COMMIT, "dirty": harness::BUILD_DIRTY, "is_head": !harness::BUILD_COMMIT.is_empty() && code.as_deref() == Some(harness::BUILD_COMMIT) },
            "store": { "commit": store, "dirty": store_dirty },
            "hypothesis": {
                "file": proof.path, "sha256": proof.sha256, "commit": proof.commit, "commit_time": proof.commit_time,
                "registered": hy.date, "universe": hy.universe, "universe_sha256": universe_text.as_ref().map(|t| harness::sha256_hex(t.as_bytes())),
                "params": hy.params, "text": hy.hypothesis, "success": hy.success, "prior_variants": hy.prior_variants,
            },
            "oos_read": read,
            "oos_clean": clean,
            "oos": { "window_start": mapcheck::dates::format(res.window_start), "window_owner": res.window_id, "reasons_not_clean": why },
            "variant_count": {
                "hypothesis": counts.variants_id(), "family": counts.variants_family(),
                "logged_runs_hypothesis": counts.n_id, "logged_runs_family": counts.n_family,
                "prior_variants_hypothesis": counts.prior_id, "prior_variants_family": counts.prior_family,
            },
            "table": table_json,
            "config": {
                "command": harness::log_args(repo, given), "effective_arguments": harness::log_args(repo, args), "store": "<store>",
                "start": mapcheck::dates::format(start), "end": mapcheck::dates::format(end), "rebalance": format!("{rebalance:?}"),
                "cost_bp": cost_bp, "hold": hold, "paths": paths, "seed": seed, "n_tickers": tickers.len(), "panel_sha256": panel.as_ref().map(|p| p.sha256.clone()), "signal": signal.name(), "shuffle": shuffle,
                "poison_check_days": poisons.iter().map(|p| p.0.clone()).collect::<Vec<_>>(),
            },
        });
        let path = harness::write_started(repo, &hy.id, &stamp, &start_record)?;
        eprintln!("run log started: {} (no result is printed before the run ends)", harness::rel_path(repo, &path.to_string_lossy()));
        state = Some((path, counts, read, clean, why, res.window_start));
    }

    let work = || -> Result<Body, String> {
        // One run of the strategy on the given closes. `poison`: the day from which each fact is multiplied by a factor of its ticker.
        let run_with = |raw: &BTreeMap<String, Vec<(String, f64)>>, prices: &Prices, index: Option<&[(String, f64)]>, poison: Option<&str>, cfg: &Config| -> Result<RunOut, String> {
            match (strategy, &vr) {
                ("momentum", _) => Ok((super::run_mode(prices, &tickers, &Momentum, cfg, hold)?, None, tickers.clone(), None)),
                ("value-rank" | "value-rank-weekly", Some(p)) => {
                    let (years, universe) = match &panel {
                        Some(pl) => (BTreeMap::new(), pl.universe.clone()),
                        None => value_rank_years(p, &cache, &tickers, start, poison),
                    };
                    if poison.is_none() {
                        eprintln!("value-rank: {} of {} tickers have SEC facts with the standard template", universe.len(), tickers.len());
                    }
                    let params = RetParams { table: &p.table, fade: &p.fade, rules: &p.rules, curves: p.curves.as_ref(), index: None, lag: 100, paths, seed };
                    let sectors = sector_map(&cache, &universe, sector_mode)?;
                    let s = ValueRank { years, series: raw, index, params, scored: Default::default(), signals: Default::default(), sectors, pick, panel: panel.as_ref().map(|pl| pl.scores.clone()), signal, shuffle };
                    let n = universe.len();
                    // the strategy and the matched benchmark (the same scores and filters, all scored names with equal weight; none in a poison run): one call, one cfg and one hold
                    let (report, matched) = s.strategy_and_matched(weekly, poison.is_none(), prices, &universe, cfg, hold)?;
                    Ok((report, Some(n), universe, matched))
                }
                (x, _) => Err(format!("unknown strategy '{x}': value-rank, value-rank-weekly or momentum")),
            }
        };
        beta_reset();
        if let Some(pl) = &panel {
            // the dropped betas of the days of this run, counted at the build of the panel (the same count as a run with the models)
            beta_add(rebalance_set.iter().map(|d| pl.beta_by_day.get(d).copied().unwrap_or(0)).sum());
        }
        let (report, n_scored, universe, ew_matched) = run_with(&raw, &prices, index.as_deref(), None, &cfg)?;
        // one line for the run (the poison runs below are not counted)
        let beta_note = if is_vr { format!("{}{}", index_note.as_deref().unwrap_or_default(), beta_warning(index.is_none()).unwrap_or_default()) } else { String::new() };
        // the equal-weight lines run in the same mode as the strategy (with --hold: no rebalance of the held names)
        let ew = super::run_mode(&prices, &tickers, &EqualWeight, &cfg, hold)?;
        // the equal-weight line on the scored names (the same list as the strategy chooses from); for momentum it is the whole list
        let ew_scored = if universe.len() == tickers.len() && ew_matched.is_none() { None } else { Some(super::run_mode(&prices, &universe, &EqualWeight, &cfg, hold)?) };
        let info = Info { n_tickers: tickers.len(), n_scored, late, seconds: t0.elapsed().as_secs_f64() };
        // the headline line: the date-matched equal weight (value-rank); the whole list for momentum
        let ew_head = ew_matched.as_ref().unwrap_or(&ew);
        let benches = Benches { matched: ew_matched.as_ref(), scored: ew_scored.as_ref(), whole: &ew };
        let placebo = shuffle.map_or(String::new(), |sd| format!("PLACEBO (shuffle {sd}): the score values are permuted across the scored tickers on each rebalance day; the rank has no information, so this result is noise, not a strategy.\n"));
        let cut = cut_note.as_ref().map_or(String::new(), |l| format!("{l}\n"));
        let mut out = headed(&format!("{live_text}{cut}{placebo}{}{beta_note}{}", vr.as_ref().map_or("", |p| p.split_note.as_str()), render(&report, &benches, &cfg, given, &info)));

        let (zero, two) = harness::cost_levels(&prices, &universe, &report, &cfg, hold)?;
        let mut h = String::new();
        let _ = writeln!(h, "\nRUN HARNESS");
        let _ = writeln!(h, "{}; {}", harness::UNIVERSE_LABEL, harness::PRICE_LABEL);
        let (store_commit, store_dirty) = harness::store_state(&cache);
        let tickers_file = opt(args, "--tickers-file").map(|f| harness::rel_path(repo, f));
        let tickers_read = universe_text.as_ref().map(|t| read_tickers(t).len());
        let na = || "n/a".to_string();
        let _ = writeln!(
            h,
            "inputs: tickers file {} ({} tickers read, {} with a price file, {} scored); store commit {}{}; start asked {}; signal {}; shuffle {}",
            tickers_file.clone().unwrap_or("none (the tickers of the cache)".to_string()),
            tickers_read.map_or_else(na, |n| n.to_string()),
            tickers.len(),
            n_scored.map_or_else(na, |n| n.to_string()),
            store_commit.as_deref().map_or("unknown", |c| c.get(..8).unwrap_or(c)),
            if store_dirty == Some(true) { " (dirty)" } else { "" },
            mapcheck::dates::format(start),
            signal.name(),
            shuffle.map_or("none".to_string(), |s| s.to_string())
        );
        let _ = writeln!(h, "costs (the same strategy, the same target weights and dates; cost {cost_bp} bp is 1x):");
        for (name, r) in [("cost 0x", &zero), ("cost 1x", &report), ("cost 2x", &two)] {
            let _ = writeln!(h, "{}", perf_line(name, &r.fund));
        }
        let _ = writeln!(h, "{}", harness::cost_note(&zero, &report, ew_head.fund.annual));
        match &ew_scored {
            Some(e) => {
                let _ = writeln!(h, "{}  (equal weight on the whole list of {} tickers; the headline equal-weight line is ew-matched)", perf_line("ew-whole-list", &ew.fund), tickers.len());
                let _ = writeln!(h, "excess annual return against the ew-scored line (all names ever scored): {:+.2}%", 100.0 * (report.fund.annual - e.fund.annual));
            }
            None => {
                let _ = writeln!(h, "the equal-weight line is of the whole list, which is also the scored list ({} tickers)", tickers.len());
            }
        }
        let risk_of = |r: &Report| super::risk::risk(r);
        let risk = risk_of(&report);
        let bench_risk = {
            let b = Report { nav: report.bench.clone(), invested: report.bench.clone(), ..report.clone() };
            risk_of(&b)
        };
        if let Some(k) = &risk {
            h.push_str(&super::risk::render(k, bench_risk.as_ref()));
        }
        let (n_trials, trials_from) = match &state {
            Some((_, counts, ..)) => (counts.variants_family(), format!("variants of the family {} from the run log and the prior variants; the Sharpe ratios of {} earlier logged runs give the variance", start_record["family"].as_str().unwrap_or("?"), counts.family_sharpes.len())),
            None => (1, "exploratory run: not counted in a log, so one trial; the value is the probabilistic Sharpe ratio, not a control for the search".to_string()),
        };
        let trial_srs = state.as_ref().map(|s| s.1.family_sharpes.clone()).unwrap_or_default();
        let dsr = super::risk::dsr(&super::risk::daily_returns(&report.nav), n_trials, &trial_srs);
        match &dsr {
            Some(d) => h.push_str(&super::risk::render_dsr(d, &trials_from, state.is_some())),
            None => h.push_str("deflated Sharpe ratio: not defined (fewer than 3 daily returns or no variance)\n"),
        }
        match (&hyp, &state) {
            (Some((hy, _)), Some((_, counts, read, clean, why, window))) => {
                let _ = writeln!(h, "hypothesis {} (registered {}), prior variants {}; out-of-sample window from {}", hy.id, hy.date, hy.prior_variants.unwrap_or(0), mapcheck::dates::format(*window));
                if let Some(s) = &hy.success {
                    let _ = writeln!(h, "success criterion (written before the run): {s}");
                }
                let _ = writeln!(h, "oos-read: {read}");
                let _ = writeln!(h, "oos_clean: {clean}");
                for w in why {
                    let _ = writeln!(h, "  - not clean: {w}");
                }
                if *read {
                    let _ = writeln!(h, "WARNING: the run ends on or after the start of the out-of-sample window ({}): it reads the window. Do not tune on this result.", mapcheck::dates::format(*window));
                }
                let _ = writeln!(
                    h,
                    "runs of this hypothesis: {} (prior variants {} + {} logged {}, this run included); runs of family {}: {} (prior {} + {} logged {} of all ids, git history included)",
                    counts.variants_id(),
                    counts.prior_id,
                    counts.n_id,
                    if counts.n_id == 1 { "run" } else { "runs" },
                    start_record["family"].as_str().unwrap_or("?"),
                    counts.variants_family(),
                    counts.prior_family,
                    counts.n_family,
                    if counts.n_family == 1 { "run" } else { "runs" }
                );
            }
            _ => {
                let _ = writeln!(h, "exploratory run: no hypothesis file, not usable for a decision (not counted as a variant)");
                if !explore_reads.is_empty() {
                    let names: Vec<String> = explore_reads.iter().map(|r| format!("'{}' (window of '{}' from {})", r.id, r.window_id, mapcheck::dates::format(r.window_start))).collect();
                    let _ = writeln!(h, "WARNING: this exploratory run reads the out-of-sample window of {}: not counted as a variant; the window is not clean after this read", names.join(", "));
                    for p in &explore_files {
                        let _ = writeln!(h, "window read recorded: {p} (commit it with your work)");
                    }
                    if let Some(why) = &explore_incomplete {
                        let _ = writeln!(h, "WARNING: the git history is incomplete ({why}): the counts and the earlier reads of this window may be too low (history_incomplete in the record)");
                    }
                }
            }
        }
        if harness::BUILD_COMMIT.is_empty() {
            let _ = writeln!(h, "WARNING: the commit of the build is unknown.");
        } else if code.as_deref() != Some(harness::BUILD_COMMIT) {
            let _ = writeln!(h, "WARNING: this binary was built from commit {}, not from HEAD {}.", harness::BUILD_COMMIT, code.as_deref().unwrap_or("?"));
        }
        if dirty {
            let _ = writeln!(h, "WARNING: the code has changes that are not committed (code_dirty).");
        }
        let (mut poison_lines, mut poison_error) = (Vec::new(), None);
        for (day, pd) in &poisons {
            let line = if !report.targets.iter().any(|(d, _)| d == pd) {
                poison_error = Some(format!("{day} is not a rebalance day of the run"));
                format!("poison check {day}: FAIL: {day} is not a rebalance day of the run (use the first trading day of a month)")
            } else {
                let poisoned_raw: BTreeMap<String, Vec<(String, f64)>> = raw.iter().map(|(t, s)| (t.clone(), harness::poison_series(s, day, t))).collect();
                let poisoned_index = index.as_ref().map(|s| harness::poison_series(s, day, "SPY"));
                let pcfg = Config { end: *pd, ..cfg.clone() };
                let result = run_with(&poisoned_raw, &Prices::from_raw(&poisoned_raw), poisoned_index.as_deref(), Some(day), &pcfg).and_then(|(p, _, _, _)| harness::poison_compare(&report, &p, *pd));
                match result {
                    Ok(n) => format!("poison check {day}: PASS ({n} rebalances up to {day}, the day included, identical; closes and facts from {day} on were changed)"),
                    Err(e) => {
                        poison_error.get_or_insert(e.clone());
                        format!("poison check {day}: FAIL: {e}")
                    }
                }
            };
            let _ = writeln!(h, "{line}");
            poison_lines.push(line);
        }
        if !poison_lines.is_empty() {
            let _ = writeln!(h, "{}", harness::POISON_NOT_COVERED);
        }
        out.push_str(&h);
        let mut breaches: Vec<&str> = Vec::new();
        if poison_error.is_some() {
            breaches.push("poison_failed");
        }
        if state.as_ref().is_some_and(|s| s.2) {
            breaches.push("oos_read");
        }
        if !explore_reads.is_empty() {
            breaches.push("registered_window_read");
        }
        if dirty {
            breaches.push("code_dirty");
        }
        let gate = gate_for_run(&breaches, &report, &benches, risk.as_ref().map(|k| 100.0 * k.drawdown.depth), risk.as_ref().map(|k| 100.0 * k.cvar95), n_trials, (dsr.as_ref().map(|d| d.prob), state.is_some()), signal.name(), shuffle);
        let level = |r: &Report| harness::perf_json(&r.fund);
        let results = serde_json::json!({
            "scope_label": harness::SCOPE_LABEL,
            "inputs": { "tickers_file": tickers_file, "tickers_read": tickers_read, "tickers_with_prices": tickers.len(), "scored": n_scored, "store_commit": store_commit, "store_dirty": store_dirty, "start": mapcheck::dates::format(start), "signal": signal.name(), "shuffle": shuffle },
            "cost_0x": level(&zero), "cost_1x": level(&report), "cost_2x": level(&two),
            "spy": harness::perf_json(&report.bench_perf), "equal_weight_whole_list": harness::perf_json(&ew.fund),
            "turnover_total": report.turnover_total, "cost_total": report.cost_total,
            "equal_weight_matched": ew_matched.as_ref().map(|e| harness::perf_json(&e.fund)),
            "equal_weight_scored": ew_scored.as_ref().map(|e| harness::perf_json(&e.fund)),
            "risk": risk.as_ref().map(super::risk::json), "risk_spy": bench_risk.as_ref().map(super::risk::json),
            "deflated_sharpe": dsr.as_ref().map(|d| super::risk::dsr_json(d, state.is_some())),
            "n_scored": n_scored, "first_position": report.dates.first().map(|d| mapcheck::dates::format(*d)),
            "rebalances": report.rebalances, "trades": report.trades.len(),
        });
        // the equal-weight line of the list, on the dates of the strategy (empty where it has no value on that date)
        let ew_at: BTreeMap<i64, f64> = ew.dates.iter().copied().zip(ew.nav.iter().copied()).collect();
        let mut series_csv = String::from("date,portfolio,spy,equal_weight\n");
        for k in 0..report.dates.len() {
            let e = ew_at.get(&report.dates[k]).map_or(String::new(), |v| format!("{v:.6}"));
            let _ = writeln!(series_csv, "{},{:.6},{:.6},{e}", mapcheck::dates::format(report.dates[k]), report.nav[k], report.bench[k]);
        }
        // the target weights of each rebalance date: the one copy is `Report::targets`
        let mut holdings_csv = String::from("date,ticker,weight\n");
        for (d, w) in &report.targets {
            for (t, x) in w {
                let _ = writeln!(holdings_csv, "{},{t},{x:.6}", mapcheck::dates::format(*d));
            }
        }
        Ok(Body { out, results, poison_lines, poison_error, trades_csv: harness::trades_csv(&report.trades, None), series_csv, holdings_csv, gate })
    };
    let outcome = work();

    // The same file gets the final record; then the result is printed.
    let finish = |extra: serde_json::Value| -> Result<(), String> {
        let Some((path, ..)) = &state else { return Ok(()) };
        let mut rec = start_record.clone();
        if let (Some(r), Some(e)) = (rec.as_object_mut(), extra.as_object()) {
            r.extend(e.clone());
        }
        harness::finalize(path, &rec)
    };
    match outcome {
        Err(e) => {
            if let Err(f) = finish(serde_json::json!({ "status": "failed", "error": e })) {
                eprintln!("fa: the run log: {f}");
            }
            Err(e)
        }
        Ok(b) => {
            let mut text = b.out.clone();
            if let Some((path, ..)) = &state {
                let _ = writeln!(text, "run log ({}): {}", if b.poison_error.is_some() { "failed" } else { "done" }, harness::rel_path(repo, &path.to_string_lossy()));
            }
            // The files come first: a write error leaves the log "failed", not "done".
            let mut files = Vec::new();
            if let Some(path) = opt(args, "--trades") {
                files.push((path, &b.trades_csv));
                let _ = writeln!(text, "trades written to {path}");
            }
            if let Some(path) = opt(args, "--out") {
                files.push((path, &b.series_csv));
            }
            if let Some(path) = opt(args, "--holdings") {
                files.push((path, &b.holdings_csv));
            }
            if let Some(e) = files.iter().find_map(|(p, t)| write_new(p, t).err()) {
                if let Err(f) = finish(serde_json::json!({ "status": "failed", "error": e })) {
                    eprintln!("fa: the run log: {f}");
                }
                return Err(e);
            }
            let status = if b.poison_error.is_some() { "failed" } else { "done" };
            text.push_str(&b.gate);
            publish(
                || {
                    finish(serde_json::json!({
                        "status": status, "results": b.results, "poison_checks": b.poison_lines, "poison_error": b.poison_error,
                        "poison_not_covered": (!b.poison_lines.is_empty()).then_some(harness::POISON_NOT_COVERED),
                    }))
                },
                &text,
                &mut |t| print!("{t}"),
            )?;
            match b.poison_error {
                Some(e) => Err(format!("poison check failed: {e}")),
                None => Ok(()),
            }
        }
    }
}

/// The machine line at the end of stdout. BREACH when a check of the harness fails (a poison check, a read of the out-of-sample
/// window, code with changes that are not committed); otherwise OK. OK is not a pass of the result: it says that no check of the
/// harness failed. Units are in the keys.
fn gate_line(breaches: &[&str], excess_pct_yr: f64, maxdd_pct: Option<f64>, cvar95_pct_day: Option<f64>, trials: usize, psr_or_dsr: (Option<f64>, bool), extra: &str) -> String {
    let (psr_or_dsr, deflated) = psr_or_dsr;
    let f = |x: Option<f64>, d: usize| x.map_or("nan".to_string(), |v| format!("{v:.d$}"));
    format!(
        "GATE: {} breaches={} excess_pct_yr={:.2} maxdd_pct={} cvar95_pct_day={} trials={} psr_or_dsr={} psr_or_dsr_kind={} scope=today_members_price_returns{}\n",
        if breaches.is_empty() { "OK" } else { "BREACH" },
        if breaches.is_empty() { "none".to_string() } else { breaches.join(",") },
        excess_pct_yr,
        f(maxdd_pct, 2),
        f(cvar95_pct_day, 2),
        trials,
        f(psr_or_dsr, 3),
        if deflated { "dsr" } else { "psr" },
        extra
    )
}

/// The GATE line of a run. The excess is against the headline line: `matched` if it exists, else the whole list. The last fields name
/// the signal, the shuffle seed and the benchmark; value-rank-weekly has the label `weekly_ramp_not_in_bench=1` (item 15 of the model page).
#[allow(clippy::too_many_arguments)]
fn gate_for_run(breaches: &[&str], r: &Report, b: &Benches, maxdd_pct: Option<f64>, cvar95_pct_day: Option<f64>, trials: usize, psr_or_dsr: (Option<f64>, bool), signal: &str, shuffle: Option<u64>) -> String {
    let head = b.matched.unwrap_or(b.whole);
    let weekly = if b.matched.is_some() && r.strategy == "value-rank-weekly" { " weekly_ramp_not_in_bench=1" } else { "" };
    let extra = format!(" signal={signal} shuffle={} bench={}{weekly}", shuffle.map_or("none".to_string(), |s| s.to_string()), if b.matched.is_some() { "ew_matched" } else { "ew_whole_list" });
    gate_line(breaches, 100.0 * (r.fund.annual - head.fund.annual), maxdd_pct, cvar95_pct_day, trials, psr_or_dsr, &extra)
}

/// The warning for a short SPY price file: `index_from_cache` drops a file with fewer than 520 rows, and a run whose beta is
/// then default (or taken from the trading file) can look like a look-ahead in a truncation test. None if the file is long enough.
fn index_warning(spy_rows: usize, index_used: bool) -> Option<String> {
    (spy_rows < 520).then(|| {
        let what = if index_used { "the market index comes from the trading file SPY_1d.csv instead (a different source)" } else { "no market index is used: the beta is the default in every model of this run" };
        format!("WARNING: the SPY price file has {spy_rows} rows (fewer than 520): the price cache of SPY is not used as the market index; {what}. A test on a truncated store changes the beta for this reason, not by a look-ahead.\n")
    })
}

/// The text of a result with the scope label as its first line.
fn headed(rest: &str) -> String {
    format!("{}\n{rest}", harness::SCOPE_LABEL)
}

/// Counts for the header of the output.
pub struct Info {
    pub n_tickers: usize,
    /// value-rank: the tickers that have SEC facts with the standard template (the rest cannot be scored).
    pub n_scored: Option<usize>,
    /// Tickers whose first price is after the start day.
    pub late: usize,
    pub seconds: f64,
}

/// The minimum, the median (the upper one for an even count) and the maximum of a list of counts.
fn spread(v: &[usize]) -> Option<(usize, usize, usize)> {
    let mut s = v.to_vec();
    s.sort_unstable();
    Some((*s.first()?, s[s.len() / 2], *s.last()?))
}

/// One run of the strategy: the report, the scored count, the universe and the matched equal-weight report.
type RunOut = (Report, Option<usize>, Vec<String>, Option<Report>);

/// The equal-weight lines of a run. `matched`: the names scored on each date (the headline of a value-rank run). `scored`: the
/// names scored on any date. `whole`: the whole list. For momentum only `whole` exists and it is the headline.
pub struct Benches<'a> {
    pub matched: Option<&'a Report>,
    pub scored: Option<&'a Report>,
    pub whole: &'a Report,
}

pub fn render(r: &Report, b: &Benches, cfg: &Config, args: &[String], info: &Info) -> String {
    let day = |d: Option<&i64>| d.map_or(String::new(), |d| mapcheck::dates::format(*d));
    let mut t = String::new();
    let _ = writeln!(t, "PORTFOLIO BACKTEST: {}. Command: fa portfolio backtest {}", r.strategy, args.join(" "));
    let table = if r.strategy.starts_with("value-rank") { " The parameter table is in-sample (estimated on all years)." } else { "" };
    let _ = writeln!(
        t,
        "WARNING: the ticker list is today's list (survivorship, index addition): the result is too good. Price returns, no dividends.{table} A test, not a forecast."
    );
    let _ = writeln!(
        t,
        "{} tickers{}; {} of them have the first price after the start day; start asked {}, first position {}, last day {} ({:.1} years); {} rebalances ({:?}); cost {} bp on each traded value; {} target weights dropped (no fresh close); {} positions sold at a stale close; {:.1} s",
        info.n_tickers,
        info.n_scored.map_or(String::new(), |n| format!(" ({n} scored: SEC facts with the standard template)")),
        info.late,
        mapcheck::dates::format(cfg.start),
        day(r.dates.first()),
        day(r.dates.last()),
        r.years(),
        r.rebalances,
        cfg.rebalance,
        cfg.cost_bp,
        r.skipped,
        r.stale_sales,
        info.seconds
    );
    let _ = writeln!(t, "{}", perf_line(&r.strategy, &r.fund));
    let _ = writeln!(t, "{}", perf_line("SPY", &r.bench_perf));
    let ew = b.matched.unwrap_or(b.whole);
    match b.matched {
        Some(m) => {
            let _ = writeln!(t, "{}  (HEADLINE: equal weight over all names scored on each date, same filters, costs, calendar and hold mode as the strategy; first position {})", perf_line("ew-matched", &m.fund), day(m.dates.first()));
            if let Some(s) = b.scored {
                let _ = writeln!(t, "{}  (first position {})", perf_line("ew-scored (all names ever scored)", &s.fund), day(s.dates.first()));
                let _ = writeln!(t, "cost of the model filters: ew-matched minus ew-scored = {:+.2} %/yr", 100.0 * (m.fund.annual - s.fund.annual));
            }
            let _ = writeln!(t, "{}", perf_line("ew-whole-list", &b.whole.fund));
        }
        None => {
            let _ = writeln!(t, "{}  (headline; same costs, same dates rule; first position {})", perf_line("ew-whole-list", &b.whole.fund), day(b.whole.dates.first()));
        }
    }

    let _ = writeln!(
        t,
        "turnover (one way, sum of the rebalances) {:.2}, {:.2} a year; total cost {:.2}% of the start value ({:.2}% a year)",
        r.turnover_total,
        r.turnover_total / r.years(),
        100.0 * r.cost_total,
        100.0 * r.cost_total / r.years()
    );
    let _ = writeln!(t, "days with no position (cash): {} of {} days ({:.0}%)", r.cash_days, r.dates.len(), 100.0 * r.cash_days as f64 / r.dates.len().max(1) as f64);
    if let Some((lo, mid, hi)) = spread(&r.scored) {
        let _ = writeln!(t, "tickers scored at the rebalances: min {lo}, median {mid}, max {hi} ({} rebalances)", r.scored.len());
    }
    let _ = writeln!(
        t,
        "excess annual return against SPY: {:+.2}%; against the headline equal-weight line (ew-matched; the whole list for momentum): {:+.2}% (first position: {} for the strategy, {} for the equal-weight run; the two runs cover different spans if these dates differ)",
        100.0 * (r.fund.annual - r.bench_perf.annual),
        100.0 * (r.fund.annual - ew.fund.annual),
        day(r.dates.first()),
        day(ew.dates.first())
    );
    t.push('\n');
    if b.matched.is_some() && r.strategy == "value-rank-weekly" {
        let _ = writeln!(t, "NOTE: the weekly strategy starts with 3 of the scored names, fills over 13 weeks and sells each name after 91 days; ew-matched is fully invested in all scored names from the first day. The excess includes the ramp and the roll: it is not a measure of skill (model page, item 15).");
    }
    t.push_str(LIMITS);
    t.push('\n');
    t
}

#[cfg(test)]
mod tests {
    use super::{backtest, check_options, poison_days, publish, refuse_existing, spread, write_new, CALIBRATE_KNOWN, KNOWN};

    #[test]
    fn a_panel_is_refused_with_a_poison_check_and_with_a_strategy_that_is_not_value_rank() {
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        // both refusals come before any file is read: the panel file and the store do not exist
        let poison = backtest(&repo, &a(&["--strategy", "value-rank", "--start", "2020-01-02", "--panel", "no-such-panel.csv", "--poison-check", "2020-03-02"])).unwrap_err();
        assert!(poison.contains("--panel") && poison.contains("--poison-check"), "{poison}");
        let momentum = backtest(&repo, &a(&["--strategy", "momentum", "--start", "2020-01-02", "--panel", "no-such-panel.csv"])).unwrap_err();
        assert!(momentum.contains("--panel") && momentum.contains("value-rank"), "{momentum}");
        // control: the same arguments without --panel pass the option checks (the error comes later, from the missing store)
        let later = backtest(&repo, &a(&["--strategy", "momentum", "--start", "2020-01-02", "--cache", "no-such-store", "--tickers-file", "no-such-list.txt"])).unwrap_err();
        assert!(!later.contains("--panel"), "{later}");
    }

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_unknown_option_or_a_missing_value_is_an_error_before_any_work() {
        assert!(check_options(&a(&["--strategy", "momentum", "--start", "2018-01-01", "--hypothesis", "f.toml", "--trades", "t.csv", "--poison-check", "2022-03-01,2022-09-01"]), &KNOWN).is_ok());
        assert!(check_options(&a(&["--cost_bp", "99"]), &KNOWN).unwrap_err().contains("unknown option"));
        assert!(check_options(&a(&["--hypothesis=trading/hypotheses/x.toml", "--strategy", "momentum"]), &KNOWN).unwrap_err().contains("--hypothesis="));
        assert!(check_options(&a(&["--strategy"]), &KNOWN).unwrap_err().contains("needs a value"));
        assert!(check_options(&a(&["--strategy", "--start"]), &KNOWN).is_err());
        assert!(check_options(&a(&["momentum"]), &KNOWN).is_err());
        // the options of each command are its own
        assert!(check_options(&a(&["--neutral", "sector", "--pick", "bottom", "--holdings", "h.csv", "--rebalance", "weekly"]), &KNOWN).is_ok());
        assert!(check_options(&a(&["--ranks-out", "r.csv", "--stress-file", "s.csv"]), &CALIBRATE_KNOWN).is_ok());
        assert!(check_options(&a(&["--hypothesis", "f.toml"]), &CALIBRATE_KNOWN).is_err());
        assert!(check_options(&a(&["--ranks-out", "r.csv"]), &KNOWN).is_err());
    }

    #[test]
    fn the_result_is_written_only_after_the_log_is_closed() {
        use std::cell::RefCell;
        let order = RefCell::new(Vec::<String>::new());
        let ok = publish(|| { order.borrow_mut().push("finish".into()); Ok(()) }, "result", &mut |t| order.borrow_mut().push(format!("print {t}")));
        assert!(ok.is_ok());
        assert_eq!(*order.borrow(), ["finish", "print result"]);
        // a finish that fails: nothing is printed
        let order = RefCell::new(Vec::<String>::new());
        let e = publish(|| Err("disk full".to_string()), "result", &mut |t| order.borrow_mut().push(t.to_string()));
        assert_eq!(e, Err("disk full".to_string()));
        assert!(order.borrow().is_empty());
    }

    #[test]
    fn an_existing_output_file_is_refused_before_any_work() {
        let dir = std::env::temp_dir().join(format!("fa-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (have, missing) = (dir.join("have.csv"), dir.join("missing.csv"));
        std::fs::write(&have, "x").unwrap();
        let (h, m) = (have.to_string_lossy().into_owned(), missing.to_string_lossy().into_owned());
        for opt in ["--trades", "--out"] {
            assert!(refuse_existing(&a(&[opt, &h]), &["--trades", "--out"]).unwrap_err().contains("the file exists"));
            assert!(refuse_existing(&a(&[opt, &m]), &["--trades", "--out"]).is_ok());
        }
        assert!(refuse_existing(&a(&["--start", "2018-01-01"]), &["--trades", "--out"]).is_ok());
        // the writer does not replace a file either
        assert!(write_new(&h, "y").is_err());
        assert_eq!(std::fs::read_to_string(&have).unwrap(), "x");
        assert!(write_new(&m, "y").is_ok() && write_new(&m, "z").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_poison_days_are_a_list_of_dates() {
        assert_eq!(poison_days(&a(&["--poison-check", "2022-03-01,2022-09-01"])).unwrap().len(), 2);
        assert!(poison_days(&a(&["--poison-check", "2022-03-01,x"])).is_err());
        assert!(poison_days(&a(&[])).unwrap().is_empty());
    }

    #[test]
    fn the_weekly_strategy_needs_the_weekly_rebalance() {
        let repo = std::path::Path::new(".");
        for r in [&["--rebalance", "monthly"][..], &[][..]] {
            let mut v = vec!["--strategy", "value-rank-weekly", "--start", "2018-01-01"];
            v.extend_from_slice(r);
            let e = super::backtest(repo, &a(&v)).unwrap_err();
            assert!(e.contains("needs --rebalance weekly"), "{e}");
        }
    }

    #[test]
    fn a_missing_market_index_gives_one_warning_line() {
        let w = crate::dcf::auto_returns::beta_warning(true).unwrap();
        assert!(w.starts_with("WARNING") && w.matches('\n').count() == 1);
    }

    #[test]
    fn the_first_line_of_a_result_names_the_survivorship_and_the_missing_dividends() {
        let t = super::headed("PORTFOLIO BACKTEST\n");
        assert_eq!(t.lines().next(), Some("today's members (survivorship), price returns (no dividends)"));
    }

    #[test]
    fn the_gate_line_has_a_fixed_form() {
        let ok = super::gate_line(&[], -0.7, Some(-41.5), Some(-2.95), 1, (Some(0.985), false), "");
        assert_eq!(ok, "GATE: OK breaches=none excess_pct_yr=-0.70 maxdd_pct=-41.50 cvar95_pct_day=-2.95 trials=1 psr_or_dsr=0.985 psr_or_dsr_kind=psr scope=today_members_price_returns\n");
        let bad = super::gate_line(&["poison_failed", "code_dirty"], 1.0, None, None, 4, (None, true), "");
        assert_eq!(bad, "GATE: BREACH breaches=poison_failed,code_dirty excess_pct_yr=1.00 maxdd_pct=nan cvar95_pct_day=nan trials=4 psr_or_dsr=nan psr_or_dsr_kind=dsr scope=today_members_price_returns\n");
        assert!(ok.ends_with('\n') && ok.matches('\n').count() == 1);
        let named = super::gate_line(&[], -0.7, Some(-41.5), Some(-2.95), 1, (Some(0.985), false), " signal=fcf_yield shuffle=7 bench=ew_matched");
        assert!(named.ends_with("scope=today_members_price_returns signal=fcf_yield shuffle=7 bench=ew_matched\n") && named.matches('\n').count() == 1);
    }

    fn fixture_report(name: &str, annual: f64) -> super::Report {
        let p = super::super::Perf { total: 0.0, annual, vol: 0.0, max_drawdown: 0.0 };
        super::Report { strategy: name.into(), dates: vec![], nav: vec![], bench: vec![], rebalances: 1, turnover_total: 0.0, cost_total: 0.0, skipped: 0, stale_sales: 0, cash_days: 0, scored: vec![], targets: vec![], trades: vec![], invested: vec![], holdings: vec![], signals: vec![], fund: p, bench_perf: p }
    }

    #[test]
    fn the_gate_excess_uses_the_matched_line_when_it_exists_and_the_whole_list_if_not() {
        let (r, matched, scored, whole) = (fixture_report("value-rank", 0.15), fixture_report("m", 0.10), fixture_report("s", 0.12), fixture_report("w", 0.05));
        let b = super::Benches { matched: Some(&matched), scored: Some(&scored), whole: &whole };
        let g = super::gate_for_run(&[], &r, &b, None, None, 1, (None, false), "p50_ratio", None);
        assert!(g.contains("excess_pct_yr=5.00 ") && g.ends_with(" signal=p50_ratio shuffle=none bench=ew_matched\n"), "{g}");
        let b = super::Benches { matched: None, scored: None, whole: &whole };
        let g = super::gate_for_run(&[], &r, &b, None, None, 1, (None, false), "p50_ratio", Some(7));
        assert!(g.contains("excess_pct_yr=10.00 ") && g.ends_with(" shuffle=7 bench=ew_whole_list\n"), "{g}");
    }

    #[test]
    fn only_the_weekly_strategy_has_the_ramp_label_on_the_gate_line_and_the_note() {
        let (matched, whole) = (fixture_report("m", 0.10), fixture_report("w", 0.05));
        let b = super::Benches { matched: Some(&matched), scored: None, whole: &whole };
        let weekly = super::gate_for_run(&[], &fixture_report("value-rank-weekly", 0.15), &b, None, None, 1, (None, false), "p50_ratio", None);
        assert!(weekly.ends_with(" bench=ew_matched weekly_ramp_not_in_bench=1\n"), "{weekly}");
        let monthly = super::gate_for_run(&[], &fixture_report("value-rank", 0.15), &b, None, None, 1, (None, false), "p50_ratio", None);
        assert!(!monthly.contains("weekly_ramp"), "{monthly}");
        let cfg = super::Config { start: 0, end: 1, rebalance: super::Rebalance::Weekly, cost_bp: 10.0 };
        let info = super::Info { n_tickers: 1, n_scored: None, late: 0, seconds: 0.0 };
        let text = |name: &str| super::render(&fixture_report(name, 0.15), &b, &cfg, &[], &info);
        assert!(text("value-rank-weekly").contains("NOTE: the weekly strategy") && !text("value-rank").contains("NOTE: the weekly strategy"));
    }

    #[test]
    fn a_short_spy_file_gives_a_warning_and_a_long_one_none() {
        assert!(super::index_warning(519, false).unwrap().contains("519 rows") && super::index_warning(519, false).unwrap().contains("default"));
        assert!(super::index_warning(100, true).unwrap().contains("SPY_1d.csv"));
        assert_eq!(super::index_warning(520, true), None);
    }

    #[test]
    fn the_spread_of_the_scored_counts_is_min_median_max() {
        assert_eq!(spread(&[]), None);
        assert_eq!(spread(&[57, 93, 80]), Some((57, 80, 93)));
        assert_eq!(spread(&[0, 19]), Some((0, 19, 19)));
    }
}
