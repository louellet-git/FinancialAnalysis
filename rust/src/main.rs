//! `fa`: command-line access to FinancialAnalysis. Rates, bonds, forwards, futures, models,
//! DCF, backtest, verdict, report, recon and trade are Rust. Typed commands print pretty JSON.

use financial_analysis::{CheckResult, Fa};
use serde::Serialize;
use std::process::ExitCode;

mod serve;

const USAGE: &str = "\
fa - FinancialAnalysis in Rust

USAGE:
  fa rates [snapshot] [--date D]                  curves, SOFR, EFFR, FOMC range, inflation
  fa rates yield --tenor 10Y [--real] [--date D]  one Treasury par yield
  fa rates curve [--real] [--date D]              one full Treasury curve
  fa rates history --tenor 10Y --start D [--end D] [--real]
  fa rates nyfed --rate SOFR|EFFR|OBFR|TGCR|BGCR [--date D]
  fa rates nyfed --from D [--to D] --out FILE [--rate R]  history in one file (default EFFR and SOFR)
  fa rates inflation [--date D]                   breakevens, 5y5y forward, CPI (BLS)
  fa rates fred --series ID [--start D] [--raw]   any FRED series
  fa rates derived --out DIR [--from-year Y] [--to-year Y]  T10Y3M, DFII10, T10YIE from the Treasury curves, FRED form
  fa rates check [--days N]                       cross-check against FRED (exit 1 on mismatch)
  fa bonds [snapshot] [--date D]                  every rating (HQM + step), HQM corporate curve
  fa bonds hqm-compare --xls FILE... --fred-dir DIR  Treasury HQM spot files against FRED HQMCB*YR
  fa bonds step|yield|over10y --rating A- [--date D]
                                                  step over HQM, cost of debt (UST 10Y + HQM basis + step), or kd_spread (basis + step)
  fa bonds hqm [--date D]                         Treasury HQM corporate spot curve (monthly)
  fa bonds hqm get [--force]                      download the Treasury HQM spot files into data/raw/bonds/treasury_hqm/
  fa forwards [--date D]                          GSW zero-coupon yields and forward rates (Federal Reserve Board)
  fa forwards check [--days N]                    GSW par yields against Treasury (exit 1 on mismatch)
  fa forwards check --stats --from-store [--from D] [--to D]   GSW minus Treasury par by tenor, stored files only
  fa futures roots                                contract facts of each root
  fa futures quote SYMBOL [--date D]              last daily value; SYMBOL is a root (ES) or a contract (ESZ26)
  fa futures history SYMBOL --start D [--end D]   daily values of a contract or of the Yahoo series of a root
  fa futures curve ROOT [--date D]                all listed contracts of one root; rate futures give the implied rate
  fa futures positions ROOT [--weeks N]           CFTC Commitments of Traders (financial futures)
  fa futures policy-path [--date D]               policy-rate path from SOFR options (Atlanta Fed)
  fa futures check [--date D]                     cross-checks of two sources (exit 1 on mismatch)
  fa models calibrate|rolling|frequencies|compare|simulate ...
                                                  stochastic rate models (Rust); see below
  fa vol fit heston|bates --symbol T --date D [--rate R] [--expiry-max DAYS]
                                                  fit Heston or Bates to a stored option snapshot (fa vol --help)
  fa usage record|show [--week] ...                tokens by ticket, head and agent type from session transcripts; --week: USD of this week (fa usage --help)
  fa dcf drivers|classic|scenarios|models ...     Monte Carlo DCF in Rust (fa dcf --help)
  fa selftest golden [--case NAME] [--cases PATH] [--update REASON [--case NAME | --all]]
                                                  stored commands with the SHA-256 of their expected output; an input file that changed makes a case SKIPPED (fa selftest golden --help)
  fa backtest TICKER [--horizon Y] [--simulations N] [--seed S]
                                                  point-in-time vintage backtest of revenue and FCF projections (Rust)
  fa verdict TICKER [--price P] [--rf-date D|today] [--rf-base-date D] [--rating A-]
             [--simulations N] [--seed S] [--live-closes]
                                                  Monte Carlo verdict; without --price: the last close of the price cache;
                                                  --live-closes adds the closes after it from Alpaca, in memory (keys);
                                                  --rf-date takes the Treasury 10Y as rf,
                                                  --rating takes the kd spread of the rating (HQM basis + step; Treasury files)
  fa prices get TICKER... [--tickers-file F] [--source S] [--full]   daily price history into data/raw (fa prices --help)
  fa prices intraday SYMBOL [--interval 1m|5m] --from D [--to D]   1- and 5-minute bars of Alpaca (free key) into data/raw/trading
  fa arb run --symbol T --date D [--time HHMM] [--rate R] [--out PATH]   # register checks on one stored snapshot (cache only)
  fa arb run --symbol T --from D --to D [--rate R] [--out PATH]         # the same on each stored date; breaks that stay
  fa options snapshot SYMBOL [--source alpaca] | history SYMBOL --date D | --from D --to D
                                                  option chain of today, or the surface of past dates from daily closes (fa options --help)
  fa prices show TICKER [--from D] [--to D] | last TICKER... | check TICKER... [--sources A,B]
                                                  rows of the cache, last close, or a cross-check of two sources
  fa fund holdings TICKER [--cache DIR] [--top N] [--from D] [--to D]  ETF holdings from the SEC N-PORT report (newest, or the history from D)
  fa fund attribution TICKER [--from D] [--to D] [--cache DIR]  ETF layers 1 and 2 from the N-PORT history: net assets, premium, parts of the return
  fa estimates get TICKER... [--tickers-file F] [--endpoints LIST] [--momentum] [--refresh]
                                                  analyst consensus EPS, price targets, surprises into data/raw (Nasdaq site, no key)
  fa estimates show TICKER [--price P]            consensus by period, revisions, forward P/E, target against the last close
  fa spf get [--cache DIR]                        Philadelphia Fed SPF medianLevel.xlsx into DIR/macro/spf (dated copy)
  fa spf show [--cache DIR] [--file F]            Q1 long-run medians (RGDP10, CPI10, STOCK10, BOND10, BILL10), release dates
  fa commodity get gold|oil|uranium [--cache DIR] gold, oil: World Bank Pink Sheet file (CC BY 4.0); uranium: IMF PCPS series, one API request (IMF attribution)
  fa commodity show gold|oil|uranium [--from YYYY-MM] monthly price: gold USD per troy ounce, oil USD per barrel, uranium USD per pound (monthly averages)
  fa earnings calendar [TICKER...] [--tickers-file F] [--from D] [--days N]
                                                  Nasdaq earnings calendar scan, then the next report date of each ticker
  fa earnings dates TICKER... [--tolerance N]     past report dates against the SEC filing list (8-K item 2.02), next date
  fa macro premium-test --series FILE [--dfii10 FILE] [--t10yie FILE] [--cache DIR] [--out FILE] [--exclude-from D --exclude-to D] [--list sp500|sp100]
                                                  frozen test of the weekly change of the implied premium (fa macro premium-test --help)
  fa macro fund-drivers [--cache DIR] [--out FILE]  frozen layer-3 study of URA and GLD against outside drivers (design 2026-11-25-fund-drivers)
  fa macro fund-drivers --rest [--cache DIR] [--wgc FILE] [--exclude-event D] [--out FILE]   the three tests of design 2026-11-30-fund-rest
  fa macro ranges [--cache DIR] [--calibration-only]   1-month ranges of gold, uranium, GLD, URA and their tests (design 2026-12-06-e7)
  fa macro hqm-spread [--cache DIR] [--from YYYY-MM]    monthly HQM 10Y less UST 10Y spread (percentage points)
  fa macro dollar [--from YYYY-MM]                      H.10 broad dollar index at each month end (Federal Reserve Board; no copy)
  fa macro option-bars [GLD URA] [--from YYYY-MM] [--to YYYY-MM] [--cache DIR]  Alpaca option bars at each month end (session cache)
  fa macro state --date D [--cache DIR] [--out FILE] [--allow-late] [--no-premium]  market prices of a date: curve, forwards, real yields, HQM spread, premium
  fa macro signal-b [--cache DIR]                  E7 signal B: long or flat on GLD and URA against buy and hold (registered test)
  fa recon bonds [--date D] [--out FILE]          bond values from our rates vs market prices (see: fa recon help)
  fa recon bills [--date D]                       tests of each cause of the bill difference of recon bonds
  fa recon rich-cheap [--date D] [--out FILE]     fitted NSS curve, difference of each security, rich and cheap candidates
  fa recon history [--from D] [--to D] [--out F]  the same difference over the cached dates: how long it lasts
  fa recon history --lasting [--to D] [--min-dates N] [--same-sign S] [--min-abs-bp B]   the securities that stay rich or cheap (stored files only)
  fa portfolio backtest --strategy value-rank|momentum --start D --end D [--rebalance monthly|quarterly] [--cost-bp N] [--tickers-file F] [--cache DIR]
                                                  portfolio backtest with costs, point-in-time, against SPY (fa portfolio --help)
  fa portfolio panel --tickers-file F --start D [--out FILE]
                                                  the value-rank scores, computed once; then fa portfolio backtest --panel FILE (fa portfolio --help)
  fa portfolio calibrate --start D [--block-weeks N] [--ranks-out F] [--entries-out F] [--stress-file F]
                                                  the weekly rule against the 13-week outcome: tests T2 to T4 (fa portfolio --help)
  fa portfolio trades --panel F --rules F --out F [--summary F] [--borrow-bp N] [--shuffle SEED] [--cache DIR]
                                                  the trade simulator: each rule of a grid on the panel, entry at the next open, target, stop, time (fa portfolio --help)
  fa portfolio walkforward --trades F --out F [--placebo-trades F] [--hypothesis F] [--cache DIR]
                                                  the walk-forward choice of the rule and the page P1 to P5 of the trade-level backtest (fa portfolio --help)
  fa trade fetch [--symbol S]... [--interval I]...  download the bars of the option bots (Yahoo) into the CSV cache
  fa trade backtest [--bot ID]... [--max-risk N] [--out FILE] [-v]   backtest the option bots (fa trade backtest --help)
  fa trade paper [BOT]... [--no-refresh] [--no-live]   forward paper trading (signals on the Alpaca indicative chain) (fa trade paper --help)
  fa trade pricecheck --from D --to D [--fetch]   gap between the model price and the Alpaca historical bar close (fa trade pricecheck --help)
  fa trade insurer [--bars]   backtest of one SPY put credit spread at a time, model and Alpaca bars (fa trade insurer --help)
  fa trade base-sleeve [--cache DIR]   the table of the base sleeve: a fixed share in the market, the rest in bills; L from trading/sleeves/base-sleeve.toml (fa trade base-sleeve --help)
  fa trade premium [--horizon N] [--lag N]   implied against realised variance of SPY (VIX 21 days, VIX1D 1 day)
  fa algo run|replay --strategy demo [--date D] [--poll-secs N] [--max-pos N] [--max-loss USD] ...   algo engine, own paper simulator, no order (fa algo --help)
  fa sync [TICKER...] [--tickers-file F] [--only A,B] [--skip A,B] [--force] [--dry-run] [--max-minutes N]
                                                  bring all cached data sets up to date, only the old ones, one queue for each host (fa sync --help)
  fa sync --status [TICKER...]                    age of each data set from the cache files, no request
  fa board check [--json]                         rule faults of the ticket board, for each head; reads git only (origin/main), changes nothing
  fa import TICKER... [--refresh] [--periods N]   SEC data to the standard variables: data/processed/<TICKER>.json
  fa analyze TICKER [--refresh] [--out FILE] [--no-market] [--no-options] [--no-estimates]
                                                  import, market data, and the nine-sheet xlsx file (fa analyze --help)
  fa report TICKER [--price P] [--out FILE]       single-page HTML company report: price, fundamentals, DCF, driver model,
                                                  backtest, options (fa report --help)
  fa serve [--port N] [--no-open]                 local viewer in the browser (http://127.0.0.1:8765/)

D is YYYY-MM-DD or 'today'. Rates are decimals (0.0507 = 5.07%).

ENVIRONMENT:
  FA_REPO    repository root (default: the repository that holds this crate)
  FA_CACHE_ONLY=1 (or the flag --cache-only on any command)
             no request and no file write: a missing cache file is an error that names the file and the command that fetches it
             (fa sync and the get or fetch commands refuse). It does not stop git: the KILL check of the order task
             still runs `git fetch`; an order run under cache-only stops at its first broker call";

/// Default subcommand "snapshot" when none (or only a flag) is given.
fn with_default_sub(rest: &[String]) -> (Vec<String>, String) {
    let mut args = rest.to_vec();
    match rest.first() {
        Some(s) if !s.starts_with('-') => (args, s.clone()),
        _ => {
            args.insert(0, "snapshot".into());
            (args, "snapshot".into())
        }
    }
}

fn exit_on_mismatch(results: &[CheckResult]) -> ExitCode {
    if results.iter().any(|r| !r.mismatches.is_empty()) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// `--name value` in the arguments after the command word.
fn flag(rest: &[String], name: &str) -> Option<String> {
    rest.iter().position(|a| a == name).and_then(|i| rest.get(i + 1)).cloned()
}

fn has(rest: &[String], name: &str) -> bool {
    rest.iter().any(|a| a == name)
}

fn days_flag(rest: &[String], default: u32) -> Result<u32, String> {
    flag(rest, "--days").map_or(Ok(default), |d| d.parse::<u32>().map_err(|_| format!("bad --days '{d}'")))
}

fn bonds(fa: &Fa, rest: &[String]) -> financial_analysis::Result<ExitCode> {
    let (args, sub) = with_default_sub(rest);
    let date = flag(&args, "--date");
    let date = date.as_deref();
    let rating = flag(&args, "--rating").unwrap_or_else(|| "A".into());
    match sub.as_str() {
        "snapshot" => print_json(&fa.credit_snapshot(date)?),
        "step" | "spread" => print_json(&fa.rating_step(&rating)?),
        "yield" => print_json(&fa.corporate_yield(&rating, date)?),
        "over10y" => print_json(&fa.spread_over_10y(&rating, date)?),
        "hqm" if args.get(1).map(String::as_str) == Some("get") => {
            // fa bonds hqm get [--force]: the Treasury HQM spot files into data/raw/bonds/treasury_hqm/
            let cache = fa.repo.join("data").join("raw");
            let force = match financial_analysis::hqm::get_args(&args[2..]) {
                Ok(f) => f,
                Err(e) => return Ok(usage_error(&e)),
            };
            let mut fetch = |url: &str| financial_analysis::hostnet::get(url, &[], financial_analysis::rates::DELAY_SECONDS);
            match financial_analysis::hqm::get(&cache, force, mapcheck::dates::today(), &mut fetch) {
                Ok(rows) => {
                    for (name, what) in &rows {
                        println!("{name}: {what}");
                    }
                    if rows.iter().any(|(_, w)| w.starts_with("failed")) {
                        return Ok(ExitCode::from(1));
                    }
                }
                Err(e) => return Ok(usage_error(&e)),
            }
        }
        "hqm" => print_json(&fa.hqm_curve(date)?),
        "hqm-compare" => {
            // fa bonds hqm-compare --xls FILE [--xls FILE ...] --fred-dir DIR: the Treasury HQM files against the FRED files
            let xls: Vec<std::path::PathBuf> = args.windows(2).filter(|w| w[0] == "--xls").map(|w| w[1].clone().into()).collect();
            let Some(dir) = flag(&args, "--fred-dir") else { return Ok(usage_error("bonds hqm-compare needs --xls FILE and --fred-dir DIR")) };
            if xls.is_empty() {
                return Ok(usage_error("bonds hqm-compare needs --xls FILE"));
            }
            match financial_analysis::hqm::compare_files(&xls, std::path::Path::new(&dir)) {
                Ok(r) => print_json(&r.iter().map(|c| serde_json::json!({
                    "maturity": c.maturity, "months_in_both": c.both, "equal": c.equal, "off_by_0.01": c.off_by_one_hundredth,
                    "larger": c.larger, "max_diff": c.max_diff, "first_treasury": c.first_ours, "first_fred": c.first_fred})).collect::<Vec<_>>()),
                Err(e) => return Ok(usage_error(&e)),
            }
        }
        other => return Ok(usage_error(&format!("unknown bonds command '{other}'"))),
    }
    Ok(ExitCode::SUCCESS)
}

fn print_json<T: Serialize>(value: &T) {
    println!("{}", serde_json::to_string_pretty(value).expect("serializable"));
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("fa: {msg}\n\n{USAGE}");
    ExitCode::from(64)
}

fn rates(fa: &Fa, rest: &[String]) -> financial_analysis::Result<ExitCode> {
    let (args, sub) = with_default_sub(rest);
    let date = flag(&args, "--date");
    let date = date.as_deref();
    let real = has(&args, "--real");
    match sub.as_str() {
        "snapshot" => print_json(&fa.snapshot(date)?),
        "yield" => print_json(&fa.treasury_yield(&flag(&args, "--tenor").unwrap_or_else(|| "10Y".into()), date, real)?),
        "nyfed" if has(&args, "--from") || has(&args, "--to") || has(&args, "--out") => {
            let (Some(from), Some(out), None) = (flag(&args, "--from"), flag(&args, "--out"), date) else {
                return Ok(usage_error("rates nyfed history needs --from D and --out FILE, and takes no --date"));
            };
            if has(&args, "--to") && flag(&args, "--to").is_none() {
                return Ok(usage_error("--to needs a date"));
            }
            let one = flag(&args, "--rate");
            let names: Vec<&str> = one.as_deref().map_or(financial_analysis::rates_nyfed::DEFAULT_RATES.to_vec(), |r| vec![r]);
            print_json(&fa.nyfed_file(&names, &from, flag(&args, "--to").as_deref(), std::path::Path::new(&out))?)
        }
        "nyfed" => print_json(&fa.nyfed(&flag(&args, "--rate").unwrap_or_else(|| "SOFR".into()), date)?),
        "curve" => print_json(&fa.curve(date, real)?),
        "history" => {
            let Some(start) = flag(&args, "--start") else { return Ok(usage_error("rates history needs --start D")) };
            let tenor = flag(&args, "--tenor").unwrap_or_else(|| "10Y".into());
            print_json(&fa.history(&tenor, &start, flag(&args, "--end").as_deref(), real)?)
        }
        "fred" => {
            let Some(series) = flag(&args, "--series") else { return Ok(usage_error("rates fred needs --series ID")) };
            print_json(&fa.fred(&series, flag(&args, "--start").as_deref(), has(&args, "--raw"))?)
        }
        "inflation" => print_json(&fa.inflation(date)?),
        "derived" => {
            let Some(out) = flag(&args, "--out") else { return Ok(usage_error("rates derived needs --out DIR")) };
            let year = |n: &str| flag(&args, n).map(|v| v.parse::<i64>().map_err(|_| format!("bad {n} '{v}'")));
            let (from, to) = match (year("--from-year").transpose(), year("--to-year").transpose()) {
                (Ok(f), Ok(t)) => (f, t),
                (Err(m), _) | (_, Err(m)) => return Ok(usage_error(&m)),
            };
            print_json(&fa.rates_derived(std::path::Path::new(&out), from, to)?)
        }
        "check" => {
            let results = match days_flag(&args, 30) {
                Ok(d) => fa.check(d)?,
                Err(m) => return Ok(usage_error(&m)),
            };
            print_json(&results);
            return Ok(exit_on_mismatch(&results));
        }
        other => return Ok(usage_error(&format!("unknown rates command '{other}'"))),
    }
    Ok(ExitCode::SUCCESS)
}

fn forwards_cmd(fa: &Fa, rest: &[String]) -> ExitCode {
    let flag = |name: &str| rest.iter().position(|a| a == name).and_then(|i| rest.get(i + 1)).cloned();
    let has = |name: &str| rest.iter().any(|a| a == name);
    let result = if has("--help") || has("-h") || has("help") {
        println!("{}", financial_analysis::forwards::HELP);
        Ok(ExitCode::SUCCESS)
    } else if has("--stats") || has("--from-store") {
        if rest.first().map(String::as_str) == Some("check") && has("--stats") && has("--from-store") {
            financial_analysis::forwards::par_stats(&fa.repo, flag("--from").as_deref(), flag("--to").as_deref()).map(|(from, to, s)| {
                print!("{}", financial_analysis::forwards::stats_text(&from, &to, &s));
                ExitCode::SUCCESS
            })
        } else {
            Err("use: fa forwards check --stats --from-store [--from D] [--to D]".to_string())
        }
    } else if rest.first().map(String::as_str) == Some("check") {
        let days = flag("--days").map_or(Ok(30), |d| d.parse::<u32>().map_err(|_| format!("bad --days '{d}'")));
        days.and_then(|d| financial_analysis::forwards::check(&fa.repo, d)).map(|r| {
            print_json(&r);
            exit_on_mismatch(&r)
        })
    } else {
        financial_analysis::forwards::forwards(&fa.repo, flag("--date").as_deref()).map(|f| {
            print_json(&f);
            ExitCode::SUCCESS
        })
    };
    result.unwrap_or_else(|e| {
        eprintln!("fa: {e}");
        ExitCode::from(2)
    })
}

/// `fa verdict TICKER --price P ...`
fn verdict_cmd(fa: &Fa, rest: &[String]) -> financial_analysis::Result<ExitCode> {
    let flag = |name: &str| flag(rest, name);
    let Some(ticker) = rest.first().filter(|t| !t.starts_with('-')) else {
        return Ok(usage_error("verdict needs a ticker"));
    };
    // `--live-closes`: the close after the store rows, in memory; the report of the read goes to stderr (stdout is the JSON)
    let live_on = rest.iter().any(|a| a == financial_analysis::market::live_closes::FLAG);
    if live_on && flag("--price").is_some() {
        return Ok(usage_error("verdict: --live-closes reads the price; do not give --price with it"));
    }
    let mut live_has_ticker = false;
    if live_on {
        let cache = financial_analysis::market::price_cli::cache_dir(&fa.repo);
        match financial_analysis::market::live_closes::read(&fa.repo, &cache, std::slice::from_ref(ticker)) {
            Ok(s) => {
                // with no new row, the close is still the old one of the store, and the warning on its age must stay
                live_has_ticker = s.added > 0;
                eprint!("{}", s.text());
            }
            Err(e) => return Ok(usage_error(&e)),
        }
    }
    let price = match flag("--price") {
        Some(p) => match p.parse::<f64>() {
            Ok(p) => p,
            Err(_) => return Ok(usage_error("verdict needs --price P (a number)")),
        },
        None => match financial_analysis::market::price_cli::cached_price(&fa.repo, ticker) {
            Ok((p, note)) => {
                eprintln!("fa: {note}");
                p
            }
            Err(e) => return Ok(usage_error(&e)),
        },
    };
    // the age warning is about the store file; a run with a newer row in memory does not use the old close
    if flag("--price").is_none() && !live_has_ticker {
        if let Some(w) = financial_analysis::sync::old_data_warning(&fa.repo, ticker, &[financial_analysis::sync::dataset::DataSet::Prices]) {
            eprintln!("fa: {w}");
        }
    }
    let parse = |name: &str| -> Result<Option<i64>, String> {
        flag(name).map_or(Ok(None), |v| v.parse::<i64>().map(Some).map_err(|_| format!("bad {name} '{v}'")))
    };
    let (simulations, seed) = match (parse("--simulations"), parse("--seed")) {
        (Ok(s), Ok(d)) => (s, d),
        (Err(m), _) | (_, Err(m)) => return Ok(usage_error(&m)),
    };
    let opts = financial_analysis::VerdictOptions {
        simulations: simulations.map(|s| s.max(0) as u32),
        seed,
        rf_date: flag("--rf-date"),
        rf_base_date: flag("--rf-base-date"),
        rating: flag("--rating"),
    };
    print_json(&fa.verdict(ticker, price, &opts)?);
    Ok(ExitCode::SUCCESS)
}

fn dispatch(fa: &Fa, args: &[String]) -> financial_analysis::Result<ExitCode> {
    match args.first().map(String::as_str) {
        None | Some("help" | "-h" | "--help") => {
            println!("{USAGE}\n\nMODELS (fa models ...):\n{}", financial_analysis::ratemodels::cli::USAGE);
            Ok(ExitCode::SUCCESS)
        }
        Some("rates") => rates(fa, &args[1..]),
        Some("bonds") => bonds(fa, &args[1..]),
        Some("recon") => Ok(financial_analysis::recon::run(fa, &args[1..])),
        Some("models") => financial_analysis::ratemodels::cli::run(&fa.repo, &args[1..]).map(|_| ExitCode::SUCCESS).or_else(|e| {
            eprintln!("fa: {e}");
            Ok(ExitCode::from(2))
        }),
        Some("forwards") => Ok(forwards_cmd(fa, &args[1..])),
        Some("futures") => Ok(financial_analysis::futures::cli::run(&fa.repo, &args[1..])),
        // `--report-out` of the sleeve report: see `sleeve_report::takes_report_out`.
        Some("portfolio") if financial_analysis::portfolio::sleeve_report::takes_report_out(&args[1..]) => match financial_analysis::portfolio::sleeve_report::run(&fa.repo, &args[2..]) {
            Ok(()) => Ok(ExitCode::SUCCESS),
            Err(e) => {
                eprintln!("fa: {e}");
                Ok(ExitCode::from(2))
            }
        },
        Some("portfolio") => Ok(ExitCode::from(financial_analysis::portfolio::cli::run(&fa.repo, &args[1..]))),
        Some("backtest") => Ok(ExitCode::from(financial_analysis::dcf::cli::backtest(&fa.repo, &args[1..]))),
        Some("dcf") => Ok(ExitCode::from(financial_analysis::dcf::cli::run(&fa.repo, &args[1..]))),
        Some("arb") => match financial_analysis::market::arb_run::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("options") => match financial_analysis::market::options_cli::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("prices") => match financial_analysis::market::price_cli::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("commodity") => match financial_analysis::market::commodity::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("spf") => match financial_analysis::market::spf::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("splits") => match financial_analysis::market::splits_cli::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("members") => match financial_analysis::market::members_cli::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("universe") => match financial_analysis::market::universe_cli::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("fund") => match financial_analysis::market::fund_holdings::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("estimates") => match financial_analysis::market::estimates_cli::run_estimates(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("earnings") => match financial_analysis::market::estimates_cli::run_earnings(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("vol") => match financial_analysis::volmodels::cli::run(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("selftest") => match args.get(1).map(String::as_str) {
            Some("golden") => Ok(ExitCode::from(financial_analysis::selftest::command(&fa.repo, &args[2..]))),
            _ => Ok(usage_error("selftest needs a command: golden")),
        },
        Some("macro") => match financial_analysis::macro_test::command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(financial_analysis::macro_test::CmdError::Usage(e)) => Ok(usage_error(&e)),
            Err(financial_analysis::macro_test::CmdError::Data(e)) => {
                eprintln!("fa: data error: {e}");
                Ok(ExitCode::from(65))
            }
        },
        Some("verdict") => verdict_cmd(fa, &args[1..]),
        Some("trade") => match args.get(1).map(String::as_str) {
            Some("backtest") => match financial_analysis::trading::cli::backtest(&fa.repo, &args[2..]) {
                Ok(code) => Ok(ExitCode::from(code as u8)),
                Err(e) => Ok(usage_error(&e)),
            },
            Some("base-sleeve") => match financial_analysis::trading::base_sleeve::command(&fa.repo, &args[2..]) {
                Ok(code) => Ok(ExitCode::from(code as u8)),
                Err(e) => Ok(usage_error(&e)),
            },
            Some("fetch") => match financial_analysis::trading::fetch::command(financial_analysis::trading::data::Store::from_env(&fa.repo).dir(), &args[2..]) {
                Ok(code) => Ok(ExitCode::from(code as u8)),
                Err(e) => Ok(usage_error(&e)),
            },
            Some("insurer") => match financial_analysis::trading::insurer::command(&fa.repo, &args[2..]) {
                Ok(code) => Ok(ExitCode::from(code as u8)),
                Err(e) => Ok(usage_error(&e)),
            },
            Some("premium") => match financial_analysis::trading::premium::command(&fa.repo, &args[2..]) {
                Ok(code) => Ok(ExitCode::from(code as u8)),
                Err(e) => Ok(usage_error(&e)),
            },
            Some("pricecheck") => match financial_analysis::trading::pricecheck::command(&fa.repo, &args[2..]) {
                Ok(code) => Ok(ExitCode::from(code as u8)),
                Err(e) => Ok(usage_error(&e)),
            },
            Some("paper") => match financial_analysis::trading::paper::command(&fa.repo, &args[2..]) {
                Ok(code) => Ok(ExitCode::from(code as u8)),
                Err(e) => Ok(usage_error(&e)),
            },
            _ => Ok(usage_error("trade needs a command: backtest, base-sleeve, fetch, insurer, paper, premium or pricecheck")),
        },
        Some("usage") => match financial_analysis::usage::command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("board") => match financial_analysis::board_check::command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("algo") => match financial_analysis::trading::algo::cli::command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("sync") => match financial_analysis::sync::command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("import") => match financial_analysis::company::import_command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("analyze") => match financial_analysis::analyze::command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("report") => match financial_analysis::report::command(&fa.repo, &args[1..]) {
            Ok(code) => Ok(ExitCode::from(code as u8)),
            Err(e) => Ok(usage_error(&e)),
        },
        Some("serve") => {
            if args[1..].iter().any(|a| a == "-h" || a == "--help") {
                println!("{}", serve::USAGE);
                return Ok(ExitCode::SUCCESS);
            }
            Ok(serve::serve(fa.clone(), &args[1..]))
        }
        Some(other) => Ok(usage_error(&format!("unknown command '{other}'"))),
    }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    financial_analysis::cache_only::take_flag(&mut args);
    match dispatch(&Fa::from_env(), &args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("fa: {e}");
            ExitCode::from(2)
        }
    }
}
