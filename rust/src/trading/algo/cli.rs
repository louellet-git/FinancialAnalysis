//! `fa algo run` and `fa algo replay`. The same engine and the same strategy run in both; only the source differs.
//!
//! Files, in `<repo>/data/processed/algo/<date>/`, with the sleeve in the name (G5: two sleeves can run in one folder):
//! `<strategy>-<sleeve>-inputs.jsonl` (each input that the live run read), `<strategy>-<sleeve>-journal.jsonl` and `<strategy>-<sleeve>-summary.json`.
//! A replay writes `<strategy>-<sleeve>-replay-journal.jsonl` and `<strategy>-<sleeve>-replay-summary.json`, so it never overwrites the live files;
//! it reads the inputs file of the sleeve, else the old `<strategy>-inputs.jsonl`. The sleeve is the one of `--instrument` (stock: spy-a, option:
//! spy-opt-b). The kill file `<repo>/data/processed/algo/STOP` stays one file: it stops every sleeve on that machine.

use super::demo::Demo;
use super::engine::{Config, Engine, Summary};
use super::option::{AlpacaOptionFeed, Instrument};
use super::paper;
use super::paper::Transport as _;
use super::source::{read_recorded, read_stored_bars, AlpacaQuotes, DataClient, Live, Next, QuoteFeed, Replay, Source};
use super::Strategy;
use crate::market::alpaca::{feed_from_env, ny_day, now_utc, Client, Keys};
use crate::trading::data::Store;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage:
  fa algo run --strategy demo [--symbol SPY] [--poll-secs N] [--stale-secs N] [--max-pos N] [--max-loss USD] [--spread-share X] [--latency-ms N] [--fee F] [--until HH:MM (default 15:55, the end of the session)] [--broker alpaca-paper [--instrument stock|option] [--send [--order-task NAME [--close-only]]]]
  fa algo admit <order-tasks.toml>
  fa algo report --date YYYY-MM-DD
  fa algo close --order-task NAME [--send [--after-kill]]
  fa algo gate
  fa algo targets --from-sleeve-csv FILE --written-by LOGIN --out FILE [--check-assets [--sleeve-capital USD]] [--excluded T1,T2 [--excluded-by LOGIN] [--excluded-on DATE]]
  fa algo replay --strategy demo --date YYYY-MM-DD [--symbol SPY] [--max-pos N] [--max-loss USD] [--spread-share X] [--latency-ms N] [--fee F] [--until HH:MM]
The simulator fills in memory. Without --broker the command sends no order. With --broker alpaca-paper it also makes LIMIT orders for the Alpaca PAPER account: 1 share (long only, day orders, the default --instrument stock), or with --instrument option 1 long SPY call to open (expiry nearest to 21 days inside 7 to 45 and not after the end of the task, strike nearest the money whose debit x 100 is at most 5% of the sleeve capital and which passes the quote tests, limit at the ask; the sell rule closes it with a limit at the bid; option prices are from the Alpaca indicative feed). `fa algo admit FILE` checks each task of FILE against trading/algo/envelope.toml (exit 0 all admitted, 1 any refused). A task can name a report form with report = \"PATH\" (schema 1, from --report-out of a backtest; a path from the repository root). Then the task is admitted only if the file is in the repository and parses, its check finds no fault, its strategy is the strategy of the task, code.dirty is false, it names a hypothesis and its verdict is pass. The same checks run at each --send start and each dry run with --order-task. fa algo close and a --close-only run do NOT check the report: a bad report never stops a close. The command prints one report: line for such a task. A task with no report does not change. `fa algo report --date D` reads the broker (GET only) and prints the risk report of that New York date; its last line is RISK PASS or RISK BREACH: <reasons>. `fa algo gate` (GET only, no order) prints what a start sees for each date since the first order, and compares it with trading/algo/gate-record.csv; its last line is GATE PASS (exit 0) or GATE BREACH: <reasons> (exit 1); run it before a change of the order code merges and on the evening before a start. A breach does not age: a breach of any date since the first order blocks each --send start until the file trading/algo/CLEARED-<date> of that date is on origin/main. At each --send start, and at each dry run with --order-task, the envelope is checked against the code (and the task against the envelope) before any key is read (the paper host, fixed in the code). With a paper broker a run does not start when the warm-up of the demo window cannot be read. Without --send that is a dry run: it prints and journals the order that it would send and makes no order request. --send needs ALPACA_PAPER_KEY_ID and ALPACA_PAPER_SECRET_KEY (only these). Run --send on the laptop or the order host: it needs the order host file outside the repo ($HOME/.config/fa/order-host, on Windows %APPDATA%\\fa\\order-host) whose first line is the host name of this machine; the refusal prints the one command that makes it. In a Claude Code or cloud session (a variable CLAUDECODE or CCR_*) --send is refused unless the command has --order-task NAME, the task is in trading/algo/order-tasks.toml, today is not after its end date, and --strategy, --symbol, --broker, --poll-secs and --until (at most its latest_until) are the approved ones. With --order-task each journal line is also printed to stdout with the prefix 'JOURNAL ', and a dry run reads the state at the broker with GET requests only. A file trading/algo/KILL in the repo folder (FA_REPO) stops every run at its start and at its next loop. At each start a --send run reads the state at the broker (the positions, our orders of today and their fills, the 1-month equity history) and a position that is not the net fill of our own orders refuses the start. Without the paper keys the start gate uses the New York hours rule (no request to the trading host; holidays are not known). A dry run reads the paper keys only for the clock call, when they are set; it never sends them anywhere else and never makes an order request. Each run first reads the Alpaca market clock and ends at once when the market is closed. Trading window (docs/QUALITY-STANDARDS.md section 8): by default the full session. No order before 09:35 New York, no order that opens or adds to a position from 15:45, nothing from 15:55; on an early-close day the last two times move with the close (15 and 5 minutes before it, from GET /v2/calendar, which each --send run reads at its start: it does not start without it). A task may have flat_at_close = true: the program then sells our position between 15:45 and 15:55 (limit at the bid). A task without latest_until gets 15:55; an earlier latest_until needs a window_reason. `fa algo close --order-task NAME --send` is a close by a person, by hand (never from a scheduled firing; --send never in a Claude Code or cloud session, and it needs the order host file): one SELL of the position of the sleeve of the task in its ledger (the stock: at most the sleeve's own shares; the option: a sell to close of the held call, or the shares that an exercise left in its ledger), never a buy, with a limit of at least the bid of a fresh quote that is not crossed, a day order with the client id fa-<date>-<sleeve>-close-<tag>-NNNN. It has the checks of a run (admission and the envelope before any key, the reconcile at the start, the journal of the sleeve) and may run after a sleeve stop, an account stop or an expiry, exercise or assignment notice; after a kill file only with --after-kill (the journal records it). It counts in the cap of the day; at the cap one closing order may still go (fa-<date>-<sleeve>-closecap-...; the report shows it as a note), a second one is refused. It waits for the fill (the order is cancelled after 30 s) and prints CLOSE FILLED, CLOSE NOT FILLED or CLOSE REFUSED: <reason>. Without --send it is a dry run (GET only) that prints what it would send. A manual close outside the program needs a row in trading/algo/adjustments.toml (read from origin/main; only Quality and Risk merges it). `fa algo run --strategy demo --symbol SPY --broker alpaca-paper --instrument option --send --order-task NAME --close-only` (with the poll and --until of the task) is the close-only firing of the option sleeve: it has every check of a --send run (kill files, admission, the envelope, the sleeve lock, the reconcile, the journal) except the breach start gate (it only lowers the risk; the result of the gate is printed), and it never sends an order that opens or adds (the code refuses it). It reads the sleeve: no call held prints 'close-only: the sleeve spy-opt-b holds no option' and exits 0; a call held and its close window of 6 e not open (it opens at 14:30, or 30 minutes before the deadline of an early close, of the trading day before the last trading day before the expiry) prints one line and exits 0; else it runs the gated program close of 6 e (one working day order, repriced every 5 minutes at most) until the call is closed or --until, and prints CLOSE FILLED, CLOSE NOT FILLED or CLOSE REFUSED: <reason> (exit 0 only for a fill). It sends no close while an order of the sleeve is open at the broker, and the first close of a day has the client id fa-<date>-<sleeve>-demo-<tag>-0000 in both the main loop and this run, so the broker refuses a second one.
Stop a run: create the file data/processed/algo/STOP
(in the repo folder; the run prints the full path). The loss stop is approximate: it checks each input, and the position closes at the next price.
The rate guard: each sleeve's process makes at most 60 requests a minute (trading/algo/envelope.toml, caps.max_requests_per_minute_per_sleeve); the Trading API allows 200 a minute for the account (docs/DATA-SOURCES.md), so the 3 known sleeves can run at the same time (3 x 60 = 180). An HTTP 429 (too many requests) is an API error: 3 in a row end the run.
A restart on the same day resets the max loss to 0. `fa algo` is outside the trading sleeves: a pipe test, no result is used for a decision.";

/// The free Alpaca plan allows 200 requests a minute for the whole account; each sleeve's process has 60 (S3, the envelope). The default poll
/// (2 s, 30 a minute) leaves half of it for the trading requests.
pub const DEFAULT_POLL_SECS: f64 = 2.0;
pub const MAX_REQUESTS_PER_MIN: f64 = paper::REQUESTS_PER_MIN_PER_SLEEVE as f64;

#[derive(Debug, Clone)]
pub struct Opts {
    pub strategy: String,
    pub symbol: String,
    pub date: Option<String>,
    pub poll_secs: f64,
    pub stale_secs: i64,
    pub max_pos: i64,
    pub max_loss: f64,
    pub spread_share: f64,
    pub latency_ms: i64,
    pub fee: f64,
    pub until: String,
    pub broker: Option<String>,
    pub send: bool,
    /// The name of an approved order task (`trading/algo/order-tasks.toml`).
    pub order_task: Option<String>,
    /// `stock` (step A, the default) or `option` (step B).
    pub instrument: Instrument,
    /// `--close-only`: a run that only sells the held call to close (control 6 e); it never sends an order that opens or adds.
    pub close_only: bool,
}

/// Requests each minute of the live source (one request for each symbol and poll).
pub fn requests_per_min(poll_secs: f64, symbols: usize) -> f64 {
    60.0 / poll_secs * symbols as f64
}

pub fn parse_opts(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts { strategy: String::new(), symbol: "SPY".into(), date: None, poll_secs: DEFAULT_POLL_SECS, stale_secs: super::source::STALE_SECS, max_pos: 100, max_loss: 500.0, spread_share: 1.0, latency_ms: 250, fee: 0.005, until: "15:55".into(), broker: None, send: false, order_task: None, instrument: Instrument::Stock, close_only: false };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| format!("{flag} needs a value"));
        let num = |s: String| s.parse::<f64>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{flag}: '{s}' is not a number"));
        match flag.as_str() {
            "--strategy" => o.strategy = val()?,
            "--symbol" => o.symbol = val()?.to_uppercase(),
            "--date" => o.date = Some(val()?),
            "--poll-secs" => o.poll_secs = num(val()?)?,
            "--stale-secs" => o.stale_secs = num(val()?)? as i64,
            "--max-pos" => o.max_pos = num(val()?)? as i64,
            "--max-loss" => o.max_loss = num(val()?)?,
            "--spread-share" => o.spread_share = num(val()?)?,
            "--latency-ms" => o.latency_ms = num(val()?)? as i64,
            "--fee" => o.fee = num(val()?)?,
            "--until" => o.until = val()?,
            "--broker" => o.broker = Some(val()?),
            "--send" => o.send = true,
            "--order-task" => o.order_task = Some(val()?),
            "--instrument" => o.instrument = Instrument::parse(&val()?)?,
            "--close-only" => o.close_only = true,
            other => return Err(format!("unknown option {other}\n{USAGE}")),
        }
    }
    if o.close_only && !(o.instrument == Instrument::Option && o.send && o.order_task.is_some() && o.strategy == "demo") {
        return Err(format!("--close-only needs --strategy demo --instrument option --broker alpaca-paper --send --order-task NAME (the task of the option sleeve): it is the firing that closes the held call\n{USAGE}"));
    }
    if o.order_task.is_some() {
        // The approved task pins all arguments: the other options keep their defaults (a free --stale-secs would price from any old quote).
        const PINNED: [&str; 7] = ["--stale-secs", "--max-pos", "--max-loss", "--spread-share", "--latency-ms", "--fee", "--date"];
        if let Some(f) = args.iter().find(|a| PINNED.contains(&a.as_str())) {
            return Err(format!("{f} is not allowed with --order-task: the approved task takes the default of this option"));
        }
    }
    if o.strategy == paper::STRATEGY_TARGETS {
        // S3: the sleeve dcf-stocks: only with its order task and the paper broker; the names come from the targets file, not from --symbol.
        if o.order_task.is_none() || o.broker.as_deref() != Some("alpaca-paper") {
            return Err(format!("--strategy targets needs --broker alpaca-paper and --order-task NAME (the task of the sleeve dcf-stocks)\n{USAGE}"));
        }
        o.symbol = String::new();
        return Ok(o);
    }
    if o.strategy != "demo" {
        return Err(format!("--strategy demo or targets\n{USAGE}"));
    }
    if o.poll_secs <= 0.0 || requests_per_min(o.poll_secs, 1) > MAX_REQUESTS_PER_MIN {
        return Err(format!("--poll-secs {} gives {:.0} requests a minute; the limit is {MAX_REQUESTS_PER_MIN:.0} (the plan allows 200 for the whole account)", o.poll_secs, requests_per_min(o.poll_secs, 1)));
    }
    if o.max_pos <= 0 || o.max_loss <= 0.0 || !(0.0..=1.0).contains(&o.spread_share) || o.latency_ms < 0 || o.stale_secs <= 0 || o.fee < 0.0 {
        return Err("need --max-pos > 0, --max-loss > 0, --spread-share from 0 to 1, --latency-ms >= 0, --stale-secs > 0, --fee >= 0".into());
    }
    if o.instrument == Instrument::Option && o.broker.is_none() {
        return Err(format!("--instrument option needs --broker alpaca-paper (the simulator trades the stock)\n{USAGE}"));
    }
    if let Some(b) = &o.broker {
        if b != "alpaca-paper" {
            return Err(format!("--broker {b}: alpaca-paper is the only broker (a live broker is not allowed)\n{USAGE}"));
        }
        if !paper::is_stock_symbol(&o.symbol) || !paper::SYMBOLS.contains(&o.symbol.as_str()) {
            return Err(format!("--symbol {}: step A of the paper orders allows {} only (no option, no other symbol)", o.symbol, paper::SYMBOLS.join(", ")));
        }
    } else if o.send || o.order_task.is_some() {
        return Err(format!("--send and --order-task need --broker alpaca-paper\n{USAGE}"));
    }
    until_secs(&o.until)?;
    Ok(o)
}

pub fn until_secs(text: &str) -> Result<i64, String> {
    let (h, m) = text.split_once(':').ok_or_else(|| format!("--until '{text}': use HH:MM"))?;
    match (h.parse::<i64>(), m.parse::<i64>()) {
        (Ok(h), Ok(m)) if (0..24).contains(&h) && (0..60).contains(&m) => Ok(h * 3600 + m * 60),
        _ => Err(format!("--until '{text}': use HH:MM")),
    }
}

/// A file of the simulator of one day and one sleeve: `<dir>/<strategy>-<sleeve>-<what>`.
pub fn sim_file(dir: &Path, strategy: &str, sleeve: &str, what: &str) -> PathBuf {
    dir.join(format!("{strategy}-{sleeve}-{what}"))
}

pub fn algo_dir(repo: &Path) -> PathBuf {
    repo.join("data/processed/algo")
}

fn config(o: &Opts, repo: &Path, feed: &str) -> Result<Config, String> {
    Ok(Config { max_pos: o.max_pos, long_only: false, max_loss: o.max_loss, spread_share: o.spread_share, latency_ms: o.latency_ms, fee: o.fee, until_secs: until_secs(&o.until)?, stop_file: algo_dir(repo).join("STOP"), kill_file: None, feed: feed.to_string() })
}

fn describe(mode: &str, o: &Opts, s: &dyn Strategy, feed: &str) -> String {
    format!(
        "algo {mode}: strategy {} on {}\n  rules: {}\n  feed: {feed}\n  simulator: spread-share {} (1 = fill at the ask or bid), latency {} ms, fee {} USD a share, max position {} shares, max loss {} USD (approximate), stop at {} New York\n  {}",
        s.name(), o.symbol, s.params(), o.spread_share, o.latency_ms, o.fee, o.max_pos, o.max_loss, o.until, super::LIMITS
    )
}

/// A file that exists moves to `<name>.<unix secs>` so that a new run does not mix with an old one.
fn open_new(path: &Path) -> Result<std::fs::File, String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if path.exists() {
        let old = PathBuf::from(format!("{}.{}", path.display(), now_utc()));
        std::fs::rename(path, &old).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The one loop for both modes. `record` gets each input before the engine does (live only).
pub fn drive<S: Strategy>(src: &mut dyn Source, engine: &mut Engine<S>, mut record: Option<&mut dyn Write>) -> Summary {
    loop {
        match src.next() {
            Next::End(_) => break,
            Next::Input(inp) => {
                if let Some(w) = record.as_mut() {
                    let _ = writeln!(w, "{}", serde_json::to_string(&inp).unwrap_or_default());
                    let _ = w.flush();
                }
                if !engine.on_input(&inp) {
                    break;
                }
            }
        }
    }
    engine.finish()
}

/// Where a later change connects the results of `fa algo` to the research harness (the hypothesis file and the
/// add-only run log of `rust/src/portfolio/harness.rs`). It does nothing now. A demo run is a pipe test, not a result.
pub fn report_to_harness(_mode: &str, _date: &str, _opts: &Opts, _summary: &Summary) {}

fn save_summary(path: &Path, s: &Summary, extra: serde_json::Value) -> Result<(), String> {
    let mut v = s.to_json();
    if let (Some(m), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        for (k, x) in e {
            m.insert(k.clone(), x.clone());
        }
    }
    std::fs::write(path, serde_json::to_string_pretty(&v).unwrap_or_default() + "\n").map_err(|e| format!("{}: {e}", path.display()))
}

pub fn command(repo: &Path, args: &[String]) -> Result<i32, String> {
    match args.first().map(String::as_str) {
        Some("run") => run(repo, &args[1..]),
        Some("replay") => replay(repo, &args[1..]),
        Some("admit") => admit_command(repo, &args[1..]),
        Some("report") => report_command(repo, &args[1..]),
        Some("gate") => gate_command(repo, &args[1..]),
        Some("close") => close_command(repo, &args[1..]),
        Some("targets") => targets_command(repo, &args[1..]),
        Some("--help") | Some("-h") | Some("help") => {
            println!("{USAGE}");
            Ok(0)
        }
        _ => Err(format!("algo needs a command: run, replay, admit, report, gate or close\n{USAGE}")),
    }
}

/// The mode of the paper broker. `None`: no broker (the simulator only). The mode choice is here, and not inline in `run`, so that a test
/// can check it. `--send` runs the checks of the machine first (`check_order_host`), then reads the paper keys. Without `--send` the keys
/// are never read and no transport is made.
#[cfg(test)]
pub fn plan_mode(o: &Opts, repo: &Path, env: &paper::OrderEnv, today: &str, keys: impl FnOnce() -> Option<paper::PaperKeys>, make: impl FnOnce(paper::PaperKeys) -> Box<dyn paper::Transport>) -> Result<Option<paper::Mode>, String> {
    plan_mode_with(o, repo, env, today, || Ok(()), keys, make)
}

/// The same with the admission: `admit` runs after the session and entry guards and BEFORE the keys are read (`run` passes the check of the envelope
/// against the code and of the task against the envelope).
pub fn plan_mode_with(o: &Opts, repo: &Path, env: &paper::OrderEnv, today: &str, admit: impl FnOnce() -> Result<(), String>, keys: impl FnOnce() -> Option<paper::PaperKeys>, make: impl FnOnce(paper::PaperKeys) -> Box<dyn paper::Transport>) -> Result<Option<paper::Mode>, String> {
    if o.broker.is_none() {
        if o.send {
            return Err(format!("--send needs --broker alpaca-paper\n{USAGE}"));
        }
        return Ok(None);
    }
    let task = o.order_task.as_deref().map(|name| paper::TaskRequest { name, strategy: &o.strategy, symbol: &o.symbol, broker: o.broker.as_deref(), poll_secs: o.poll_secs, until: &o.until, instrument: o.instrument, sleeve: if o.strategy == paper::STRATEGY_TARGETS { paper::SLEEVE_DCF } else { paper::sleeve_for(o.instrument) } });
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    if o.send {
        paper::check_send_permission(env, repo, task.as_ref(), read, today)?;
        admit()?;
        return paper::choose_mode(true, keys(), make).map(Some);
    }
    if let Some(req) = task.as_ref() {
        // A dry run of a named task is a rehearsal of the --send run: the same task check (arguments, dates, first_build_date) and the
        // admission, before any key is read. Only the check of the session is not run, because a dry run sends nothing (2026-12-07:
        // a dry run without this check passed a firing command that the --send run refused).
        paper::check_order_task(req, &paper::parse_order_tasks(&read(&repo.join(paper::ORDER_TASKS_FILE))?)?, today)?;
        admit()?;
    }
    paper::choose_mode(false, None, make).map(Some)
}

/// The market clock gate (all brokers). `Ok(Some(text))`: the market is closed. `Err`: the clock is not readable (fail closed).
/// With the paper keys it reads `GET /v2/clock` on the paper host constant. Without them it makes NO request to the trading host
/// and uses the New York hours rule (a holiday is not known). The data keys never go to the trading host.
pub fn clock_gate(keys: Option<paper::PaperKeys>, utc_secs: i64, make: impl FnOnce(paper::PaperKeys) -> Box<dyn paper::Transport>) -> Result<Option<String>, String> {
    match keys {
        Some(k) => {
            let mut t = make(k);
            paper::market_gate(t.as_mut()).map_err(|e| format!("{e}; refusing to start (fail closed)"))
        }
        None => Ok(paper::ny_hours_gate(utc_secs)),
    }
}

/// The 20-day average daily dollar volume of the symbol from the Alpaca daily bars (a data read; IEX volume).
fn read_adv(keys: &Keys, symbol: &str, date: &str) -> Result<f64, String> {
    let day = crate::trading::calendar::parse_iso(date).ok_or("bad date")?;
    let start = crate::trading::calendar::iso(day - 45);
    let syms = [symbol.to_string()];
    let feed = feed_from_env();
    let q = crate::market::alpaca::StockQuery { symbols: &syms, timeframe: "1Day", start: &start, to: date, today: date, adjustment: "raw", feed: &feed };
    let all = Client::live(keys.clone()).stock_bars(&q).map_err(|e| format!("{e:?}"))?;
    let bars: Vec<(f64, f64)> = all.get(symbol).map(|v| v.iter().filter(|b| ny_day(b.utc).0.as_str() < date).map(|b| (b.c, b.v)).collect()).unwrap_or_default();
    paper::adv_dollars(&bars)
}

/// The kill file of the repo checkout stops a run at its start. Only a person makes it (the GitHub app).
pub fn check_kill_file(repo: &Path) -> Result<(), String> {
    let kill = paper::kill_path(repo);
    if super::marker_present(&kill) {
        return Err(format!("the kill file {} exists (or cannot be checked): no run starts (a person removes it by a pull request)", kill.display()));
    }
    Ok(())
}

/// A git call: arguments in, `(exit code, text of stdout and stderr)` out. A test gives its own.
pub type GitRun<'a> = &'a mut dyn FnMut(&[&str]) -> Result<(i32, String), String>;

/// Does a file exist on origin/main? `git fetch origin main`, then `git cat-file -e origin/main:<file>`. Any error is an `Err` (fail closed): only a clean
/// "does not exist" gives `Ok(false)`.
pub fn remote_file_exists(git: GitRun, file: &str) -> Result<bool, String> {
    let path = format!("origin/main:{file}");
    let (code, out) = git(&["fetch", "origin", "main"]).map_err(|e| format!("cannot read origin/main (git fetch: {e}): no run starts (fail closed)"))?;
    if code != 0 {
        return Err(format!("cannot read origin/main (git fetch gave {code}: {}): no run starts (fail closed)", out.trim().chars().take(200).collect::<String>()));
    }
    match git(&["rev-parse", "--verify", "--quiet", "origin/main^{commit}"]) {
        Ok((0, _)) => {}
        other => return Err(format!("origin/main is not readable ({other:?}): no run starts (fail closed)")),
    }
    let (code, out) = git(&["cat-file", "-e", &path]).map_err(|e| format!("cannot read {path} (git: {e}): no run starts (fail closed)"))?;
    match code {
        0 => Ok(true),
        _ if out.contains("does not exist in") || out.contains("exists on disk, but not in") => Ok(false),
        c => Err(format!("cannot read {path} (git gave {c}: {}): no run starts (fail closed)", out.trim().chars().take(200).collect::<String>())),
    }
}

/// The text of a file on origin/main (`git fetch origin main`, then `git show origin/main:<file>`). Any error is an `Err` (fail closed).
pub fn remote_file_text(git: GitRun, file: &str) -> Result<String, String> {
    if !remote_file_exists(git, file)? {
        return Err(format!("{file} is not on origin/main (fail closed)"));
    }
    let path = format!("origin/main:{file}");
    match git(&["show", &path]) {
        Ok((0, text)) => Ok(text),
        other => Err(format!("cannot read {path} ({other:?}): fail closed")),
    }
}

/// The adjustments of the ledger, from origin/main (like the kill file and CLEARED: the checkout of a firing is fixed at its start, and a person
/// merges a row to main). Any read or parse error stops (fail closed).
pub fn read_remote_adjustments(git: GitRun) -> Result<Vec<paper::Adjustment>, String> {
    paper::parse_adjustments(&remote_file_text(git, paper::ADJUSTMENTS_FILE)?)
}

/// The stops of `trading/algo/stops.toml` on origin/main (the days before the markers). Not readable: an error (fail closed).
pub fn read_remote_stops(git: GitRun) -> Result<Vec<paper::StopMark>, String> {
    paper::parse_stops_file(&remote_file_text(git, paper::STOPS_FILE)?)
}

/// The daily closes of the data host (stock daily bars, raw, and option daily bars): the peak of the sleeve P&L is rebuilt from them at each start.
pub fn daily_closes(keys: Keys) -> paper::DailyCloses {
    Box::new(move |symbols: &[String], from: &str, to: &str| read_daily_closes(&Client::live(keys.clone()), &feed_from_env(), symbols, from, to))
}

/// The daily closes of `symbols`: stocks are asked in the Alpaca form, and each close is kept under the name that was asked for. One refused symbol
/// fails the whole read (the run needs each close of its ledger: fail closed).
fn read_daily_closes(client: &Client, feed: &str, symbols: &[String], from: &str, to: &str) -> Result<Vec<(String, String, f64)>, String> {
    let (opts, stocks): (Vec<String>, Vec<String>) = symbols.iter().cloned().partition(|s| super::option::parse_occ(s).is_some());
    let mut out = vec![];
    if !stocks.is_empty() {
        let by_symbol = alpaca_symbols_of(&stocks);
        let asked: Vec<String> = by_symbol.keys().cloned().collect();
        let q = crate::market::alpaca::StockQuery { symbols: &asked, timeframe: "1Day", start: from, to, today: to, adjustment: "raw", feed };
        push_closes(&mut out, &by_symbol, client.stock_bars(&q).map_err(|e| format!("{e:?}"))?);
    }
    if !opts.is_empty() {
        for (sym, bars) in client.option_bars(&opts, from, to).map_err(|e| format!("{e:?}"))? {
            out.extend(bars.iter().map(|b| (sym.clone(), ny_day(b.utc).0, b.c)));
        }
    }
    Ok(out)
}

/// The bars of a reply (by Alpaca symbol) as closes under each name that the symbol stands for (BF-B of a list and BF.B of an order).
fn push_closes(out: &mut Vec<(String, String, f64)>, by_symbol: &std::collections::BTreeMap<String, Vec<String>>, bars: std::collections::BTreeMap<String, Vec<crate::market::alpaca::Bar>>) {
    for (sym, bars) in bars {
        for name in by_symbol.get(&sym).map(|v| v.as_slice()).unwrap_or(std::slice::from_ref(&sym)) {
            out.extend(bars.iter().map(|b| (name.clone(), ny_day(b.utc).0, b.c)));
        }
    }
}

/// The raw daily closes of the stock names of the report, in requests of 100 symbols. A request that gets HTTP 400 (a symbol that Alpaca refuses
/// fails the whole request) is split in two and asked again, so that a refused symbol hides only its own close. `needed`: the names that the stop
/// check needs (the names of the fills of the sleeve). A failed read of one of them, and each failure that is not a refused symbol, goes to
/// `errors` (the stop is then not checkable where a close is missing). A refused symbol that no stop needs (a benchmark name) is returned apart.
fn report_stock_closes(client: &Client, feed: &str, names: &[String], needed: &std::collections::BTreeSet<String>, start: &str, today: &str, errors: &mut Vec<String>) -> (Vec<(String, String, f64)>, Vec<String>) {
    let by_symbol = alpaca_symbols_of(names);
    let symbols: Vec<String> = by_symbol.keys().cloned().collect();
    let (mut out, mut refused) = (vec![], vec![]);
    let mut todo: Vec<&[String]> = symbols.chunks(100).rev().collect();
    while let Some(chunk) = todo.pop() {
        let q = crate::market::alpaca::StockQuery { symbols: chunk, timeframe: "1Day", start, to: today, today, adjustment: "raw", feed };
        match client.stock_bars(&q) {
            Ok(all) => push_closes(&mut out, &by_symbol, all),
            Err(e) if e.to_string().starts_with("HTTP 400") && chunk.len() > 1 => {
                let (a, b) = chunk.split_at(chunk.len() / 2);
                todo.extend([b, a]);
            }
            Err(e) => {
                let text = format!("the daily closes of {}..{}: {e:?}", chunk.first().map_or("", |x| x.as_str()), chunk.last().map_or("", |x| x.as_str()));
                let unneeded = e.to_string().starts_with("HTTP 400") && chunk.iter().all(|s| by_symbol.get(s).is_some_and(|v| v.iter().all(|n| !needed.contains(n))));
                if unneeded { &mut refused } else { &mut *errors }.push(text);
            }
        }
    }
    (out, refused)
}

/// The kill file on main, read from origin (the checkout of a firing is fixed at its start, so a KILL committed later is not in it).
/// The file exists: stop. A fetch or read error: stop (fail closed). Only a clean "does not exist" lets the run go.
pub fn check_remote_kill(git: GitRun) -> Result<(), String> {
    match remote_file_exists(git, paper::KILL_FILE)? {
        true => Err(format!("the kill file {} exists on origin/main: no run starts (a person removes it by a pull request)", paper::KILL_FILE)),
        false => Ok(()),
    }
}

/// The real git runner: `git -C <repo> ARGS`, English messages, no prompt, at most `secs` seconds (then the process is killed and the call fails).
pub fn git_runner(repo: PathBuf, secs: u64) -> impl FnMut(&[&str]) -> Result<(i32, String), String> {
    move |args: &[&str]| {
        let mut child = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(args)
            .env("LC_ALL", "C")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("git did not start: {e}"))?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let mut text = String::new();
                    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn std::io::Read>), child.stderr.take().map(|p| Box::new(p) as Box<dyn std::io::Read>)].into_iter().flatten() {
                        let mut pipe = pipe;
                        let _ = pipe.read_to_string(&mut text);
                    }
                    return Ok((status.code().unwrap_or(-1), text));
                }
                Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(50)),
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("git timed out after {secs} s"));
                }
                Err(e) => return Err(format!("git: {e}")),
            }
        }
    }
}

/// The warm-up of the demo window from the last completed one-minute bars (read only). `Err`: not read. A run with a paper broker does not start then
/// (the window would fill from the live mids in 20 minutes, a different basis from the bar closes, and no start price would be known); a run with no
/// broker goes on with an empty window.
fn warm_up(demo: &mut Demo, keys: &Keys, symbol: &str) -> Result<(String, f64), String> {
    let c = super::source::warm_up_closes(&DataClient::new(Client::live(keys.clone())), symbol, &feed_from_env(), now_utc(), super::demo::WINDOW)?;
    let last = c.last().copied().ok_or_else(|| "the reply has no bar".to_string())?;
    demo.warm_up(&c);
    Ok((format!("warm-up: the window of the demo holds {} one-minute closes from the data host (bar closes, the last trade of a minute; the live closes are mids)", c.len()), last))
}

/// The result of the warm-up for a run. With a paper broker a warm-up that failed is an error (no start); without a broker the run goes on.
fn warm_up_outcome(r: Result<(String, f64), String>, broker: bool) -> Result<(String, Option<f64>), String> {
    match r {
        Ok((text, last)) => Ok((text, Some(last))),
        Err(e) if broker => Err(format!("warm-up: not read ({e}): with a paper broker no run starts without it (fail closed; nothing was sent)")),
        Err(e) => Ok((format!("warm-up: not read ({e}); the window fills in {} minutes", super::demo::WINDOW), None)),
    }
}

/// The broker reads of the report, with the paper keys (GET only): `None` without the keys.
fn report_data(repo: &Path, now: i64) -> Result<paper::ReportData, String> {
    let keys = paper::PaperKeys::read(repo).ok_or("the report needs ALPACA_PAPER_KEY_ID and ALPACA_PAPER_SECRET_KEY (GET requests on the paper host only)")?;
    let mut t = paper::GetOnly(Box::new(paper::RealTransport::new(keys)));
    let mut get = |path: &str| -> Result<serde_json::Value, String> {
        let r = t.send(paper::Method::Get, &paper::paper_url(path)?, None)?;
        if !(200..300).contains(&r.status) {
            return Err(format!("HTTP {}", r.status));
        }
        serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
    };
    let mut data = paper::fetch_report_data(&mut get, now)?;
    data.adjustments = read_remote_adjustments(&mut git_runner(repo.to_path_buf(), 60))?;
    data.stop_marks.extend(read_remote_stops(&mut git_runner(repo.to_path_buf(), 60))?);
    data.targets = remote_targets_all(&mut git_runner(repo.to_path_buf(), 60))?;
    let tasks = std::fs::read_to_string(repo.join(paper::ORDER_TASKS_FILE)).ok().and_then(|t| paper::parse_order_tasks(&t).ok()).unwrap_or_default();
    data.first_build_date = tasks.into_iter().find(|t| t.sleeve == paper::SLEEVE_DCF).and_then(|t| t.first_build_date);
    data.benchmarks = remote_benchmarks(repo, &mut git_runner(repo.to_path_buf(), 60), &data.targets);
    // The prices (the data host, a read). Each chunk is read on its own; a failed read is kept in `price_errors`: a sleeve that holds a name with
    // no close makes the stop of its own sleeve "STOP NOT CHECKABLE" (gate cycle 1; A-119 for one day with no IEX trade), never a silent fill price.
    match report_prices(repo, &data, now) {
        Ok((p, errors)) => {
            data.prices = p;
            data.price_errors = errors;
        }
        Err(e) => data.price_errors = vec![e],
    }
    Ok(data)
}

/// SPY daily closes (raw, and adjusted for splits and dividends) and the daily closes of the option contracts of our orders, from the first order on.
fn report_prices(repo: &Path, data: &paper::ReportData, now: i64) -> Result<(super::scorecard::Prices, Vec<String>), String> {
    let Some(start) = data.orders.iter().filter(|o| o.filled_units > 0).map(|o| o.date.clone()).min() else { return Ok(Default::default()) };
    let mut errors = vec![];
    let keys = Keys::read(repo).ok_or("no Alpaca data keys")?;
    let client = Client::live(keys);
    let today = ny_day(now).0;
    let syms = ["SPY".to_string()];
    let feed = feed_from_env();
    let series = |adjustment: &str| -> Result<Vec<(String, f64)>, String> {
        let q = crate::market::alpaca::StockQuery { symbols: &syms, timeframe: "1Day", start: &start, to: &today, today: &today, adjustment, feed: &feed };
        let all = client.stock_bars(&q).map_err(|e| format!("{e:?}"))?;
        Ok(all.get("SPY").map(|v| v.iter().map(|b| (ny_day(b.utc).0, b.c)).collect()).unwrap_or_default())
    };
    let mut spy_or = |adj: &str| series(adj).unwrap_or_else(|e| {
        errors.push(format!("SPY ({adj}): {e}"));
        vec![]
    });
    let (spy_raw, spy_total) = (spy_or("raw"), spy_or("all"));
    let mut contracts: Vec<String> = data.orders.iter().filter(|o| o.filled_qty > 0 && super::option::parse_occ(&o.symbol).is_some()).map(|o| o.symbol.clone()).collect();
    contracts.sort();
    contracts.dedup();
    let mut option_close = vec![];
    if !contracts.is_empty() {
        match client.option_bars(&contracts, &start, &today) {
            Ok(all) => {
                for (sym, bars) in all {
                    option_close.extend(bars.iter().map(|b| (sym.clone(), ny_day(b.utc).0, b.c)));
                }
            }
            Err(e) => errors.push(format!("option bars: {e:?}")),
        }
    }
    // S3: the raw daily closes of the stock names of dcf-stocks and of its benchmark lists (in requests of 100 names).
    let mut names: Vec<String> = data.orders.iter().filter(|o| o.filled_units > 0 && paper::known_sleeve_of(&o.cid) == Some(paper::SLEEVE_DCF) && super::option::parse_occ(&o.symbol).is_none()).map(|o| o.symbol.clone()).collect();
    let needed: std::collections::BTreeSet<String> = names.iter().cloned().collect();
    names.extend(data.benchmarks.iter().flat_map(|(_, n)| n.iter().cloned()));
    names.sort();
    names.dedup();
    let (stock_close, refused) = report_stock_closes(&client, &feed, &names, &needed, &start, &today, &mut errors);
    for r in refused {
        eprintln!("a benchmark name with no close (no stop needs it): {r}");
    }
    Ok((super::scorecard::Prices { spy_raw, spy_total, option_close, stock_close }, errors))
}

/// The Alpaca symbol of each stock name, with the names it stands for. The store and the benchmark lists write `BF-B`, Alpaca writes `BF.B`: a
/// name in the store form makes the whole request of its chunk HTTP 400 "invalid symbol" (2026-12-08: BF-B and MOG-A, the held names ADT, CAG and
/// MGM had no close, STOP NOT CHECKABLE).
fn alpaca_symbols_of(names: &[String]) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut m: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for n in names {
        m.entry(crate::market::alpaca::api_symbol(n)).or_default().push(n.clone());
    }
    m
}

fn read_envelope(repo: &Path) -> Result<paper::Envelope, String> {
    let p = repo.join(paper::ENVELOPE_FILE);
    paper::parse_envelope(&std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?)
}

/// A breach of any date since the first order that has no `CLEARED-<date>` file on origin/main blocks the start (--send and the order task). It reads the
/// broker with GET only, and the file like the kill file: any error stops (fail closed).
/// `sleeve` is the sleeve that starts: a stop that is NOT CHECKABLE blocks only its own sleeve.
fn breach_start_gate(repo: &Path, sleeve: &str, now: i64) -> Result<(), String> {
    let env = read_envelope(repo)?;
    let data = report_data(repo, now).map_err(|e| format!("the breach check could not read the broker: {e}; no run starts (fail closed)"))?;
    let mut git = git_runner(repo.to_path_buf(), 60);
    paper::breach_gate(&data, &env, sleeve, &paper::scan_dates(&data), &mut |file| remote_file_exists(&mut git, file))
}

/// `fa algo gate`: the start gate alone, for every date and every sleeve (GET only; no order, no order host), and the replay test against
/// `trading/algo/gate-record.csv`. Exit 0: GATE PASS; 1: a date blocks a start, a verdict is not the recorded one, or a read failed; 64: usage.
fn gate_command(repo: &Path, args: &[String]) -> Result<i32, String> {
    if !args.is_empty() {
        eprintln!("usage: fa algo gate");
        return Ok(64);
    }
    let run = || -> Result<Vec<String>, String> {
        let env = read_envelope(repo)?;
        let path = repo.join(paper::GATE_RECORD_FILE);
        let record = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let data = report_data(repo, now_utc()).map_err(|e| format!("could not read the broker: {e}"))?;
        let mut git = git_runner(repo.to_path_buf(), 60);
        let days = paper::gate_days(&data, &env, &mut |file| remote_file_exists(&mut git, file))?;
        for x in &days {
            println!("{} {}{}{}", x.date, x.verdict, if x.cleared { " (cleared)" } else { "" }, if x.why.is_empty() { String::new() } else { format!(": {}", x.why) });
        }
        let mut bad: Vec<String> = days.iter().filter(|x| x.blocks()).map(|x| format!("{} {} blocks a start", x.date, x.verdict)).collect();
        bad.extend(paper::gate_differences(&days, &record)?);
        Ok(bad)
    };
    let bad = run().unwrap_or_else(|e| vec![format!("the gate could not be read ({e}): fail closed")]);
    println!("{}", if bad.is_empty() { "GATE PASS".to_string() } else { format!("GATE BREACH: {}", bad.join("; ")) });
    Ok(i32::from(!bad.is_empty()))
}

/// `fa algo admit FILE`: exit 0 all admitted, 1 any refused, 64 usage.
fn admit_command(repo: &Path, args: &[String]) -> Result<i32, String> {
    let [file] = args else {
        eprintln!("usage: fa algo admit <order-tasks.toml>");
        return Ok(64);
    };
    let env_path = repo.join(paper::ENVELOPE_FILE);
    let env_text = match std::fs::read_to_string(&env_path) {
        Ok(t) => t,
        Err(e) => {
            println!("NOT ADMITTED: {}: {e}", env_path.display());
            return Ok(1);
        }
    };
    let tasks = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            println!("NOT ADMITTED: {file}: {e}");
            return Ok(1);
        }
    };
    match paper::admit_report(repo, &env_text, &tasks, &ny_day(now_utc()).0, &mut main_text(repo)) {
        Ok((lines, all)) => {
            lines.iter().for_each(|l| println!("{l}"));
            Ok(if all { 0 } else { 1 })
        }
        Err(e) => {
            println!("NOT ADMITTED: {e}");
            Ok(1)
        }
    }
}

/// `fa algo report --date D`: the broker is read with GET only. No file is written. The last line is `RISK PASS` or `RISK BREACH: <reasons>`.
fn report_command(repo: &Path, args: &[String]) -> Result<i32, String> {
    let date = match args {
        [f, d] if f == "--date" && crate::trading::calendar::parse_iso(d).is_some() => d.clone(),
        _ => {
            eprintln!("usage: fa algo report --date YYYY-MM-DD");
            return Ok(64);
        }
    };
    let now = now_utc();
    let result = read_envelope(repo).and_then(|env| {
        let data = report_data(repo, now)?;
        // The journal of the day is read when it exists (it adds the simulator fills and the refusals); it is never written.
        // Each sleeve has its own journal (and step A has the old file of before): the report reads those that exist.
        let texts: Vec<String> = paper::journal_paths(&algo_dir(repo), &date, "demo").iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect();
        let journal = if texts.is_empty() { None } else { Some(texts.join("\n")) };
        Ok(paper::evaluate_report(&data, &date, &env, journal.as_deref()))
    });
    match result {
        Ok(r) => {
            r.lines.iter().for_each(|l| println!("{l}"));
            // A sleeve STOP holds that sleeve only (its run refuses a start); it does not block the other sleeves.
            r.stops.iter().for_each(|x| println!("STOP: {x} (only this sleeve stops)"));
            println!("{}", r.verdict());
            Ok(i32::from(!r.breaches.is_empty()))
        }
        Err(e) => {
            println!("the report could not be made: {e}");
            println!("RISK BREACH: the report could not be made ({e})");
            Ok(1)
        }
    }
}

const TARGETS_USAGE: &str = "usage: fa algo targets --from-sleeve-csv FILE --written-by LOGIN --out FILE [--check-assets [--sleeve-capital USD]] [--excluded T1,T2 [--excluded-by LOGIN] [--excluded-on DATE]]\n\
       fa algo targets --benchmark-from ELIGIBLE_FILE --written-by LOGIN --out benchmark-<date>.csv  (the --eligible-out file of fa dcf sleeve of commit 515ad21)\n\
the CSV of `fa dcf sleeve` to the targets file of the sleeve dcf-stocks (no price, no P50, no broker id; control 6 g). With --check-assets it reads,\n\
for each name, GET /v2/assets/{symbol} on the paper host and the last daily close (GET only) and lists each name that is not tradable, or not\n\
fractionable with one share above 5% of the sleeve (20% of last_equity, or --sleeve-capital), with the --exclude list for a rerun of fa dcf sleeve;\n\
exit 3 and no file while such a name is in the list. --excluded records the --exclude list of the rerun in the header of the file (the names, who,\n\
the date and the reason text; no number). The fractionable flag and the close are read at run time and never written. Exit 0: the file is written; 1: refused; 64: usage.";

/// `fa algo targets`: the targets file from the CSV of `fa dcf sleeve` (`targets::from_sleeve_csv`), with the asset check (`targets::check_list`).
fn targets_command(repo: &Path, args: &[String]) -> Result<i32, String> {
    let (mut from, mut by, mut out, mut check, mut capital) = (None, None, None, false, None::<f64>);
    let (mut excluded, mut excluded_by, mut excluded_on) = (None::<String>, None::<String>, None::<String>);
    let mut bench: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| format!("{a} needs a value\n{TARGETS_USAGE}"));
        match a.as_str() {
            "--from-sleeve-csv" => from = Some(val()?),
            "--benchmark-from" => bench = Some(val()?),
            "--written-by" => by = Some(val()?),
            "--out" => out = Some(val()?),
            "--check-assets" => check = true,
            "--excluded" => excluded = Some(val()?),
            "--excluded-by" => excluded_by = Some(val()?),
            "--excluded-on" => excluded_on = Some(val()?),
            "--sleeve-capital" => capital = Some(val()?.parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0).ok_or("--sleeve-capital needs a positive number")?),
            other => return Err(format!("unknown option {other}\n{TARGETS_USAGE}")),
        }
    }
    // The benchmark list of rule 6: the --eligible-out file of `fa dcf sleeve` (commit 515ad21) to the committed form.
    if let (Some(b), Some(by), Some(out)) = (&bench, &by, &out) {
        let text = std::fs::read_to_string(b).map_err(|e| format!("{b}: {e}"))?;
        let body = super::targets::benchmark_from_eligible(&text, by)?;
        std::fs::write(out, &body).map_err(|e| format!("{out}: {e}"))?;
        println!("wrote {out} ({} names; commit it to {} on main beside the targets file)", body.lines().filter(|l| !l.starts_with('#')).count().saturating_sub(1), super::targets::TARGETS_DIR);
        return Ok(0);
    }
    let (Some(from), Some(by), Some(out)) = (from, by, out) else {
        eprintln!("{TARGETS_USAGE}");
        return Ok(64);
    };
    let text = std::fs::read_to_string(&from).map_err(|e| format!("{from}: {e}"))?;
    // The --exclude list of this rebalance (the names that the asset check refused), recorded in the file (6 g).
    let exclusion = excluded.map(|n| super::targets::Exclusion { names: n.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(), by: excluded_by.clone().unwrap_or_else(|| by.clone()), on: excluded_on.clone().unwrap_or_else(|| ny_day(now_utc()).0) });
    let body = super::targets::from_sleeve_csv(&text, &by, exclusion.as_ref())?;
    let names: Vec<String> = body.lines().filter(|l| !l.starts_with('#')).skip(1).filter_map(|l| l.split(',').nth(1).map(String::from)).collect();
    if check {
        let (bad, exclude) = check_assets(repo, &names, capital)?;
        if !bad.is_empty() {
            for (n, why) in &bad {
                println!("CANNOT TRADE {n}: {why}");
            }
            println!("rerun fa dcf sleeve with: --exclude {exclude}");
            println!("no targets file is written while such a name is in the list");
            return Ok(3);
        }
        println!("asset check: each of the {} names can be traded", names.len());
    }
    std::fs::write(&out, &body).map_err(|e| format!("{out}: {e}"))?;
    println!("wrote {out} ({} names; commit it to {} on main)", names.len(), super::targets::TARGETS_DIR);
    Ok(0)
}

/// The asset check of `fa algo targets --check-assets` (GET only: the paper host for the account and the assets, the data host for the closes). The
/// reads are counted inside the 60 a minute of a sleeve; more is an error (fail closed).
fn check_assets(repo: &Path, names: &[String], capital: Option<f64>) -> Result<(Vec<(String, String)>, String), String> {
    let pk = paper::PaperKeys::read(repo).ok_or("--check-assets needs the paper keys (GET only)")?;
    let keys = Keys::read(repo).ok_or("--check-assets needs the Alpaca data keys (the last close)")?;
    let mut budget = paper::Budget::new(paper::REQUESTS_PER_MIN_PER_SLEEVE);
    let mut t = paper::GetOnly(Box::new(paper::RealTransport::new(pk)));
    let mut get = |path: &str| -> Result<serde_json::Value, String> {
        if !budget.take(now_ms()) {
            return Err("the request budget of the minute is used".into());
        }
        let r = t.send(paper::Method::Get, &paper::paper_url(path)?, None)?;
        if !(200..300).contains(&r.status) {
            return Err(format!("HTTP {}", r.status));
        }
        serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
    };
    let sleeve = match capital {
        Some(c) => c,
        None => {
            let a = get("/v2/account")?;
            let last = a["last_equity"].as_str().and_then(|x| x.parse::<f64>().ok()).filter(|x| *x > 0.0).ok_or("the account has no last_equity")?;
            last * paper::SLEEVE_DCF_SHARE_PCT / 100.0
        }
    };
    let out = check_names(&mut get, &Client::live(keys), &feed_from_env(), &ny_day(now_utc()).0, names, sleeve)?;
    println!("asset check: sleeve {sleeve:.2} USD (5% = {:.2} USD), {} names", sleeve * 0.05, names.len());
    Ok(out)
}

/// The reads of the asset check for `names` (store form): each asset and the last daily close, asked in the Alpaca form.
fn check_names(get: &mut dyn FnMut(&str) -> Result<serde_json::Value, String>, client: &Client, feed: &str, today: &str, names: &[String], sleeve: f64) -> Result<(Vec<(String, String)>, String), String> {
    use crate::market::alpaca::api_symbol;
    let start = crate::trading::calendar::parse_iso(today).map(|d| crate::trading::calendar::iso(d - 10)).ok_or("bad date")?;
    let asked: Vec<String> = alpaca_symbols_of(names).keys().cloned().collect();
    let q = crate::market::alpaca::StockQuery { symbols: &asked, timeframe: "1Day", start: &start, to: today, today, adjustment: "raw", feed };
    let bars = client.stock_bars(&q).map_err(|e| format!("the daily closes: {e:?}"));
    let mut facts = |n: &str| get(&format!("/v2/assets/{}", api_symbol(n))).and_then(|v| super::targets::parse_asset(&v));
    let mut close = |n: &str| bars.as_ref().map_err(|e| e.clone()).and_then(|b| b.get(&api_symbol(n)).and_then(|v| v.last()).map(|x| x.c).ok_or_else(|| format!("no daily close of {n}")));
    Ok(super::targets::check_list(names, &mut facts, &mut close, sleeve))
}

/// The latest targets file on origin/main on or before `today`: `(date, text)`. `Ok(None)`: no file. Any git error stops (fail closed).
pub fn remote_targets(git: GitRun, today: &str) -> Result<Option<(String, String)>, String> {
    let (code, _out) = git(&["fetch", "origin", "main"]).map_err(|e| format!("cannot read origin/main ({e}): fail closed"))?;
    if code != 0 {
        return Err(format!("cannot read origin/main (git fetch gave {code}): fail closed"));
    }
    let (code, list) = git(&["ls-tree", "--name-only", "origin/main", &format!("{}/", super::targets::TARGETS_DIR)]).map_err(|e| format!("cannot list the targets files ({e}): fail closed"))?;
    if code != 0 {
        return Err(format!("cannot list the targets files (git gave {code}): fail closed"));
    }
    let names: Vec<String> = list.lines().map(String::from).collect();
    let Some(date) = super::targets::latest_targets_date(&names, today) else { return Ok(None) };
    Ok(Some((date.clone(), remote_file_text(git, &super::targets::targets_path(&date))?)))
}

/// All targets files on origin/main (the report: the cap of an order day of dcf-stocks): `(date, names)`.
fn remote_targets_all(git: GitRun) -> Result<Vec<(String, Vec<String>)>, String> {
    let (code, list) = git(&["ls-tree", "--name-only", "origin/main", &format!("{}/", super::targets::TARGETS_DIR)]).map_err(|e| format!("cannot list the targets files ({e}): fail closed"))?;
    if code != 0 {
        return Err(format!("cannot list the targets files (git gave {code}): fail closed"));
    }
    let mut out = vec![];
    for n in list.lines() {
        let Some(date) = n.rsplit('/').next().and_then(|f| f.strip_prefix("targets-")).and_then(|f| f.strip_suffix(".csv")) else { continue };
        let text = remote_file_text(git, &super::targets::targets_path(date))?;
        let names = text.lines().filter(|l| !l.starts_with('#')).skip(1).filter_map(|l| l.split(',').nth(1).map(|t| t.trim().to_string())).collect();
        out.push((date.to_string(), names));
    }
    Ok(out)
}

/// The valid benchmark lists on origin/main (one for each targets date). A file that is missing or not valid is left out (the scorecard then prints
/// "benchmark list not available" and SPY only); the reason goes to stderr.
fn remote_benchmarks(repo: &Path, git: GitRun, targets: &[(String, Vec<String>)]) -> Vec<(String, Vec<String>)> {
    let universe = super::targets::parse_universe(&std::fs::read_to_string(repo.join(super::targets::UNIVERSE_FILE)).unwrap_or_default());
    let mut out = vec![];
    for (date, names) in targets {
        let t: Vec<super::targets::Target> = names.iter().map(|n| super::targets::Target { rebalance_date: date.clone(), ticker: n.clone(), rank: 0, weight: 0.0, written_by: String::new() }).collect();
        match remote_file_text(git, &super::targets::benchmark_path(date)).and_then(|text| super::targets::parse_benchmark(&text, date, &universe, &t)) {
            Ok(b) => out.push((date.clone(), b)),
            Err(e) => eprintln!("benchmark list of {date}: {e}"),
        }
    }
    out
}

/// Reads a file of origin/main (a report form counts only from there). Git runs only when it is called.
fn main_text(repo: &Path) -> impl FnMut(&str) -> Result<String, String> {
    let mut git = git_runner(repo.to_path_buf(), 60);
    move |file| remote_file_text(&mut git, file)
}

/// The admission of a run with `--send`. A close-only run can only sell what it holds, so a bad report form does not stop it.
fn admission(repo: &Path, close_only: bool, task: Option<&str>, today: &str, read: &dyn Fn(&Path) -> Result<String, String>) -> Result<(), String> {
    if close_only {
        paper::admit_send(repo, task, today, read)
    } else {
        paper::admit_open(repo, task, today, read, &mut main_text(repo))
    }
}

/// `fa algo run --strategy targets --order-task NAME [--send]`: the run of the sleeve dcf-stocks (`targets_run.rs`). The same gates as a run: the
/// kill files, the send permission and the admission of the task before any key, the order lock, the breach gate; then the latest valid targets
/// file from origin/main, the adjustments from origin/main, and the loop (one name a poll, in turn) until `--until`.
fn run_targets(repo: &Path, o: &Opts) -> Result<i32, String> {
    let today = ny_day(now_utc()).0;
    check_kill_file(repo)?;
    let mut git = git_runner(repo.to_path_buf(), 60);
    check_remote_kill(&mut git)?;
    let read_file = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let mode = plan_mode_with(o, repo, &paper::OrderEnv::from_process(), &today, || admission(repo, o.close_only, o.order_task.as_deref(), &today, &read_file), || paper::PaperKeys::read(repo), |k| Box::new(paper::RealTransport::new(k)))?;
    let tasks = paper::parse_order_tasks(&read_file(&repo.join(paper::ORDER_TASKS_FILE))?)?;
    let task = tasks.iter().find(|t| Some(t.name.as_str()) == o.order_task.as_deref()).ok_or("the order task is not in the file")?.clone();
    let send = matches!(mode, Some(paper::Mode::Send(..)));
    let _order_lock = if send { Some(super::lock::acquire_sleeve(repo, &task.sleeve)?) } else { None };
    if send {
        breach_start_gate(repo, &task.sleeve, now_utc())?;
    }
    let (tdate, text) = remote_targets(&mut git, &today)?.ok_or("no targets file on origin/main: no order")?;
    let universe = super::targets::parse_universe(&read_file(&repo.join(super::targets::UNIVERSE_FILE))?);
    let targets = super::targets::parse_targets(&text, &tdate, &universe, task.first_build_date.as_deref())?;
    let adjustments = read_remote_adjustments(&mut git)?;
    let keys = Keys::read(repo).ok_or("no Alpaca data keys: the quotes are not readable")?;
    let pk = paper::PaperKeys::read(repo).ok_or("no paper keys")?;
    let mut secrets = vec![keys.id.clone(), keys.secret.clone()];
    secrets.extend(pk.secrets());
    let tr: Box<dyn paper::Transport> = if send { Box::new(paper::RealTransport::new(pk)) } else { Box::new(paper::GetOnly(Box::new(paper::RealTransport::new(pk)))) };
    // The journal of the sleeve; the rejects of the earlier order days of this file come from the journals of those days on this machine.
    let journal_file = paper::journal_path(&algo_dir(repo), &today, "targets", paper::SLEEVE_DCF);
    std::fs::create_dir_all(journal_file.parent().unwrap_or(repo)).map_err(|e| format!("{}: {e}", journal_file.display()))?;
    let mut prior = std::collections::BTreeSet::new();
    for k in 0..=super::targets::EXTRA_ORDER_DAYS {
        let d = crate::trading::calendar::parse_iso(&tdate).map(|x| crate::trading::calendar::iso(crate::trading::calendar::session_offset(x, k, true))).unwrap_or_default();
        if d < today {
            prior.extend(super::targets_run::TargetsRun::rejects_in_journal(&std::fs::read_to_string(paper::journal_path(&algo_dir(repo), &d, "targets", paper::SLEEVE_DCF)).unwrap_or_default()));
        }
    }
    let sink: Box<dyn Write> = Box::new(paper::JournalTee::new(Box::new(std::fs::OpenOptions::new().create(true).append(true).open(&journal_file).map_err(|e| format!("{}: {e}", journal_file.display()))?), Box::new(std::io::stdout()), secrets));
    let budget = (MAX_REQUESTS_PER_MIN as usize).saturating_sub(requests_per_min(o.poll_secs, 1).ceil() as usize);
    let mut r = super::targets_run::TargetsRun::new(tr, send, sink, budget, targets, &tdate, vec![paper::kill_path(repo), algo_dir(repo).join("STOP")]).with_closes(daily_closes(keys.clone()));
    for l in r.start(now_ms(), &adjustments, &prior)? {
        println!("  {l}");
    }
    println!("  the names are read one a poll, in turn: each name about every {:.0} s", super::targets::name_read_interval_secs(o.poll_secs, r.held.len().max(1)));
    let feed = feed_from_env();
    let until = until_secs(&o.until)?;
    let mut feeds: std::collections::BTreeMap<String, AlpacaQuotes> = Default::default();
    loop {
        let now = now_ms();
        if ny_day(now.div_euclid(1000)).1 >= until || r.failed.is_some() {
            break;
        }
        r.step(now, &mut |n: &str| feeds.entry(n.to_string()).or_insert_with(|| AlpacaQuotes::new(DataClient::new(Client::live(keys.clone())), n, &feed)).read());
        std::thread::sleep(std::time::Duration::from_millis((o.poll_secs * 1000.0) as u64));
    }
    if let Some(why) = r.failed.clone() {
        r.stop(&why);
    }
    r.finish(now_ms());
    Ok(0)
}

/// `fa algo close` of the sleeve dcf-stocks: the close path of the targets run (`TargetsRun::with_person_close`): one name (`--symbol`) or all
/// (`--all`). It waits until each name is sold or refused, at most 3 minutes.
fn close_dcf(repo: &Path, o: &CloseOpts, t: &paper::OrderTask, git: GitRun) -> Result<i32, String> {
    let today = ny_day(now_utc()).0;
    if o.symbol.is_some() == o.all {
        return Err(format!("the sleeve dcf-stocks: --symbol T or --all (one of them)\n{CLOSE_USAGE}"));
    }
    let adjustments = read_remote_adjustments(git)?;
    let tdate = remote_targets(git, &today)?.map(|(d, _)| d).unwrap_or_else(|| today.clone());
    let keys = Keys::read(repo).ok_or("no Alpaca data keys: the quotes are not readable")?;
    let pk = paper::PaperKeys::read(repo).ok_or("no paper keys (ALPACA_PAPER_KEY_ID, ALPACA_PAPER_SECRET_KEY)")?;
    let mut secrets = vec![keys.id.clone(), keys.secret.clone()];
    secrets.extend(pk.secrets());
    if let Some(closed) = clock_gate(paper::PaperKeys::read(repo), now_utc(), |k| Box::new(paper::GetOnly(Box::new(paper::RealTransport::new(k)))))? {
        return Err(format!("{closed}: no close now"));
    }
    let _order_lock = if o.send { Some(super::lock::acquire_sleeve(repo, paper::SLEEVE_DCF)?) } else { None };
    let tr: Box<dyn paper::Transport> = if o.send { Box::new(paper::RealTransport::new(pk)) } else { Box::new(paper::GetOnly(Box::new(paper::RealTransport::new(pk)))) };
    let journal_file = paper::journal_path(&algo_dir(repo), &today, "targets", paper::SLEEVE_DCF);
    std::fs::create_dir_all(journal_file.parent().unwrap_or(repo)).map_err(|e| format!("{}: {e}", journal_file.display()))?;
    let inner: Box<dyn Write> = if o.send { Box::new(std::fs::OpenOptions::new().create(true).append(true).open(&journal_file).map_err(|e| format!("{}: {e}", journal_file.display()))?) } else { Box::new(std::io::sink()) };
    let sink: Box<dyn Write> = Box::new(paper::JournalTee::new(inner, Box::new(std::io::stdout()), secrets));
    let mut r = super::targets_run::TargetsRun::new(tr, o.send, sink, (MAX_REQUESTS_PER_MIN as usize).saturating_sub(10), vec![], &tdate, vec![paper::kill_path(repo), algo_dir(repo).join("STOP")]).with_closes(daily_closes(keys.clone()));
    // The names: the one of --symbol, or every name that the sleeve holds (known after the start, which reads the ledger).
    let names = o.symbol.clone().into_iter().collect::<Vec<_>>();
    r = r.with_person_close(names, o.after_kill);
    for l in r.start(now_ms(), &adjustments, &Default::default())? {
        println!("  {l}");
    }
    if o.all {
        let all: Vec<String> = r.held.keys().cloned().collect();
        r = r.with_person_close(all, o.after_kill);
    }
    println!("fa algo close of the sleeve dcf-stocks ({}): {} (task {})", if o.send { "SEND" } else { "DRY RUN, GET only" }, if o.all { "all its names".to_string() } else { o.symbol.clone().unwrap_or_default() }, t.name);
    let feed = feed_from_env();
    let mut feeds: std::collections::BTreeMap<String, AlpacaQuotes> = Default::default();
    let end = now_ms() + 180_000;
    while now_ms() < end && !r.person_close_done() && r.failed.is_none() {
        r.step(now_ms(), &mut |n: &str| feeds.entry(n.to_string()).or_insert_with(|| AlpacaQuotes::new(DataClient::new(Client::live(keys.clone())), n, &feed)).read());
        std::thread::sleep(std::time::Duration::from_millis(2_000));
    }
    r.finish(now_ms());
    let left: Vec<String> = r.held.iter().filter(|(n, u)| **u > 0 && (o.all || o.symbol.as_deref() == Some(n.as_str()))).map(|(n, u)| format!("{n} {}", paper::fmt_units(*u))).collect();
    if left.is_empty() {
        println!("CLOSE FILLED: the sleeve dcf-stocks holds none of the names of this close");
        Ok(0)
    } else {
        println!("CLOSE NOT FILLED: still held: {} (the journal has the reasons; a part below one share that did not close is an ALERT)", left.join(", "));
        Ok(1)
    }
}

/// The options of `fa algo close`.
#[derive(Debug, Clone, PartialEq)]
pub struct CloseOpts {
    pub task: String,
    pub send: bool,
    pub after_kill: bool,
    /// The sleeve dcf-stocks (S3): the name to close (`--symbol T`), or all its names (`--all`).
    pub symbol: Option<String>,
    pub all: bool,
}

pub fn parse_close_opts(args: &[String]) -> Result<CloseOpts, String> {
    let mut o = CloseOpts { task: String::new(), send: false, after_kill: false, symbol: None, all: false };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--order-task" => o.task = it.next().cloned().ok_or("--order-task needs a value")?,
            "--send" => o.send = true,
            "--after-kill" => o.after_kill = true,
            "--symbol" => o.symbol = Some(it.next().cloned().ok_or("--symbol needs a value")?.to_uppercase()),
            "--all" => o.all = true,
            other => return Err(format!("unknown option {other}\n{CLOSE_USAGE}")),
        }
    }
    if o.task.is_empty() {
        return Err(format!("fa algo close needs --order-task NAME (the task of the sleeve in {})\n{CLOSE_USAGE}", paper::ORDER_TASKS_FILE));
    }
    if o.after_kill && !o.send {
        return Err(format!("--after-kill goes with --send\n{CLOSE_USAGE}"));
    }
    Ok(o)
}

const CLOSE_USAGE: &str = "usage: fa algo close --order-task NAME [--symbol T | --all] [--send [--after-kill]]  (--symbol or --all for the sleeve dcf-stocks)";

/// The kill gate of `fa algo close`: a kill file (the STOP file of this machine, trading/algo/KILL of the checkout, or KILL on origin/main) refuses
/// the close unless `--after-kill`. Without `--after-kill` a failed read of origin/main refuses (fail closed). `Ok(text)`: what the gate saw.
pub fn close_kill_gate(repo: &Path, git: GitRun, after_kill: bool) -> Result<String, String> {
    let local = super::marker_present(&paper::kill_path(repo)) || super::marker_present(&algo_dir(repo).join("STOP"));
    if after_kill {
        let remote = remote_file_exists(git, paper::KILL_FILE);
        return Ok(format!("kill files: local {local}, on origin/main {remote:?}; --after-kill: the close may run after a kill (the journal records it)"));
    }
    if local {
        return Err("a kill file exists (the STOP file of this machine or trading/algo/KILL): a close after a kill needs --after-kill".into());
    }
    if remote_file_exists(git, paper::KILL_FILE)? {
        return Err(format!("the kill file {} exists on origin/main: a close after a kill needs --after-kill", paper::KILL_FILE));
    }
    Ok("kill files: none".into())
}

/// `fa algo close --order-task NAME [--send [--after-kill]]`: a person closes the position of the sleeve of the task by hand (exit 0: filled, or a
/// dry run that would send; 1: refused or not filled; the last line says it).
fn close_command(repo: &Path, args: &[String]) -> Result<i32, String> {
    let o = parse_close_opts(args)?;
    match close_inner(repo, &o) {
        Ok(code) => Ok(code),
        Err(e) => {
            println!("CLOSE REFUSED: {e}");
            Ok(1)
        }
    }
}

fn close_inner(repo: &Path, o: &CloseOpts) -> Result<i32, String> {
    // The checks that make no request come first: who runs it, the kill files, the task and the envelope (before any key is read).
    paper::check_close_permission(&paper::OrderEnv::from_process(), repo, o.send)?;
    let mut git = git_runner(repo.to_path_buf(), 60);
    println!("{}", close_kill_gate(repo, &mut git, o.after_kill)?);
    let today = ny_day(now_utc()).0;
    let read_file = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let tasks = paper::parse_order_tasks(&read_file(&repo.join(paper::ORDER_TASKS_FILE))?)?;
    let t = tasks.iter().find(|t| t.name == o.task).ok_or_else(|| format!("--order-task {}: no such task in {}", o.task, paper::ORDER_TASKS_FILE))?.clone();
    paper::admit_send(repo, Some(&o.task), &today, &read_file)?;
    if t.strategy == paper::STRATEGY_TARGETS {
        return close_dcf(repo, o, &t, &mut git);
    }
    let instrument = Instrument::parse(&t.instrument)?;
    if t.sleeve != paper::sleeve_for(instrument) {
        return Err(format!("task {}: the sleeve {} is not the sleeve of the instrument {} that this code closes", t.name, t.sleeve, t.instrument));
    }
    let adjustments = read_remote_adjustments(&mut git)?;
    let keys = Keys::read(repo).ok_or("no Alpaca data keys (APCA_API_KEY_ID, APCA_API_SECRET_KEY): the quote and the daily closes are not readable")?;
    let paper_keys = paper::PaperKeys::read(repo).ok_or("no paper keys (ALPACA_PAPER_KEY_ID, ALPACA_PAPER_SECRET_KEY): the state at the broker is not readable")?;
    let mut secrets = vec![keys.id.clone(), keys.secret.clone()];
    secrets.extend(paper_keys.secrets());
    if let Some(closed) = clock_gate(paper::PaperKeys::read(repo), now_utc(), |k| Box::new(paper::GetOnly(Box::new(paper::RealTransport::new(k)))))? {
        return Err(format!("{closed}: no close now"));
    }
    // A dry run reads with GET only (the transport refuses any other method) and sends nothing.
    // One order process at a time on this machine (S3): held to the end of the close.
    let _order_lock = if o.send { Some(super::lock::acquire_sleeve(repo, &t.sleeve)?) } else { None };
    let mode = if o.send { paper::choose_mode(true, Some(paper_keys), |k| Box::new(paper::RealTransport::new(k)))? } else { paper::Mode::Send(Box::new(paper::GetOnly(Box::new(paper::RealTransport::new(paper_keys)))), secrets.clone()) };
    let date = today.clone();
    let order_file = paper::journal_path(&algo_dir(repo), &date, &t.strategy, &t.sleeve);
    std::fs::create_dir_all(order_file.parent().unwrap_or(repo)).map_err(|e| format!("{}: {e}", order_file.display()))?;
    let prior = std::fs::read_to_string(&order_file).unwrap_or_default();
    // The journal of the sleeve (a --send close); a dry run prints its lines only.
    let inner: Box<dyn Write> = if o.send { Box::new(std::fs::OpenOptions::new().create(true).append(true).open(&order_file).map_err(|e| format!("{}: {e}", order_file.display()))?) } else { Box::new(std::io::sink()) };
    let sink: Box<dyn Write> = Box::new(paper::JournalTee::new(inner, Box::new(std::io::stdout()), secrets));
    let mut h = paper::PaperHook::new(mode, &t.symbol, &t.strategy, algo_dir(repo).join("STOP"), sink, &prior, (MAX_REQUESTS_PER_MIN as usize).saturating_sub(10))
        .with_kill_file(paper::kill_path(repo))
        .with_sleeve(&t.sleeve)
        .with_adjustments(adjustments)
        .with_closes(daily_closes(keys.clone()));
    if instrument == Instrument::Option {
        h = h.with_options(Box::new(AlpacaOptionFeed::new(Client::live(keys.clone())))).with_task_end(Some(t.end.clone()));
    }
    h = h.with_close(o.after_kill, !o.send);
    println!("fa algo close: sleeve {} ({} {}), {} on the paper host {}, journal {}", t.sleeve, t.instrument, t.symbol, if o.send { "SEND" } else { "DRY RUN (GET only)" }, paper::PAPER_HOST, order_file.display());
    for l in h.start(now_ms(), Err("not read: a close only sells".into()), &paper::peak_path(&algo_dir(repo)))? {
        println!("  {l}");
    }
    // The stock quote: the stock sleeve, and the option sleeve's shares of an exercise (a held call uses the option feed).
    let quote = AlpacaQuotes::new(DataClient::new(Client::live(keys)), &t.symbol, &feed_from_env()).read();
    match h.close_send(now_ms(), quote) {
        Ok(text) => println!("{text}"),
        Err(e) => {
            h.close_finish();
            return Err(e);
        }
    }
    if !o.send {
        h.close_finish();
        println!("CLOSE DRY RUN: nothing was sent");
        return Ok(0);
    }
    // Wait for the fill: the order is read every 2 s and cancelled after 30 s (the cancel counts as an order); then its final status.
    let end = now_ms() + paper::ORDER_TTL_MS + 30_000;
    while now_ms() < end {
        std::thread::sleep(std::time::Duration::from_millis(paper::POLL_EVERY_MS as u64));
        if let Some((status, filled, qty, avg)) = h.close_poll(now_ms()) {
            h.close_finish();
            println!("CLOSE {}: status {status}, filled {filled} of {qty}{}", if filled == qty { "FILLED" } else { "NOT FILLED" }, if filled > 0 { format!(" at {avg:.4}") } else { String::new() });
            return Ok(if filled == qty { 0 } else { 1 });
        }
    }
    let why = h.close_finish();
    println!("CLOSE STATUS NOT KNOWN after {} s{}: an open order is cancelled at the exit; check the paper account", (paper::ORDER_TTL_MS + 30_000) / 1000, why.map(|w| format!(" ({w})")).unwrap_or_default());
    Ok(1)
}

fn run(repo: &Path, args: &[String]) -> Result<i32, String> {
    let o = parse_opts(args)?;
    if o.strategy == paper::STRATEGY_TARGETS {
        return run_targets(repo, &o);
    }
    let today = ny_day(now_utc()).0;
    // The kill file, the mode and the machine checks come first: a refused run makes no request at all.
    check_kill_file(repo)?;
    if o.order_task.is_some() {
        check_remote_kill(&mut git_runner(repo.to_path_buf(), 60))?;
    }
    let read_file = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let mode = plan_mode_with(&o, repo, &paper::OrderEnv::from_process(), &today, || admission(repo, o.close_only, o.order_task.as_deref(), &today, &read_file), || paper::PaperKeys::read(repo), |k| Box::new(paper::RealTransport::new(k)))?;
    // One order process at a time on this machine (S3): a second one waits at most 60 s, then refuses. The lock is held to the end of the run.
    let _order_lock = if matches!(mode, Some(paper::Mode::Send(..))) { Some(super::lock::acquire_sleeve(repo, paper::sleeve_for(o.instrument))?) } else { None };
    if matches!(mode, Some(paper::Mode::Send(..))) {
        if o.close_only {
            // A close-only run only sells the held call to close, so a breach does not block it (the breach of 6 e on the day before the last trading day
            // would otherwise block the very run that closes the call). The result of the gate is printed.
            match breach_start_gate(repo, paper::sleeve_for(o.instrument), now_utc()) {
                Ok(()) => println!("breach start gate: clear"),
                Err(e) => println!("breach start gate: NOT applied to a close-only run (it only lowers the risk); a normal start would be refused: {e}"),
            }
        } else {
            breach_start_gate(repo, paper::sleeve_for(o.instrument), now_utc())?;
        }
    }
    let keys = Keys::read(repo).ok_or("no Alpaca keys: set APCA_API_KEY_ID and APCA_API_SECRET_KEY (environment or .env). They must be paper keys or data keys, never live keys")?;
    let paper_keys = paper::PaperKeys::read(repo);
    // The keys are taken out of each journal line that goes to stdout (an order task).
    let mut secrets = vec![keys.id.clone(), keys.secret.clone()];
    secrets.extend(paper_keys.iter().flat_map(|k| k.secrets()));
    if paper_keys.is_none() {
        println!("start gate: no paper keys, so no request to the trading host; the New York hours rule is used (holidays are not known without the clock)");
    }
    if let Some(name) = &o.order_task {
        println!("order task: {name} ({}); each journal line is also printed with the prefix '{}'", if o.send { "permission checked against trading/algo/order-tasks.toml" } else { "named in a dry run: the permission is checked at --send only" }, paper::JOURNAL_PREFIX);
    }
    let closed = clock_gate(paper_keys, now_utc(), |k| Box::new(paper::RealTransport::new(k)))?;
    // A dry run of an order task reads the state at the broker with GET only (also when the market is closed): the dry-run firing shows what a --send run would see.
    if o.order_task.is_some() && !o.send && o.broker.is_some() {
        if let Some(k) = paper::PaperKeys::read(repo) {
            let mut t = paper::GetOnly(Box::new(paper::RealTransport::new(k)));
            let report = read_remote_adjustments(&mut git_runner(repo.to_path_buf(), 60)).and_then(|adj| if o.instrument == Instrument::Option { paper::dry_option_state_report(&mut t, &o.symbol, &o.strategy, now_utc(), &adj) } else { paper::dry_state_report(&mut t, &o.symbol, &o.strategy, now_utc(), &adj) });
            match report {
                Ok(lines) => lines.iter().for_each(|l| println!("{l}")),
                Err(e) => println!("state at the broker: not read ({e}); a --send run would refuse to start"),
            }
        } else {
            println!("state at the broker: not read (no paper keys)");
        }
    }
    if let Some(closed) = closed {
        println!("{closed}");
        return Ok(0);
    }
    if o.close_only {
        let Some(mode) = mode else { return Err("--close-only needs a paper broker run (--send)".into()) };
        return close_only_run(repo, &o, mode, keys, secrets, &today);
    }
    let mut cfg = config(&o, repo, "")?;
    cfg.kill_file = Some(paper::kill_path(repo));
    let date = ny_day(now_utc()).0;
    let dir = algo_dir(repo).join(&date);
    let sleeve = paper::sleeve_for(o.instrument);
    let journal = open_new(&sim_file(&dir, &o.strategy, sleeve, "journal.jsonl"))?;
    let mut inputs = open_new(&sim_file(&dir, &o.strategy, sleeve, "inputs.jsonl"))?;
    let mut demo = Demo::new();
    let (warm_text, warm_last) = warm_up_outcome(warm_up(&mut demo, &keys, &o.symbol), mode.is_some())?;
    let feed_name = format!("alpaca {} quotes, polled every {} s (not the NBBO)", feed_from_env(), o.poll_secs);
    cfg.feed = feed_name.clone();
    // The paper broker: the simulator stays, and the hook gets each decision.
    let mut hook = None;
    if let Some(mode) = mode {
        cfg.long_only = true;
        cfg.max_pos = cfg.max_pos.min(paper::LIMITS.max_qty);
        let order_file = paper::journal_path(&algo_dir(repo), &date, &o.strategy, paper::sleeve_for(o.instrument));
        std::fs::create_dir_all(order_file.parent().unwrap_or(&dir)).map_err(|e| format!("{}: {e}", order_file.display()))?;
        let prior = std::fs::read_to_string(&order_file).unwrap_or_default();
        let sink = std::fs::OpenOptions::new().create(true).append(true).open(&order_file).map_err(|e| format!("{}: {e}", order_file.display()))?;
        let sink: Box<dyn Write> = if o.order_task.is_some() { Box::new(paper::JournalTee::new(Box::new(sink), Box::new(std::io::stdout()), secrets.clone())) } else { Box::new(sink) };
        // Step B reads the option quote of the held contract in each loop too, so the data poll counts twice.
        let data_polls = if o.instrument == Instrument::Option { 2.0 } else { 1.0 };
        let budget = (MAX_REQUESTS_PER_MIN as usize).saturating_sub((requests_per_min(o.poll_secs, 1) * data_polls).ceil() as usize);
        // The adjustments of the ledger come from origin/main (fail closed); the daily closes rebuild the peak of the sleeve P&L at the start.
        let adjustments = read_remote_adjustments(&mut git_runner(repo.to_path_buf(), 60))?;
        let mut h = paper::PaperHook::new(mode, &o.symbol, &o.strategy, cfg.stop_file.clone(), sink, &prior, budget)
            .with_kill_file(paper::kill_path(repo))
            .with_sleeve(paper::sleeve_for(o.instrument))
            .with_adjustments(adjustments)
            .with_closes(daily_closes(keys.clone()));
        // The flag `flat_at_close` of the task (default false: the position may stay overnight).
        let task_list = std::fs::read_to_string(repo.join(paper::ORDER_TASKS_FILE)).ok().and_then(|t| paper::parse_order_tasks(&t).ok()).unwrap_or_default();
        h = h.with_flat_at_close(paper::task_for(&task_list, o.order_task.as_deref(), paper::sleeve_for(o.instrument)).is_some_and(|t| t.flat_at_close));
        if o.instrument == Instrument::Option {
            // The end of the order task: an entry whose expiry is after it is refused. A file that cannot be read gives none: a real entry is refused then.
            let tasks = std::fs::read_to_string(repo.join(paper::ORDER_TASKS_FILE)).ok().and_then(|t| paper::parse_order_tasks(&t).ok()).unwrap_or_default();
            h = h.with_options(Box::new(AlpacaOptionFeed::new(Client::live(keys.clone())))).with_task_end(paper::task_end_for(&tasks, o.order_task.as_deref(), paper::sleeve_for(o.instrument)));
        }
        println!("host machine: {}", paper::host_name());
        let lines = if h.is_send() { h.start(now_ms(), read_adv(&keys, &o.symbol, &date), &paper::peak_path(&algo_dir(repo)))? } else { h.start_dry() };
        println!("paper broker: {} (host constant {}), order journal {}", if h.is_send() { "SEND" } else { "dry run" }, paper::PAPER_HOST, order_file.display());
        for l in lines {
            println!("  {l}");
        }
        println!("  account check result (paper: yes or no): {}", h.paper_check);
        println!("  limits (paper table): {}, limit orders, day orders, long only, no margin, at most {} orders a minute and {} a day, loss stop {}% of the capital", if o.instrument == Instrument::Option { "1 long call contract (control 6 a to e), no put, no short leg, no multi-leg order, no exercise by the program" } else { "1 share, no option" }, paper::LIMITS.orders_per_min, paper::LIMITS.orders_per_day, paper::LIMITS.day_loss_pct);
        cfg.max_loss = cfg.max_loss.min(h.day_loss_limit());
        hook = Some(h);
    }
    println!("{warm_text}");
    println!("{}", describe("run (live quotes, simulated fills)", &o, &demo, &feed_name));
    println!("  kill file (create it to stop; the simulator flattens, the broker position is kept): {}", absolute(&cfg.stop_file).display());
    println!("  kill file of the repo (committed on main, stops every run at its start and at its next loop): {}", absolute(&paper::kill_path(repo)).display());
    println!("  a restart on the same day resets the simulator max loss to 0 (the broker day loss stop reads the fills of the day from the broker)");
    println!("  quotes older than {} s, or older than the open, are skipped", o.stale_secs);
    println!("  request rate: {:.0} a minute for {} symbol(s) (limit {MAX_REQUESTS_PER_MIN:.0}; the plan allows 200 for the whole account)", requests_per_min(o.poll_secs, 1), 1);
    println!("  files: {}", dir.display());
    if cfg.stop_file.exists() {
        return Err(format!("the kill file {} exists: remove it to start", cfg.stop_file.display()));
    }
    let feed = AlpacaQuotes::new(DataClient::new(Client::live(keys)), &o.symbol, &feed_from_env());
    let mut live = Live::new(feed, &o.symbol, (o.poll_secs * 1000.0) as u64, cfg.until_secs, o.stale_secs, cfg.stop_file.clone(), Box::new(now_ms), Box::new(|ms| std::thread::sleep(std::time::Duration::from_millis(ms)))).with_kill_file(paper::kill_path(repo));
    let started = std::time::Instant::now();
    let broker_note = serde_json::json!({"name": o.broker, "send": o.send, "host_machine": paper::host_name(), "order_task": o.order_task});
    let engine_sink: Box<dyn Write> = if o.order_task.is_some() { Box::new(paper::JournalTee::new(Box::new(journal), Box::new(std::io::stdout()), secrets)) } else { Box::new(journal) };
    let mut engine = Engine::new(cfg, demo, Some(engine_sink));
    if let Some(h) = hook {
        if let Some((qty, entry)) = h.start_position() {
            // Step B: the simulator trades the stock, so its start position is priced at the last SPY close (the option premium is not a stock price).
            // The warm-up is required for a broker run, so the SPY close is known; the premium is never used as the SPY price.
            let entry = if o.instrument == Instrument::Option { warm_last.ok_or("the SPY start price of the simulator is not known (no warm-up): no start")? } else { entry };
            engine = engine.with_start_position(qty, entry);
        }
        engine = engine.with_hook(Box::new(h));
    }
    let s = drive(&mut live, &mut engine, Some(&mut inputs));
    let minutes = started.elapsed().as_secs_f64() / 60.0;
    let reqs = live.requests();
    println!("{}", s.text());
    println!("requests: {reqs} in {minutes:.1} minutes = {:.1} a minute", if minutes > 0.0 { reqs as f64 / minutes } else { 0.0 });
    save_summary(&sim_file(&dir, &o.strategy, sleeve, "summary.json"), &s, serde_json::json!({"mode": "live", "sleeve": sleeve, "date": date, "requests": reqs, "requests_per_min": if minutes > 0.0 { reqs as f64 / minutes } else { 0.0 }, "broker": broker_note}))?;
    report_to_harness("run", &date, &o, &s);
    Ok(0)
}

/// `fa algo run ... --instrument option --send --order-task NAME --close-only`: the close-only firing of the option sleeve (control 6 e). It has the
/// checks of a `--send` run (the caller did them: the kill files, the admission and the envelope before any key, the sleeve lock, the clock), the
/// reconcile at its start and the journal of the sleeve. It reads the sleeve, and only sells the held call to close, inside the close window.
fn close_only_run(repo: &Path, o: &Opts, mode: paper::Mode, keys: Keys, secrets: Vec<String>, date: &str) -> Result<i32, String> {
    let sleeve = paper::sleeve_for(o.instrument);
    let order_file = paper::journal_path(&algo_dir(repo), date, &o.strategy, sleeve);
    std::fs::create_dir_all(order_file.parent().unwrap_or(repo)).map_err(|e| format!("{}: {e}", order_file.display()))?;
    let prior = std::fs::read_to_string(&order_file).unwrap_or_default();
    let inner = std::fs::OpenOptions::new().create(true).append(true).open(&order_file).map_err(|e| format!("{}: {e}", order_file.display()))?;
    let sink: Box<dyn Write> = Box::new(paper::JournalTee::new(Box::new(inner), Box::new(std::io::stdout()), secrets));
    let adjustments = read_remote_adjustments(&mut git_runner(repo.to_path_buf(), 60))?;
    let tasks = std::fs::read_to_string(repo.join(paper::ORDER_TASKS_FILE)).ok().and_then(|t| paper::parse_order_tasks(&t).ok()).unwrap_or_default();
    let budget = (MAX_REQUESTS_PER_MIN as usize).saturating_sub(10);
    let mut h = paper::PaperHook::new(mode, &o.symbol, &o.strategy, algo_dir(repo).join("STOP"), sink, &prior, budget)
        .with_kill_file(paper::kill_path(repo))
        .with_sleeve(sleeve)
        .with_adjustments(adjustments)
        .with_closes(daily_closes(keys.clone()))
        .with_options(Box::new(AlpacaOptionFeed::new(Client::live(keys.clone()))))
        .with_task_end(paper::task_end_for(&tasks, o.order_task.as_deref(), sleeve))
        .with_close_only();
    println!("host machine: {}", paper::host_name());
    println!("fa algo run --close-only: sleeve {sleeve} (option {}), SEND on the paper host {}, journal {}; it sells the held call to close and sends no order that opens or adds", o.symbol, paper::PAPER_HOST, order_file.display());
    for l in h.start(now_ms(), read_adv(&keys, &o.symbol, date), &paper::peak_path(&algo_dir(repo)))? {
        println!("  {l}");
    }
    let end = h.close_only_run(&mut now_ms, &mut |ms| std::thread::sleep(std::time::Duration::from_millis(ms)), (o.poll_secs * 1000.0) as u64, until_secs(&o.until)?);
    println!("{}", end.line());
    Ok(end.code())
}

/// An absolute path for the print (no `canonicalize`: the file need not exist).
fn absolute(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf())
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn replay(repo: &Path, args: &[String]) -> Result<i32, String> {
    let o = parse_opts(args)?;
    let date = o.date.clone().ok_or("fa algo replay needs --date YYYY-MM-DD")?;
    let dir = algo_dir(repo).join(&date);
    let sleeve = paper::sleeve_for(o.instrument);
    let recorded = Some(sim_file(&dir, &o.strategy, sleeve, "inputs.jsonl")).filter(|p| p.exists()).unwrap_or_else(|| dir.join(format!("{}-inputs.jsonl", o.strategy)));
    let (inputs, source, feed, bar_minutes) = if recorded.exists() {
        (read_recorded(&recorded)?, format!("recorded inputs {}", recorded.display()), "recorded live quotes (alpaca, not the NBBO)".to_string(), None)
    } else {
        let store = Store::from_env(repo);
        let (v, name, minutes) = read_stored_bars(store.dir(), &o.symbol, &date)?;
        (v, format!("stored bars {name} in {}", store.dir().display()), format!("stored {minutes}-minute bars {name} (the spread of a bar is the assumed {} USD)", super::source::BAR_SPREAD), Some(minutes))
    };
    let cfg = config(&o, repo, &feed)?;
    let demo = Demo::new();
    println!("{}", describe("replay", &o, &demo, &feed));
    println!("  source: {source} ({} inputs)", inputs.len());
    if let Some(m) = bar_minutes {
        println!("  bar mode: the strategy decides on a bar close and an order fills at the OPEN of the next bar. The time of the fill after the decision is the gap between the bars (0 s for bars that follow each other), not {} ms.", o.latency_ms);
        println!("  the bars are {m} minute(s) long: the demo window of 20 closes is {} minutes", 20 * m);
        if o.latency_ms > 0 {
            println!("  WARNING: --latency-ms {} is not applied in bar mode: a bar has no time inside it, and the real latency is below the bar length ({} s)", o.latency_ms, m * 60);
        }
    }
    if cfg.stop_file.exists() {
        println!("  note: the kill file {} exists: the replay stops at its first input", absolute(&cfg.stop_file).display());
    }
    let journal = open_new(&sim_file(&dir, &o.strategy, sleeve, "replay-journal.jsonl"))?;
    let mut engine = Engine::new(cfg, demo, Some(Box::new(journal)));
    let s = drive(&mut Replay::new(inputs), &mut engine, None);
    println!("{}", s.text());
    save_summary(&sim_file(&dir, &o.strategy, sleeve, "replay-summary.json"), &s, serde_json::json!({"mode": "replay", "date": date, "source": source}))?;
    report_to_harness("replay", &date, &o, &s);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trading::algo::source::Replay;
    use crate::trading::algo::Input;

    const TODAY: &str = "2026-11-30";

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn the_daily_closes_ask_alpaca_for_the_dot_form_and_keep_each_close_under_each_name() {
        // 2026-12-08: BF-B and MOG-A of the benchmark list made two chunks HTTP 400 ("invalid symbol: BF-B"), and the held ADT, CAG and MGM had no close.
        let names: Vec<String> = ["ADT", "BF-B", "BF.B", "MOG-A"].iter().map(|s| s.to_string()).collect();
        let m = alpaca_symbols_of(&names);
        assert_eq!(m.keys().cloned().collect::<Vec<_>>(), ["ADT", "BF.B", "MOG.A"]);
        assert!(m.keys().all(|k| !k.contains('-')));
        assert_eq!(m["BF.B"], ["BF-B", "BF.B"]);
        assert_eq!(m["MOG.A"], ["MOG-A"]);
        assert_eq!(m["ADT"], ["ADT"]);
    }

    #[test]
    fn the_simulator_files_of_a_day_carry_the_sleeve_and_the_stop_file_stays_one() {
        let dir = Path::new("/r/data/processed/algo/2026-12-01");
        let a = sim_file(dir, "demo", paper::sleeve_for(Instrument::Stock), "inputs.jsonl");
        let b = sim_file(dir, "demo", paper::sleeve_for(Instrument::Option), "inputs.jsonl");
        assert_eq!(a, Path::new("/r/data/processed/algo/2026-12-01/demo-spy-a-inputs.jsonl"));
        assert_eq!(b, Path::new("/r/data/processed/algo/2026-12-01/demo-spy-opt-b-inputs.jsonl"));
        assert_ne!(sim_file(dir, "demo", "spy-a", "journal.jsonl"), sim_file(dir, "demo", "spy-opt-b", "journal.jsonl"));
        assert_ne!(sim_file(dir, "demo", "spy-a", "summary.json"), sim_file(dir, "demo", "spy-opt-b", "summary.json"));
        // One STOP file for the machine: both sleeves read the same path.
        let o1 = opts("--strategy demo --broker alpaca-paper");
        let o2 = opts("--strategy demo --broker alpaca-paper --instrument option");
        assert_eq!(config(&o1, Path::new("/r"), "x").unwrap().stop_file, config(&o2, Path::new("/r"), "x").unwrap().stop_file);
    }

    #[test]
    fn poll_rate_is_limited() {
        assert!((requests_per_min(DEFAULT_POLL_SECS, 1) - 30.0).abs() < 1e-9);
        assert!(parse_opts(&args("--strategy demo")).is_ok());
        assert!(parse_opts(&args("--strategy demo --poll-secs 1")).is_ok()); // 60 a minute: the whole 60 of one sleeve (S3)
        assert!(parse_opts(&args("--strategy demo --poll-secs 0.75")).unwrap_err().contains("80 requests"));
        assert!(parse_opts(&args("--strategy demo --poll-secs 0.5")).unwrap_err().contains("120 requests"));
        let e = parse_opts(&args("--strategy demo --poll-secs 0.4")).unwrap_err();
        assert!(e.contains("150 requests"), "{e}");
        assert!(parse_opts(&args("--strategy other")).is_err());
        assert!(parse_opts(&args("--strategy demo --until 25:00")).is_err());
    }

    // ---- the mode choice and the start gate (the mutant `send = true` must fail here)

    struct Nop(std::rc::Rc<std::cell::Cell<usize>>, String);
    impl paper::Transport for Nop {
        fn send(&mut self, _m: paper::Method, _u: &str, _b: Option<&str>) -> Result<paper::Reply, String> {
            self.0.set(self.0.get() + 1);
            Ok(paper::Reply { status: 200, body: self.1.clone() })
        }
    }

    fn opts(s: &str) -> Opts {
        parse_opts(&args(s)).unwrap()
    }

    #[test]
    fn the_close_only_flag_needs_the_option_sleeve_send_and_an_order_task() {
        let base = "--strategy demo --symbol SPY --broker alpaca-paper --instrument option --poll-secs 5 --until 15:55";
        let o = opts(&format!("{base} --send --order-task paper-spy-option-b --close-only"));
        assert!(o.close_only && o.send && o.instrument == Instrument::Option);
        assert!(!opts(&format!("{base} --send --order-task paper-spy-option-b")).close_only);
        // Each missing part refuses: no --send (a dry close-only is not built), no order task, the stock instrument.
        for bad in [format!("{base} --order-task paper-spy-option-b --close-only"), format!("{base} --send --close-only"), "--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --send --order-task paper-spy-step-a --close-only".to_string()] {
            let e = parse_opts(&args(&bad)).unwrap_err();
            assert!(e.contains("--close-only needs"), "{bad}: {e}");
        }
        assert!(USAGE.contains("--close-only") && USAGE.contains("CLOSE FILLED"));
    }

    fn host_env(name: &str, text: Option<&str>, vars: &[&str]) -> paper::OrderEnv {
        let dir = std::env::temp_dir().join(format!("fa-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("order-host");
        if let Some(t) = text {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&file, t).unwrap();
        }
        paper::OrderEnv { vars: vars.iter().map(|s| s.to_string()).collect(), host_file: Some(file), hostname: "box-1".into(), windows: false, entrypoint: None }
    }

    fn make(count: &std::rc::Rc<std::cell::Cell<usize>>) -> impl FnOnce(paper::PaperKeys) -> Box<dyn paper::Transport> {
        let c = count.clone();
        move |_k| Box::new(Nop(c, "{}".into()))
    }

    #[test]
    fn without_send_the_mode_is_a_dry_run_even_when_the_paper_keys_are_set() {
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let repo = Path::new("/repo");
        // Even a good host file and set keys: no --send is a dry run, the keys are never read, no transport is made.
        let env = host_env("dry-keys", Some("box-1\n"), &["PATH"]);
        let keys = || -> Option<paper::PaperKeys> { panic!("the keys were read without --send") };
        let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made without --send") };
        let m = plan_mode(&opts("--strategy demo --broker alpaca-paper"), repo, &env, TODAY, keys, boom).unwrap();
        assert!(matches!(m, Some(paper::Mode::DryRun)));
        // Keys that are set do not change it.
        let m = plan_mode(&opts("--strategy demo --broker alpaca-paper"), repo, &env, TODAY, || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).unwrap();
        assert!(matches!(m, Some(paper::Mode::DryRun)));
        assert_eq!(count.get(), 0);
        // No broker: no mode at all.
        assert!(plan_mode(&opts("--strategy demo"), repo, &env, TODAY, || None, make(&count)).unwrap().is_none());
    }

    #[test]
    fn send_without_a_broker_is_an_error_and_a_foreign_broker_is_refused() {
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let env = host_env("nobroker", Some("box-1\n"), &["PATH"]);
        let mut o = opts("--strategy demo");
        o.send = true; // parse_opts refuses this form; the mode choice refuses it too
        assert!(plan_mode(&o, Path::new("/repo"), &env, TODAY, || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).is_err());
        assert!(parse_opts(&args("--strategy demo --send")).is_err());
        assert!(parse_opts(&args("--strategy demo --broker alpaca-live --send")).is_err());
        assert_eq!(count.get(), 0);
    }

    #[test]
    fn send_makes_a_transport_only_on_an_order_host_with_keys() {
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let o = opts("--strategy demo --broker alpaca-paper --send");
        let keys = || Some(paper::PaperKeys::new("k-1234", "s-1234"));
        // The good machine: the mode is Send, and no request was made by choosing it.
        let env = host_env("send-ok", Some("box-1\n"), &["PATH"]);
        assert!(matches!(plan_mode(&o, Path::new("/repo"), &env, TODAY, keys, make(&count)).unwrap(), Some(paper::Mode::Send(..))));
        assert_eq!(count.get(), 0);
        // A cloud session, a missing file, another host name: refused, and the keys are not even read.
        let no_keys = || -> Option<paper::PaperKeys> { panic!("the keys were read before the machine check") };
        let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made") };
        for (name, text, vars, word) in [("cloud", Some("box-1\n"), vec!["CLAUDECODE"], "Claude Code or cloud session"), ("missing", None, vec!["PATH"], "mkdir"), ("other", Some("else\n"), vec!["PATH"], "not the host name")] {
            let env = host_env(&format!("send-{name}"), text, &vars);
            let e = plan_mode(&o, Path::new("/repo"), &env, TODAY, no_keys, boom).err().unwrap_or_else(|| panic!("{name} was not refused"));
            assert!(e.contains(word), "{name}: {e}");
        }
        // --send on the good machine without the paper keys: refused.
        let e = plan_mode(&o, Path::new("/repo"), &env, TODAY, || None, make(&count)).err().unwrap();
        assert!(e.contains("ALPACA_PAPER_KEY_ID") && e.contains("No request was made"), "{e}");
    }

    #[test]
    fn the_start_gate_without_paper_keys_makes_no_request_and_with_keys_reads_the_clock_once() {
        let monday = 1_790_000_000i64; // 10:13:20 New York
        let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made without the paper keys") };
        assert_eq!(clock_gate(None, monday, boom).unwrap(), None);
        let closed = clock_gate(None, monday + 5 * 86_400, boom).unwrap().unwrap();
        assert!(closed.contains("New York hours rule") && closed.contains("holidays are not known"), "{closed}");
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let c = count.clone();
        let open = clock_gate(Some(paper::PaperKeys::new("k-1234", "s-1234")), monday, move |_| Box::new(Nop(c, "{\"is_open\": false, \"next_open\": \"2026-09-22T09:30:00-04:00\"}".into()))).unwrap();
        assert_eq!(open.unwrap(), "market closed (Alpaca clock): next open 2026-09-22T09:30:00-04:00");
        assert_eq!(count.get(), 1, "one clock read");
        // An unreadable clock refuses to start.
        let c = count.clone();
        let e = clock_gate(Some(paper::PaperKeys::new("k-1234", "s-1234")), monday, move |_| Box::new(Nop(c, "nonsense".into()))).unwrap_err();
        assert!(e.contains("fail closed"), "{e}");
    }

    #[test]
    fn order_task_options_and_the_kill_file_of_the_repo() {
        let o = opts("--strategy demo --broker alpaca-paper --order-task paper-spy-step-a");
        assert_eq!(o.order_task.as_deref(), Some("paper-spy-step-a"));
        assert!(parse_opts(&args("--strategy demo --order-task x")).is_err(), "a task needs the broker");
        assert!(parse_opts(&args("--strategy demo --broker alpaca-paper --order-task")).is_err());
        assert!(opts("--strategy demo").order_task.is_none());
        let dir = std::env::temp_dir().join(format!("fa-cli-kill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("trading").join("algo")).unwrap();
        assert!(check_kill_file(&dir).is_ok());
        std::fs::write(dir.join("trading").join("algo").join("KILL"), "stop\n").unwrap();
        let e = check_kill_file(&dir).unwrap_err();
        assert!(e.contains("kill file") && e.contains("KILL") && e.contains("no run starts"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
        // The replay does not read it (a replay changes nothing at a broker).
        assert!(config(&opts("--strategy demo"), &dir, "x").unwrap().kill_file.is_none());
    }

    #[test]
    fn the_kill_file_on_origin_main_stops_a_run_and_any_error_stops_it_too() {
        let run = |script: Vec<Result<(i32, String), String>>| {
            let mut it = script.into_iter();
            let mut calls: Vec<String> = vec![];
            let r = check_remote_kill(&mut |a: &[&str]| {
                calls.push(a.join(" "));
                it.next().unwrap_or(Err("no more answers".into()))
            });
            (r, calls)
        };
        let ok = || Ok((0, String::new()));
        let missing = || Ok((128, "fatal: path 'trading/algo/KILL' does not exist in 'origin/main'".to_string()));
        // Clean: fetched, readable, no file.
        let (r, calls) = run(vec![ok(), ok(), missing()]);
        assert!(r.is_ok());
        assert_eq!(calls, vec!["fetch origin main", "rev-parse --verify --quiet origin/main^{commit}", "cat-file -e origin/main:trading/algo/KILL"]);
        // The file exists: stop.
        assert!(run(vec![ok(), ok(), ok()]).0.unwrap_err().contains("exists on origin/main"));
        // Each error stops (fail closed): the fetch, the ref, the read, a timeout, an unknown message.
        for (name, script) in [
            ("fetch code", vec![Ok((1, "could not resolve host".to_string()))]),
            ("fetch error", vec![Err("git timed out after 60 s".to_string())]),
            ("no ref", vec![ok(), Ok((1, String::new()))]),
            ("read error", vec![ok(), ok(), Err("git did not start".to_string())]),
            ("unknown message", vec![ok(), ok(), Ok((128, "fatal: unable to read tree".to_string()))]),
        ] {
            let e = run(script).0.unwrap_err();
            assert!(e.contains("fail closed"), "{name}: {e}");
        }
    }

    #[test]
    fn the_real_git_runner_sees_a_kill_file_committed_to_main_and_a_missing_origin() {
        let dir = std::env::temp_dir().join(format!("fa-cli-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |wd: &Path, a: &[&str]| {
            let st = std::process::Command::new("git").arg("-C").arg(wd).args(["-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "init.defaultBranch=main"]).args(a).output().unwrap();
            assert!(st.status.success(), "{a:?}: {}", String::from_utf8_lossy(&st.stderr));
        };
        let (origin, work) = (dir.join("origin.git"), dir.join("work"));
        std::fs::create_dir_all(&origin).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        git(&origin, &["init", "--bare"]);
        git(&work, &["init"]);
        git(&work, &["remote", "add", "origin", origin.to_str().unwrap()]);
        std::fs::write(work.join("README"), "x").unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-m", "one"]);
        git(&work, &["branch", "-M", "main"]);
        git(&work, &["push", "origin", "main"]);
        assert!(check_remote_kill(&mut git_runner(work.clone(), 60)).is_ok(), "no file on main: the run may go");
        std::fs::create_dir_all(work.join("trading").join("algo")).unwrap();
        std::fs::write(work.join("trading").join("algo").join("KILL"), "stop").unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-m", "kill"]);
        git(&work, &["push", "origin", "main"]);
        // A second checkout that does not have the file in its working tree still sees it on origin.
        let other = dir.join("other");
        git(&dir, &["clone", origin.to_str().unwrap(), other.to_str().unwrap()]);
        git(&other, &["reset", "--hard", "HEAD~1"]);
        assert!(!other.join("trading").join("algo").join("KILL").exists());
        assert!(check_remote_kill(&mut git_runner(other.clone(), 60)).unwrap_err().contains("exists on origin/main"));
        // The origin is gone: the fetch fails, and the run is stopped.
        git(&work, &["remote", "set-url", "origin", dir.join("nowhere.git").to_str().unwrap()]);
        assert!(check_remote_kill(&mut git_runner(work.clone(), 60)).unwrap_err().contains("fail closed"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_untracked_report_form_is_refused_and_the_same_form_on_main_is_admitted() {
        let dir = std::env::temp_dir().join(format!("fa-cli-report-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let git = |wd: &Path, a: &[&str]| {
            let st = std::process::Command::new("git").arg("-C").arg(wd).args(["-c", "user.email=t@example.com", "-c", "user.name=t", "-c", "init.defaultBranch=main"]).args(a).output().unwrap();
            assert!(st.status.success(), "{a:?}: {}", String::from_utf8_lossy(&st.stderr));
        };
        let (origin, work) = (dir.join("origin.git"), dir.join("work"));
        std::fs::create_dir_all(&origin).unwrap();
        std::fs::create_dir_all(work.join("trading/algo")).unwrap();
        std::fs::create_dir_all(work.join("reports")).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        std::fs::copy(root.join(paper::ENVELOPE_FILE), work.join(paper::ENVELOPE_FILE)).unwrap();
        let tasks = std::fs::read_to_string(root.join(paper::ORDER_TASKS_FILE)).unwrap().replacen("name = \"paper-spy-step-a\"\n", "name = \"paper-spy-step-a\"\nreport = \"reports/r.json\"\n", 1);
        std::fs::write(work.join(paper::ORDER_TASKS_FILE), tasks).unwrap();
        git(&origin, &["init", "--bare"]);
        git(&work, &["init"]);
        git(&work, &["remote", "add", "origin", origin.to_str().unwrap()]);
        git(&work, &["add", "trading"]);
        git(&work, &["commit", "-m", "one"]);
        git(&work, &["branch", "-M", "main"]);
        git(&work, &["push", "origin", "main"]);
        let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
        let open = || admission(&work, false, Some("paper-spy-step-a"), TODAY, &read);
        // The form is good and has the verdict pass, but nobody reviewed it: it is not on main.
        let form = super::super::report_form::tests::sample();
        std::fs::write(work.join("reports/r.json"), form.to_json().unwrap()).unwrap();
        assert!(open().unwrap_err().contains("not on origin/main"));
        // A local commit is not main.
        git(&work, &["add", "reports"]);
        git(&work, &["commit", "-m", "form"]);
        assert!(open().unwrap_err().contains("not on origin/main"));
        git(&work, &["push", "origin", "main"]);
        assert_eq!(open(), Ok(()));
        // An edit of the checkout after the review.
        let mut edited = form;
        edited.trades = Some(9999);
        std::fs::write(work.join("reports/r.json"), edited.to_json().unwrap()).unwrap();
        assert!(open().unwrap_err().contains("different from the one on origin/main"));
        // A close never reads it, also when the origin is gone.
        git(&work, &["remote", "set-url", "origin", dir.join("nowhere.git").to_str().unwrap()]);
        assert!(open().unwrap_err().contains("fail closed"));
        assert_eq!(admission(&work, true, Some("paper-spy-step-a"), TODAY, &read), Ok(()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_kill_file_that_cannot_be_checked_counts_as_present() {
        let dir = std::env::temp_dir().join(format!("fa-cli-marker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!super::super::marker_present(&dir.join("none")));
        std::fs::write(dir.join("file"), "x").unwrap();
        assert!(super::super::marker_present(&dir.join("file")));
        // A parent that is a file: the error is not "not found" (ENOTDIR), so it counts as a stop.
        #[cfg(unix)]
        assert!(super::super::marker_present(&dir.join("file").join("KILL")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_order_task_run_refuses_each_free_option() {
        let base = "--strategy demo --broker alpaca-paper --order-task paper-spy-step-a";
        for flag in ["--stale-secs 100", "--max-pos 5", "--max-loss 9", "--spread-share 0.5", "--latency-ms 1", "--fee 0.1", "--date 2026-11-30"] {
            let e = parse_opts(&args(&format!("{base} {flag}"))).unwrap_err();
            assert!(e.contains(flag.split_whitespace().next().unwrap()) && e.contains("not allowed with --order-task"), "{flag}: {e}");
            // Without the task the same option is fine (a simulator run).
            assert!(parse_opts(&args(&format!("--strategy demo {flag}"))).is_ok(), "{flag}");
        }
        assert!(parse_opts(&args(&format!("{base} --symbol SPY --poll-secs 5 --until 11:55 --send"))).is_ok());
    }

    #[test]
    fn the_instrument_option_is_parsed_and_the_task_pins_it() {
        assert_eq!(opts("--strategy demo").instrument, Instrument::Stock);
        assert_eq!(opts("--strategy demo --broker alpaca-paper --instrument option").instrument, Instrument::Option);
        assert!(parse_opts(&args("--strategy demo --instrument option")).unwrap_err().contains("needs --broker"));
        assert!(parse_opts(&args("--strategy demo --broker alpaca-paper --instrument future")).is_err());
        let tasks = paper::parse_order_tasks(&std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(paper::ORDER_TASKS_FILE)).unwrap()).unwrap();
        let req = |name, instrument| paper::TaskRequest { name, strategy: "demo", symbol: "SPY", broker: Some("alpaca-paper"), poll_secs: 5.0, until: "09:45", instrument, sleeve: paper::sleeve_for(instrument) };
        assert!(paper::check_order_task(&req("paper-spy-option-b", Instrument::Option), &tasks, TODAY).is_ok());
        assert!(paper::check_order_task(&req("paper-spy-option-b", Instrument::Stock), &tasks, TODAY).unwrap_err().contains("--instrument"));
        assert!(paper::check_order_task(&req("paper-spy-step-a", Instrument::Option), &tasks, TODAY).unwrap_err().contains("--instrument"));
        assert!(paper::check_order_task(&req("paper-spy-step-a", Instrument::Stock), &tasks, TODAY).is_ok());
    }

    #[test]
    fn a_failed_warm_up_stops_a_broker_run_and_never_leaves_a_start_price_of_the_premium() {
        let ok = warm_up_outcome(Ok(("warm-up: x".into(), 700.5)), true).unwrap();
        assert_eq!(ok, ("warm-up: x".to_string(), Some(700.5)));
        let e = warm_up_outcome(Err("no bars".into()), true).unwrap_err();
        assert!(e.contains("no run starts") && e.contains("no bars"), "{e}");
        // Without a broker the run goes on with an empty window and no start price.
        let (text, last) = warm_up_outcome(Err("no bars".into()), false).unwrap();
        assert!(text.contains("the window fills") && last.is_none());
    }

    #[test]
    fn an_order_task_is_admitted_in_a_dry_run_too_before_any_key_is_read() {
        let keys_never = || -> Option<paper::PaperKeys> { panic!("the keys were read before the admission") };
        let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made") };
        let env = host_env("admit-dry", Some("box-1\n"), &["PATH"]);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let dry_task = opts("--strategy demo --symbol SPY --broker alpaca-paper --poll-secs 5 --until 11:55 --order-task paper-spy-step-a");
        let e = plan_mode_with(&dry_task, &root, &env, TODAY, || Err("task x is NOT admitted".into()), keys_never, boom).err().unwrap();
        assert!(e.contains("NOT admitted"), "{e}");
        let ran = std::cell::Cell::new(false);
        let m = plan_mode_with(&dry_task, &root, &env, TODAY, || { ran.set(true); Ok(()) }, keys_never, boom).unwrap();
        assert!(matches!(m, Some(paper::Mode::DryRun)) && ran.get());
        // The dry run is a rehearsal: the task check of the --send run comes first (here the default poll time 2 s), before the admission.
        let other = opts("--strategy demo --symbol SPY --broker alpaca-paper --until 11:55 --order-task paper-spy-step-a");
        let e = plan_mode_with(&other, &root, &env, TODAY, || panic!("the admission ran before the task check"), keys_never, boom).err().unwrap();
        assert!(e.contains("--poll-secs is 2, the task allows 5"), "{e}");
        // The real admission: a task name that is not in the committed file is refused in a dry run before anything else.
        let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| e.to_string());
        assert!(paper::admit_send(&root, Some("paper-spy-step-a"), TODAY, &read).is_ok());
        assert!(paper::admit_send(&root, Some("no-such-task"), TODAY, &read).unwrap_err().contains("no such task"));
        // A task whose report form is bad: a run that can open is refused, a close-only run is not.
        let bad = |p: &Path| read(p).map(|s| if p.ends_with(paper::ORDER_TASKS_FILE) { s.replacen("name = \"paper-spy-step-a\"\n", "name = \"paper-spy-step-a\"\nreport = \"no/such/report.json\"\n", 1) } else { s });
        assert!(admission(&root, false, Some("paper-spy-step-a"), TODAY, &bad).unwrap_err().contains("report no/such/report.json"));
        assert_eq!(admission(&root, true, Some("paper-spy-step-a"), TODAY, &bad), Ok(()));
        assert_eq!(admission(&root, false, Some("paper-spy-step-a"), TODAY, &read), Ok(()));
        assert!(paper::admit_send(&root, Some("paper-spy-step-a"), "2027-02-01", &read).unwrap_err().contains("NOT admitted"));
    }

    #[test]
    fn the_admission_runs_after_the_guards_and_before_the_keys_are_read() {
        let o = opts("--strategy demo --broker alpaca-paper --send");
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let keys_never = || -> Option<paper::PaperKeys> { panic!("the keys were read before the admission") };
        let boom = |_k: paper::PaperKeys| -> Box<dyn paper::Transport> { panic!("a transport was made") };
        let env = host_env("admit-order", Some("box-1\n"), &["PATH"]);
        let e = plan_mode_with(&o, Path::new("/repo"), &env, TODAY, || Err("task x is NOT admitted".into()), keys_never, boom).err().unwrap();
        assert!(e.contains("NOT admitted"), "{e}");
        // A guard that refuses comes first: the admission is not even called.
        let cloud = host_env("admit-cloud", Some("box-1\n"), &["CLAUDECODE"]);
        let e = plan_mode_with(&o, Path::new("/repo"), &cloud, TODAY, || panic!("the admission ran before the guard"), keys_never, boom).err().unwrap();
        assert!(e.contains("Claude Code or cloud session"), "{e}");
        // Admitted: the keys are read next.
        let m = plan_mode_with(&o, Path::new("/repo"), &env, TODAY, || Ok(()), || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).unwrap();
        assert!(matches!(m, Some(paper::Mode::Send(..))));
        // Without --send no admission is needed and none runs.
        let dry = opts("--strategy demo --broker alpaca-paper");
        assert!(plan_mode_with(&dry, Path::new("/repo"), &env, TODAY, || panic!("admission in a dry run"), keys_never, boom).is_ok());
    }

    #[test]
    fn fa_algo_admit_gives_the_exit_codes_0_1_and_64() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let dir = std::env::temp_dir().join(format!("fa-cli-admit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("trading").join("algo")).unwrap();
        std::fs::copy(root.join(paper::ENVELOPE_FILE), dir.join(paper::ENVELOPE_FILE)).unwrap();
        let tasks = dir.join("tasks.toml");
        std::fs::copy(root.join(paper::ORDER_TASKS_FILE), &tasks).unwrap();
        let file = tasks.to_str().unwrap().to_string();
        let file2 = file.clone();
        // The committed file ends 2026-12-31: admitted until then (the test date is the real date, so only the end rule can change it).
        let code = admit_command(&dir, std::slice::from_ref(&file)).unwrap();
        let today = ny_day(now_utc()).0;
        assert!(code == 0 || today.as_str() > "2026-12-31" || today.as_str() < "2026-11-30", "the committed tasks are admitted between the owner word and the end");
        // A task outside the envelope: exit 1. A missing file: 1. Usage: 64.
        std::fs::write(&tasks, "[[task]]\nname = \"x\"\nowner_word = \"2026-11-30\"\nend = \"2030-01-01\"\nstrategy = \"demo\"\nsymbol = \"SPY\"\nbroker = \"alpaca-paper\"\nlatest_until = \"11:55\"\npoll_secs = 5\n").unwrap();
        assert_eq!(admit_command(&dir, &[file]).unwrap(), 1);
        assert_eq!(admit_command(&dir, &["/no/such/file".to_string()]).unwrap(), 1);
        // A task of the sleeve dcf-stocks (blocked until its stops use its own value): exit 1; the committed tasks stay admitted.
        std::fs::write(&tasks, format!("{}\n[[task]]\nname = \"paper-dcf\"\nowner_word = \"2026-11-30\"\nend = \"2026-12-31\"\nstrategy = \"demo\"\nsymbol = \"SPY\"\nbroker = \"alpaca-paper\"\nlatest_until = \"11:55\"\npoll_secs = 5\nsleeve = \"dcf-stocks\"\n", std::fs::read_to_string(root.join(paper::ORDER_TASKS_FILE)).unwrap())).unwrap();
        assert_eq!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap(), 1);
        std::fs::copy(root.join(paper::ORDER_TASKS_FILE), &tasks).unwrap();
        let today = ny_day(now_utc()).0;
        assert!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap() == 0 || today.as_str() > "2026-12-31" || today.as_str() < "2026-11-30");
        // A file with no task admits nothing: exit 1. A file with an unknown field: exit 1.
        std::fs::write(&tasks, "# no task\n").unwrap();
        assert_eq!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap(), 1);
        std::fs::write(&tasks, "live = true\n").unwrap();
        assert_eq!(admit_command(&dir, std::slice::from_ref(&file2)).unwrap(), 1);
        assert_eq!(admit_command(&dir, &[]).unwrap(), 64);
        assert_eq!(admit_command(&dir, &["a".to_string(), "b".to_string()]).unwrap(), 64);
        assert_eq!(report_command(&dir, &[]).unwrap(), 64);
        assert_eq!(gate_command(&dir, &["x".to_string()]).unwrap(), 64);
        assert_eq!(gate_command(&dir, &[]).unwrap(), 1, "no envelope: fail closed");
        assert_eq!(report_command(&dir, &["--date".to_string(), "bad".to_string()]).unwrap(), 64);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_cleared_file_is_read_from_origin_main_like_the_kill_file() {
        let run = |script: Vec<Result<(i32, String), String>>| {
            let mut it = script.into_iter();
            let mut calls: Vec<String> = vec![];
            let r = remote_file_exists(&mut |a: &[&str]| {
                calls.push(a.join(" "));
                it.next().unwrap_or(Err("no more answers".into()))
            }, "trading/algo/CLEARED-2026-11-30");
            (r, calls)
        };
        let ok = || Ok((0, String::new()));
        let (r, calls) = run(vec![ok(), ok(), ok()]);
        assert_eq!(r, Ok(true));
        assert_eq!(calls.last().unwrap(), "cat-file -e origin/main:trading/algo/CLEARED-2026-11-30");
        assert_eq!(run(vec![ok(), ok(), Ok((128, "fatal: path 'x' does not exist in 'origin/main'".into()))]).0, Ok(false));
        for (name, script) in [("fetch", vec![Ok((1, "no host".to_string()))]), ("ref", vec![ok(), Ok((1, String::new()))]), ("read", vec![ok(), ok(), Err("timed out".to_string())]), ("odd", vec![ok(), ok(), Ok((128, "fatal: unable to read tree".to_string()))])] {
            assert!(run(script).0.unwrap_err().contains("fail closed"), "{name}");
        }
    }

    /// The warm-up: 20 completed one-minute bars fill the window, so that the first minute change decides at once.
    #[test]
    fn a_warm_up_from_bars_lets_a_chunk_decide_at_the_first_minute_change() {
        let now = 1_790_000_030i64; // 14:13:50 UTC
        let minute = now - now.rem_euclid(60);
        // Newest first: the present minute (dropped), then a drop to 99.0 and 19 minutes at 100.00 and 100.02.
        let mut list = vec![];
        for k in 0..21i64 {
            let c = if k == 1 { 99.0 } else if k % 2 == 0 { 100.0 } else { 100.02 };
            list.push(serde_json::json!({"t": crate::usage::format_utc(minute - 60 * k), "c": c}));
        }
        let closes = crate::trading::algo::source::parse_minute_bars(&serde_json::json!({"bars": list}), now, 20).unwrap();
        assert_eq!((closes.len(), closes[19]), (20, 99.0));
        let mut demo = Demo::new();
        demo.warm_up(&closes);
        let tick = |ms: i64, mid: f64| Input { quote_ms: ms, read_ms: ms, symbol: "SPY".into(), bid: mid - 0.005, ask: mid + 0.005, kind: "quote".into() };
        assert!(demo.on_input(&tick(now * 1000, 99.0), 0).is_empty());
        let out = demo.on_input(&tick((minute + 60) * 1000, 99.0), 0);
        assert_eq!(out.len(), 1, "the first minute change decides");
        // Without the warm-up the same two inputs decide nothing.
        let mut cold = Demo::new();
        assert!(cold.on_input(&tick(now * 1000, 99.0), 0).is_empty() && cold.on_input(&tick((minute + 60) * 1000, 99.0), 0).is_empty());
    }

    /// A day of fixed inputs: a quiet random-like walk and then moves that make the demo trade.
    fn fixture() -> Vec<Input> {
        let t0 = 1_790_000_000_000i64 - 13 * 60_000 - 20_000; // 10:00:00 New York
        (0..120)
            .flat_map(|m| {
                let px = 100.0 + if m < 40 { (m % 3) as f64 * 0.02 } else if m < 50 { -1.0 } else if m < 70 { 0.0 } else if m < 80 { 1.2 } else { (m % 3) as f64 * 0.02 };
                (0..3).map(move |k| {
                    let ms = t0 + m * 60_000 + k * 20_000;
                    Input { quote_ms: ms - 30, read_ms: ms + 10, symbol: "SPY".into(), bid: px - 0.01 + k as f64 * 0.001, ask: px + 0.01 + k as f64 * 0.001, kind: "quote".into() }
                })
            })
            .collect()
    }

    fn run_day(inputs: Vec<Input>) -> (Vec<super::super::engine::Decision>, Summary) {
        let c = Config { max_pos: 100, long_only: false, max_loss: 500.0, spread_share: 1.0, latency_ms: 250, fee: 0.005, until_secs: 15 * 3600 + 55 * 60, stop_file: std::env::temp_dir().join("fa-algo-no-such-stop"), kill_file: None, feed: "test".into() };
        let mut e = Engine::new(c, Demo::new(), None);
        let s = drive(&mut Replay::new(inputs), &mut e, None);
        (e.decisions().to_vec(), s)
    }

    #[test]
    fn replay_of_a_recorded_file_gives_the_same_decisions() {
        let dir = std::env::temp_dir().join(format!("fa-algo-parity-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("demo-inputs.jsonl");
        // Record the fixture as the live run does, then read it back.
        let mut w: Vec<u8> = vec![];
        for i in fixture() {
            writeln!(w, "{}", serde_json::to_string(&i).unwrap()).unwrap();
        }
        std::fs::write(&path, w).unwrap();
        let back = read_recorded(&path).unwrap();
        assert_eq!(back, fixture());
        let (a, sa) = run_day(back.clone());
        let (b, sb) = run_day(back);
        assert!(!a.is_empty(), "the fixture must make the demo trade");
        assert_eq!(a, b);
        assert_eq!(a, run_day(fixture()).0);
        assert!((sa.pnl_net - sb.pnl_net).abs() < 1e-12);
        assert_eq!(sa.config["feed"], "test");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A signal uses data known at its time: the decisions on a prefix of the day equal the prefix of the decisions of the full day.
    #[test]
    fn truncation_gives_the_prefix_of_the_decisions() {
        let full = fixture();
        let (all, _) = run_day(full.clone());
        assert!(all.len() >= 2, "the fixture must make the demo trade");
        for cut in [full[full.len() / 3].read_ms, full[full.len() / 2].read_ms, full[full.len() * 2 / 3].read_ms] {
            let prefix: Vec<Input> = full.iter().filter(|i| i.read_ms <= cut).cloned().collect();
            let (got, _) = run_day(prefix);
            let want: Vec<_> = all.iter().filter(|d| d.decision_ms <= cut).cloned().collect();
            assert_eq!(got, want, "cut at {cut}");
        }
        // Every input of the fixture is known at its read time.
        assert!(full.iter().all(|i| i.check().is_ok()));
    }

    // ---- fa algo close and the adjustments from origin/main

    fn scripted(script: Vec<Result<(i32, String), String>>) -> impl FnMut(&[&str]) -> Result<(i32, String), String> {
        let mut it = script.into_iter();
        move |_a: &[&str]| it.next().unwrap_or(Err("no more answers".into()))
    }

    #[test]
    fn the_close_command_is_refused_from_a_scheduled_firing_and_its_send_from_a_session() {
        let repo = Path::new("/repo");
        // A scheduled firing: refused, also a dry run.
        let mut firing = host_env("close-firing", Some("box-1\n"), &["CLAUDECODE", "CCR_X"]);
        firing.entrypoint = Some("remote_trigger".into());
        for send in [false, true] {
            assert!(paper::check_close_permission(&firing, repo, send).unwrap_err().contains("never from a scheduled firing"), "send {send}");
        }
        // A Claude Code or cloud session: a dry run may read; --send is refused.
        let session = host_env("close-session", None, &["CLAUDECODE"]);
        assert!(paper::check_close_permission(&session, repo, false).is_ok());
        assert!(paper::check_close_permission(&session, repo, true).unwrap_err().contains("not from a Claude Code or cloud session"));
        // The laptop or the order host: --send needs the order host file.
        assert!(paper::check_close_permission(&host_env("close-laptop", Some("box-1\n"), &["PATH"]), repo, true).is_ok());
        assert!(paper::check_close_permission(&host_env("close-nofile", None, &["PATH"]), repo, true).unwrap_err().contains("order host file"));
        // The options.
        assert_eq!(parse_close_opts(&args("--order-task paper-spy-step-a --send --after-kill")).unwrap(), CloseOpts { task: "paper-spy-step-a".into(), send: true, after_kill: true, symbol: None, all: false });
        assert_eq!(parse_close_opts(&args("--order-task paper-dcf-stocks --symbol aaa")).unwrap().symbol.as_deref(), Some("AAA"));
        assert!(parse_close_opts(&args("--order-task paper-dcf-stocks --all")).unwrap().all);
        assert!(parse_close_opts(&args("--send")).unwrap_err().contains("needs --order-task"));
        assert!(parse_close_opts(&args("--order-task x --after-kill")).unwrap_err().contains("goes with --send"));
        assert!(parse_close_opts(&args("--order-task x --buy")).is_err());
    }

    #[test]
    fn the_kill_gate_of_the_close_needs_after_kill() {
        let ok = || Ok((0, String::new()));
        let missing = || Ok((128, "fatal: path 'trading/algo/KILL' does not exist in 'origin/main'".to_string()));
        let dir = std::env::temp_dir().join(format!("fa-cli-close-kill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("trading/algo")).unwrap();
        assert!(close_kill_gate(&dir, &mut scripted(vec![ok(), ok(), missing()]), false).is_ok());
        assert!(close_kill_gate(&dir, &mut scripted(vec![ok(), ok(), ok()]), false).unwrap_err().contains("needs --after-kill"), "KILL on main");
        assert!(close_kill_gate(&dir, &mut scripted(vec![Err("timeout".into())]), false).unwrap_err().contains("fail closed"));
        std::fs::write(dir.join(paper::KILL_FILE), "x").unwrap();
        assert!(close_kill_gate(&dir, &mut scripted(vec![]), false).unwrap_err().contains("needs --after-kill"), "KILL in the checkout");
        assert!(close_kill_gate(&dir, &mut scripted(vec![ok(), ok(), ok()]), true).unwrap().contains("--after-kill"));
    }

    #[test]
    fn the_adjustments_are_read_from_origin_main_and_any_error_stops() {
        let ok = || Ok((0, String::new()));
        let row = "[[adjustment]]\ndate = \"2026-12-01\"\nsleeve = \"spy-a\"\nsymbol = \"SPY\"\nqty = 1\nreason = \"r\"\nby_whom = \"p\"\n";
        let mut calls: Vec<String> = vec![];
        let mut answers = vec![ok(), ok(), ok(), Ok((0, row.to_string()))].into_iter();
        let a = read_remote_adjustments(&mut |x: &[&str]| {
            calls.push(x.join(" "));
            answers.next().unwrap()
        })
        .unwrap();
        assert_eq!((a.len(), a[0].qty), (1, 1));
        assert_eq!(calls.last().unwrap(), "show origin/main:trading/algo/adjustments.toml");
        assert!(read_remote_adjustments(&mut scripted(vec![Ok((1, "no network".into()))])).unwrap_err().contains("fail closed"));
        assert!(read_remote_adjustments(&mut scripted(vec![ok(), ok(), Ok((128, "fatal: path 'x' does not exist in 'origin/main'".into()))])).unwrap_err().contains("not on origin/main"));
        assert!(read_remote_adjustments(&mut scripted(vec![ok(), ok(), ok(), Ok((0, format!("{row}price = 1.0\n")))])).is_err(), "a bad row stops");
    }

    #[test]
    fn the_strategy_targets_needs_its_task_and_reads_the_latest_targets_file_of_main() {
        assert!(parse_opts(&args("--strategy targets")).unwrap_err().contains("--order-task"));
        assert!(parse_opts(&args("--strategy targets --order-task paper-dcf-stocks")).unwrap_err().contains("--broker alpaca-paper"));
        let o = parse_opts(&args("--strategy targets --broker alpaca-paper --order-task paper-dcf-stocks --poll-secs 5")).unwrap();
        assert_eq!((o.strategy.as_str(), o.symbol.as_str()), ("targets", ""));
        // The latest file on or before today on origin/main (git fetch, ls-tree, then the read of the file); any git error stops.
        let text = "rebalance_date,ticker,rank,weight,written_by\n2027-03-22,AAA,1,0.05,louellet-git\n";
        let ok = || Ok((0, String::new()));
        let list = || Ok((0, "trading/runs/dcf-sleeve-paper-v1/targets-2026-12-02.csv\ntrading/runs/dcf-sleeve-paper-v1/targets-2027-03-22.csv\ntrading/runs/dcf-sleeve-paper-v1/data_checks.csv\n".to_string()));
        let mut calls: Vec<String> = vec![];
        let mut answers = vec![ok(), list(), ok(), ok(), ok(), Ok((0, text.to_string()))].into_iter();
        let got = remote_targets(&mut |a: &[&str]| { calls.push(a.join(" ")); answers.next().unwrap() }, "2027-03-23").unwrap();
        assert_eq!(got, Some(("2027-03-22".to_string(), text.to_string())));
        assert!(calls.last().unwrap().ends_with("targets-2027-03-22.csv"));
        assert_eq!(remote_targets(&mut scripted(vec![ok(), list()]), "2026-12-01").unwrap(), None, "no file on or before the date");
        assert!(remote_targets(&mut scripted(vec![Ok((1, "no network".into()))]), "2027-03-23").unwrap_err().contains("fail closed"));
    }

    #[test]
    fn the_send_of_the_dcf_task_goes_through_plan_mode_with_and_its_sleeve() {
        // A repo with the task of the sleeve dcf-stocks and its first_build_date; the laptop with the order host file. Before the fix the request had
        // the sleeve of the instrument (spy-a) and was always refused.
        let dir = std::env::temp_dir().join(format!("fa-cli-dcf-repo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("trading/algo")).unwrap();
        std::fs::write(dir.join(paper::ORDER_TASKS_FILE), format!("{}first_build_date = \"2026-12-02\"\n", paper::DCF_TASK_EXAMPLE)).unwrap();
        let env = host_env("dcf-send", Some("box-1\n"), &["PATH"]);
        let o = opts("--strategy targets --broker alpaca-paper --order-task paper-dcf-stocks --poll-secs 5 --send");
        let count = std::rc::Rc::new(std::cell::Cell::new(0));
        let m = plan_mode_with(&o, &dir, &env, "2026-12-01", || Ok(()), || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count));
        assert!(matches!(m, Ok(Some(paper::Mode::Send(..)))), "{:?}", m.err());
        // Without first_build_date it stays refused.
        std::fs::write(dir.join(paper::ORDER_TASKS_FILE), paper::DCF_TASK_EXAMPLE).unwrap();
        let e = plan_mode_with(&o, &dir, &env, "2026-12-01", || Ok(()), || Some(paper::PaperKeys::new("k-1234", "s-1234")), make(&count)).err().unwrap();
        assert!(e.contains("first_build_date is not set"), "{e}");
    }

    /// A data client whose requests are recorded; a request with `refused` in its symbols gets HTTP 400, the others one bar for each symbol asked.
    fn bars_client(refused: &'static str) -> (Client, std::rc::Rc<std::cell::RefCell<Vec<Vec<String>>>>) {
        let seen: std::rc::Rc<std::cell::RefCell<Vec<Vec<String>>>> = Default::default();
        let s = seen.clone();
        let client = Client::new(Keys { id: "ID".into(), secret: "SEC".into() }, Box::new(move |url| {
            let list: Vec<String> = url.split("symbols=").nth(1).unwrap().split('&').next().unwrap().split(',').map(String::from).collect();
            s.borrow_mut().push(list.clone());
            // Alpaca refuses the dash form of a class share and an unknown symbol, for the whole request.
            if list.iter().any(|x| x == refused || x.contains('-')) {
                return Err(format!("HTTP 400 for {url}"));
            }
            let bars: serde_json::Map<String, serde_json::Value> = list.iter().map(|x| (x.clone(), serde_json::json!([{"t": "2027-03-22T04:00:00Z", "o": 1.0, "h": 1.0, "l": 1.0, "c": 7.5, "v": 1}]))).collect();
            Ok(serde_json::json!({"bars": bars}).to_string().into_bytes())
        }));
        (client, seen)
    }

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_run_reads_the_daily_closes_of_a_class_share_in_the_dot_form_and_keeps_the_store_name() {
        let (client, seen) = bars_client("NONE");
        let got = read_daily_closes(&client, "iex", &strs(&["BF-B"]), "2027-03-19", "2027-03-22").unwrap();
        assert_eq!(*seen.borrow(), vec![strs(&["BF.B"])]);
        assert_eq!(got, vec![("BF-B".to_string(), "2027-03-22".to_string(), 7.5)]);
        // The run needs each close of its ledger: one refused symbol fails its read.
        let (client, _) = bars_client("GONE");
        assert!(read_daily_closes(&client, "iex", &strs(&["AAA", "GONE"]), "2027-03-19", "2027-03-22").unwrap_err().contains("HTTP 400"));
    }

    #[test]
    fn the_asset_check_refuses_a_class_share_and_one_dash_name_does_not_fail_the_read_of_the_others() {
        let (client, seen) = bars_client("NONE");
        let mut paths = vec![];
        let mut get = |p: &str| {
            paths.push(p.to_string());
            Ok(serde_json::json!({"tradable": true, "fractionable": false}))
        };
        // The batch read asks the dot form, so BF-B does not fail the close of AAA. BF-B goes to the exclude list as a class share.
        let (bad, exclude) = check_names(&mut get, &client, "iex", "2027-03-22", &strs(&["AAA", "BF-B"]), 100_000.0).unwrap();
        assert_eq!(paths, ["/v2/assets/AAA"]);
        assert_eq!(*seen.borrow(), vec![strs(&["AAA", "BF.B"])]);
        assert_eq!(exclude, "BF-B");
        assert!(bad[0].1.contains("class share"), "{bad:?}");
    }

    #[test]
    fn the_quote_of_a_class_share_is_asked_and_read_in_the_dot_form() {
        use crate::trading::algo::source::QuoteFeed;
        let seen: std::rc::Rc<std::cell::RefCell<Vec<String>>> = Default::default();
        let s = seen.clone();
        let client = Client::new(Keys { id: "ID".into(), secret: "SEC".into() }, Box::new(move |url| {
            s.borrow_mut().push(url.to_string());
            Ok(br#"{"quotes":{"BF.B":{"t":"2027-03-22T14:00:00Z","bp":99.0,"ap":99.1}}}"#.to_vec())
        }));
        let q = AlpacaQuotes::new(DataClient::new(client), "BF-B", "iex").read().unwrap();
        assert_eq!((q.1, q.2), (99.0, 99.1));
        assert!(seen.borrow()[0].contains("symbols=BF.B&"), "{:?}", seen.borrow());
    }

    #[test]
    fn a_refused_symbol_hides_only_its_own_close_and_a_benchmark_name_does_not_make_a_stop_uncheckable() {
        let names = strs(&["ADT", "BF-B", "CAG", "GONE", "MGM"]);
        let needed: std::collections::BTreeSet<String> = strs(&["ADT", "CAG", "MGM"]).into_iter().collect();
        let (client, _) = bars_client("GONE");
        let mut errors = vec![];
        let (closes, refused) = report_stock_closes(&client, "iex", &names, &needed, "2027-03-19", "2027-03-22", &mut errors);
        let mut got: Vec<&str> = closes.iter().map(|x| x.0.as_str()).collect();
        got.sort();
        assert_eq!(got, ["ADT", "BF-B", "CAG", "MGM"]);
        assert!(errors.is_empty(), "{errors:?}");
        assert!(refused.len() == 1 && refused[0].contains("GONE..GONE"), "{refused:?}");
        // A refused name that the stop needs is a failed read.
        let (client, _) = bars_client("CAG");
        let (closes, refused) = report_stock_closes(&client, "iex", &names, &needed, "2027-03-19", "2027-03-22", &mut errors);
        assert_eq!(closes.len(), 4);
        assert!(refused.is_empty() && errors.len() == 1 && errors[0].contains("CAG..CAG"), "{errors:?}");
        // Another error is not split, and is a failed read.
        let client = Client::new(Keys { id: "ID".into(), secret: "SEC".into() }, Box::new(|_| Err("HTTP 500 for x".into())));
        let mut errors = vec![];
        let (closes, _) = report_stock_closes(&client, "iex", &names, &needed, "2027-03-19", "2027-03-22", &mut errors);
        assert!(closes.is_empty() && errors.len() == 1 && client.requests() == 1, "{errors:?}");
    }
}
