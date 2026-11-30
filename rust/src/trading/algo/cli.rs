//! `fa algo run` and `fa algo replay`. The same engine and the same strategy run in both; only the source differs.
//!
//! Files, in `<repo>/data/processed/algo/<date>/`: `<strategy>-inputs.jsonl` (each input that the live run
//! read), `<strategy>-journal.jsonl` and `<strategy>-summary.json`. A replay writes `<strategy>-replay-journal.jsonl`
//! and `<strategy>-replay-summary.json`, so it never overwrites the live files. The kill file is
//! `<repo>/data/processed/algo/STOP`.

use super::demo::Demo;
use super::engine::{Config, Engine, Summary};
use super::paper;
use super::source::{read_recorded, read_stored_bars, AlpacaQuotes, DataClient, Live, Next, Replay, Source};
use super::Strategy;
use crate::market::alpaca::{feed_from_env, ny_day, now_utc, Client, Keys};
use crate::trading::data::Store;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const USAGE: &str = "usage:
  fa algo run --strategy demo [--symbol SPY] [--poll-secs N] [--stale-secs N] [--max-pos N] [--max-loss USD] [--spread-share X] [--latency-ms N] [--fee F] [--until HH:MM] [--broker alpaca-paper [--send [--order-task NAME]]]
  fa algo replay --strategy demo --date YYYY-MM-DD [--symbol SPY] [--max-pos N] [--max-loss USD] [--spread-share X] [--latency-ms N] [--fee F] [--until HH:MM]
The simulator fills in memory. Without --broker the command sends no order. With --broker alpaca-paper it also makes LIMIT orders of 1 share (long only, day orders, no option) for the Alpaca PAPER account (the paper host, fixed in the code). Without --send that is a dry run: it prints and journals the order that it would send and makes no order request. --send needs ALPACA_PAPER_KEY_ID and ALPACA_PAPER_SECRET_KEY (only these). Run --send on the laptop or the order host: it needs the order host file outside the repo ($HOME/.config/fa/order-host, on Windows %APPDATA%\\fa\\order-host) whose first line is the host name of this machine; the refusal prints the one command that makes it. In a Claude Code or cloud session (a variable CLAUDECODE or CCR_*) --send is refused unless the command has --order-task NAME, the task is in trading/algo/order-tasks.toml, today is not after its end date, and --strategy, --symbol, --broker, --poll-secs and --until (at most its latest_until) are the approved ones. With --order-task each journal line is also printed to stdout with the prefix 'JOURNAL ', and a dry run reads the state at the broker with GET requests only. A file trading/algo/KILL in the repo folder (FA_REPO) stops every run at its start and at its next loop. At each start a --send run reads the state at the broker (the positions, our orders of today and their fills, the 1-month equity history) and a position that is not the net fill of our own orders refuses the start. Without the paper keys the start gate uses the New York hours rule (no request to the trading host; holidays are not known). A dry run reads the paper keys only for the clock call, when they are set; it never sends them anywhere else and never makes an order request. Each run first reads the Alpaca market clock and ends at once when the market is closed. Stop a run: create the file data/processed/algo/STOP
(in the repo folder; the run prints the full path). The loss stop is approximate: it checks each input, and the position closes at the next price.
Run one Alpaca command at a time: the rate guard (at most 120 requests a minute) is for this process only, and the plan allows 200 a minute for the whole key.
A restart on the same day resets the max loss to 0. `fa algo` is outside the trading sleeves: a pipe test, no result is used for a decision.";

/// The free Alpaca plan allows 200 requests a minute for the whole account (a daily save task uses the same key).
pub const DEFAULT_POLL_SECS: f64 = 1.0;
pub const MAX_REQUESTS_PER_MIN: f64 = 120.0;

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
}

/// Requests each minute of the live source (one request for each symbol and poll).
pub fn requests_per_min(poll_secs: f64, symbols: usize) -> f64 {
    60.0 / poll_secs * symbols as f64
}

pub fn parse_opts(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts { strategy: String::new(), symbol: "SPY".into(), date: None, poll_secs: DEFAULT_POLL_SECS, stale_secs: super::source::STALE_SECS, max_pos: 100, max_loss: 500.0, spread_share: 1.0, latency_ms: 250, fee: 0.005, until: "15:55".into(), broker: None, send: false, order_task: None };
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
            other => return Err(format!("unknown option {other}\n{USAGE}")),
        }
    }
    if o.order_task.is_some() {
        // The approved task pins all arguments: the other options keep their defaults (a free --stale-secs would price from any old quote).
        const PINNED: [&str; 7] = ["--stale-secs", "--max-pos", "--max-loss", "--spread-share", "--latency-ms", "--fee", "--date"];
        if let Some(f) = args.iter().find(|a| PINNED.contains(&a.as_str())) {
            return Err(format!("{f} is not allowed with --order-task: the approved task takes the default of this option"));
        }
    }
    if o.strategy != "demo" {
        return Err(format!("--strategy demo is the only strategy so far\n{USAGE}"));
    }
    if o.poll_secs <= 0.0 || requests_per_min(o.poll_secs, 1) > MAX_REQUESTS_PER_MIN {
        return Err(format!("--poll-secs {} gives {:.0} requests a minute; the limit is {MAX_REQUESTS_PER_MIN:.0} (the plan allows 200 for the whole account)", o.poll_secs, requests_per_min(o.poll_secs, 1)));
    }
    if o.max_pos <= 0 || o.max_loss <= 0.0 || !(0.0..=1.0).contains(&o.spread_share) || o.latency_ms < 0 || o.stale_secs <= 0 || o.fee < 0.0 {
        return Err("need --max-pos > 0, --max-loss > 0, --spread-share from 0 to 1, --latency-ms >= 0, --stale-secs > 0, --fee >= 0".into());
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
        Some("--help") | Some("-h") | Some("help") => {
            println!("{USAGE}");
            Ok(0)
        }
        _ => Err(format!("algo needs a command: run or replay\n{USAGE}")),
    }
}

/// The mode of the paper broker. `None`: no broker (the simulator only). The mode choice is here, and not inline in `run`, so that a test
/// can check it. `--send` runs the checks of the machine first (`check_order_host`), then reads the paper keys. Without `--send` the keys
/// are never read and no transport is made.
pub fn plan_mode(o: &Opts, repo: &Path, env: &paper::OrderEnv, today: &str, keys: impl FnOnce() -> Option<paper::PaperKeys>, make: impl FnOnce(paper::PaperKeys) -> Box<dyn paper::Transport>) -> Result<Option<paper::Mode>, String> {
    if o.broker.is_none() {
        if o.send {
            return Err(format!("--send needs --broker alpaca-paper\n{USAGE}"));
        }
        return Ok(None);
    }
    if o.send {
        let task = o.order_task.as_deref().map(|name| paper::TaskRequest { name, strategy: &o.strategy, symbol: &o.symbol, broker: o.broker.as_deref(), poll_secs: o.poll_secs, until: &o.until });
        paper::check_send_permission(env, repo, task.as_ref(), |p| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display())), today)?;
        return paper::choose_mode(true, keys(), make).map(Some);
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

/// The kill file on main, read from origin (the checkout of a firing is fixed at its start, so a KILL committed later is not in it):
/// `git fetch origin main`, then `git cat-file -e origin/main:trading/algo/KILL`. The file exists: stop. A fetch or read error: stop (fail closed).
/// Only a clean "does not exist" lets the run go.
pub fn check_remote_kill(git: GitRun) -> Result<(), String> {
    let path = format!("origin/main:{}", paper::KILL_FILE);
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
        0 => Err(format!("the kill file {} exists on origin/main: no run starts (a person removes it by a pull request)", paper::KILL_FILE)),
        _ if out.contains("does not exist in") || out.contains("exists on disk, but not in") => Ok(()),
        c => Err(format!("cannot read {path} (git gave {c}: {}): no run starts (fail closed)", out.trim().chars().take(200).collect::<String>())),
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

/// The warm-up of the demo window from the last completed one-minute bars (read only). A failure is not fatal: the window fills in 20 minutes.
fn warm_up(demo: &mut Demo, keys: &Keys, symbol: &str) -> String {
    match super::source::warm_up_closes(&DataClient::new(Client::live(keys.clone())), symbol, &feed_from_env(), now_utc(), super::demo::WINDOW) {
        Ok(c) => {
            demo.warm_up(&c);
            format!("warm-up: the window of the demo holds {} one-minute closes from the data host (bar closes, the last trade of a minute; the live closes are mids)", c.len())
        }
        Err(e) => format!("warm-up: not read ({e}); the window fills in {} minutes", super::demo::WINDOW),
    }
}

fn run(repo: &Path, args: &[String]) -> Result<i32, String> {
    let o = parse_opts(args)?;
    let today = ny_day(now_utc()).0;
    // The kill file, the mode and the machine checks come first: a refused run makes no request at all.
    check_kill_file(repo)?;
    if o.order_task.is_some() {
        check_remote_kill(&mut git_runner(repo.to_path_buf(), 60))?;
    }
    let mode = plan_mode(&o, repo, &paper::OrderEnv::from_process(), &today, || paper::PaperKeys::read(repo), |k| Box::new(paper::RealTransport::new(k)))?;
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
            match paper::dry_state_report(&mut t, &o.symbol, &o.strategy, now_utc()) {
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
    let mut cfg = config(&o, repo, "")?;
    cfg.kill_file = Some(paper::kill_path(repo));
    let date = ny_day(now_utc()).0;
    let dir = algo_dir(repo).join(&date);
    let journal = open_new(&dir.join(format!("{}-journal.jsonl", o.strategy)))?;
    let mut inputs = open_new(&dir.join(format!("{}-inputs.jsonl", o.strategy)))?;
    let mut demo = Demo::new();
    let feed_name = format!("alpaca {} quotes, polled every {} s (not the NBBO)", feed_from_env(), o.poll_secs);
    cfg.feed = feed_name.clone();
    // The paper broker: the simulator stays, and the hook gets each decision.
    let mut hook = None;
    if let Some(mode) = mode {
        cfg.long_only = true;
        cfg.max_pos = cfg.max_pos.min(paper::LIMITS.max_qty);
        let order_file = paper::journal_path(&algo_dir(repo), &date, &o.strategy);
        std::fs::create_dir_all(order_file.parent().unwrap_or(&dir)).map_err(|e| format!("{}: {e}", order_file.display()))?;
        let prior = std::fs::read_to_string(&order_file).unwrap_or_default();
        let sink = std::fs::OpenOptions::new().create(true).append(true).open(&order_file).map_err(|e| format!("{}: {e}", order_file.display()))?;
        let sink: Box<dyn Write> = if o.order_task.is_some() { Box::new(paper::JournalTee::new(Box::new(sink), Box::new(std::io::stdout()), secrets.clone())) } else { Box::new(sink) };
        let budget = (MAX_REQUESTS_PER_MIN as usize).saturating_sub(requests_per_min(o.poll_secs, 1).ceil() as usize);
        let mut h = paper::PaperHook::new(mode, &o.symbol, &o.strategy, cfg.stop_file.clone(), sink, &prior, budget).with_kill_file(paper::kill_path(repo));
        println!("host machine: {}", paper::host_name());
        let lines = if h.is_send() { h.start(now_ms(), read_adv(&keys, &o.symbol, &date), &paper::peak_path(&algo_dir(repo)))? } else { h.start_dry() };
        println!("paper broker: {} (host constant {}), order journal {}", if h.is_send() { "SEND" } else { "dry run" }, paper::PAPER_HOST, order_file.display());
        for l in lines {
            println!("  {l}");
        }
        println!("  account check result (paper: yes or no): {}", h.paper_check);
        println!("  limits (paper table): 1 share, limit orders, day orders, long only, no margin, no option, at most {} orders a minute and {} a day, loss stop {}% of the capital", paper::LIMITS.orders_per_min, paper::LIMITS.orders_per_day, paper::LIMITS.day_loss_pct);
        cfg.max_loss = cfg.max_loss.min(h.day_loss_limit());
        hook = Some(h);
    }
    println!("{}", warm_up(&mut demo, &keys, &o.symbol));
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
            engine = engine.with_start_position(qty, entry);
        }
        engine = engine.with_hook(Box::new(h));
    }
    let s = drive(&mut live, &mut engine, Some(&mut inputs));
    let minutes = started.elapsed().as_secs_f64() / 60.0;
    let reqs = live.requests();
    println!("{}", s.text());
    println!("requests: {reqs} in {minutes:.1} minutes = {:.1} a minute", if minutes > 0.0 { reqs as f64 / minutes } else { 0.0 });
    save_summary(&dir.join(format!("{}-summary.json", o.strategy)), &s, serde_json::json!({"mode": "live", "date": date, "requests": reqs, "requests_per_min": if minutes > 0.0 { reqs as f64 / minutes } else { 0.0 }, "broker": broker_note}))?;
    report_to_harness("run", &date, &o, &s);
    Ok(0)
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
    let recorded = dir.join(format!("{}-inputs.jsonl", o.strategy));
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
    let journal = open_new(&dir.join(format!("{}-replay-journal.jsonl", o.strategy)))?;
    let mut engine = Engine::new(cfg, demo, Some(Box::new(journal)));
    let s = drive(&mut Replay::new(inputs), &mut engine, None);
    println!("{}", s.text());
    save_summary(&dir.join(format!("{}-replay-summary.json", o.strategy)), &s, serde_json::json!({"mode": "replay", "date": date, "source": source}))?;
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
    fn poll_rate_is_limited() {
        assert!((requests_per_min(DEFAULT_POLL_SECS, 1) - 60.0).abs() < 1e-9);
        assert!(parse_opts(&args("--strategy demo")).is_ok());
        assert!(parse_opts(&args("--strategy demo --poll-secs 0.5")).is_ok()); // 120 a minute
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
}
