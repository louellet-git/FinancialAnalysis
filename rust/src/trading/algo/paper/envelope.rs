use super::*;

// ---------------------------------------------------------------- the envelope and the admission of a task

/// The committed envelope of the paper order tasks (Quality and Risk owns it; `docs/QUALITY-STANDARDS.md` section 8, "Automatic admission").
pub const ENVELOPE_FILE: &str = "trading/algo/envelope.toml";

/// The version of the envelope that this code runs (v3: S3, 2026-12-01).
pub const ENVELOPE_VERSION: i64 = 3;

/// The constants that the envelope is compared with (the rest are `LIMITS`, `SYMBOLS`, `MAX_API_ERRORS` and the `option` constants).
pub const ORDER_TYPES: [&str; 1] = ["limit"];

pub const TIME_IN_FORCE: [&str; 1] = ["day"];

pub const BROKERS: [&str; 1] = ["alpaca-paper"];

pub const LONG_ONLY: bool = true;

pub const MARGIN: bool = false;

pub const MAX_OPEN_OPTION_POSITIONS: usize = 1;

pub const MAX_TASK_LIFE_DAYS: i64 = 92;

/// G5, the request budget: each sleeve's process makes at most this many requests a minute (data and trading together); the Alpaca plan allows
/// `ACCOUNT_REQUESTS_PER_MIN` for the account, and `SLEEVES_AT_THE_SAME_TIME` sleeves run at the same time.
pub const REQUESTS_PER_MIN_PER_SLEEVE: usize = 60;

pub const ACCOUNT_REQUESTS_PER_MIN: usize = 200;

/// S3 (Quality and Risk, 2026-12-01): every known sleeve may run at the same time: 3 x 60 = 180, inside the 200 of the account.
pub const SLEEVES_AT_THE_SAME_TIME: usize = KNOWN_SLEEVES.len();

/// The trading window (docs/QUALITY-STANDARDS.md section 8, "Trading window"): the full session by default.
pub const EARLIEST_NEW_YORK: &str = "09:35";

pub const NO_NEW_POSITION_AFTER_NEW_YORK: &str = "15:45";

pub const LATEST_UNTIL_NEW_YORK: &str = "15:55";

/// The market calendar of step B is read from this many calendar days before today (the ALERT on the expiry day needs the days before it).
pub const CALENDAR_BACK_DAYS: i32 = 14;

/// The words in the refusal at the cap of orders a day. The report reads them in the journal.
pub const CAP_REACHED_TEXT: &str = "cap reached";

/// The three times of the window in seconds after New York midnight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub earliest: i64,
    /// An order that opens or adds to a position is refused from this time.
    pub no_new: i64,
    /// No order at all from this time.
    pub latest: i64,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub version: i64,
    pub date: String,
    pub account: EnvAccount,
    pub task: EnvTask,
    pub stock: EnvStock,
    pub caps: EnvCaps,
    pub stops: EnvStops,
    pub options: EnvOptions,
    #[serde(default)]
    pub sleeve: Vec<EnvSleeve>,
}

/// One sleeve of the envelope (v2): a name (the client id part), a share of the paper account, and its own limits. A sleeve can only narrow the
/// account limits. A field that the order code does not know stays `None`, and a task for a sleeve whose fields cannot be checked is refused.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvSleeve {
    pub name: String,
    pub capital_share_pct: f64,
    pub instruments: Vec<String>,
    pub symbols: Option<Vec<String>>,
    pub max_qty: Option<i64>,
    pub underlyings: Option<Vec<String>>,
    /// The benchmark of the sleeve test (docs/QUALITY-STANDARDS.md section 8, "Paper sleeve evaluation"): one benchmark for each sleeve.
    #[serde(default)]
    pub benchmarks: Vec<String>,
    /// Benchmarks that are shown for information and are not a test (for example SPY total return for a stock sleeve of a narrow universe).
    #[serde(default)]
    pub report_also: Vec<String>,
    // The fields of a sleeve that the order code does not run yet (dcf-stocks): read, never used. `admit` refuses a task for such a sleeve.
    pub long_only: Option<bool>,
    pub universe: Option<String>,
    pub universe_note: Option<String>,
    pub max_names: Option<i64>,
    pub max_name_pct_at_rebalance: Option<f64>,
    pub max_name_pct_after_drift: Option<f64>,
    pub max_orders_per_name_per_day: Option<i64>,
    pub min_price_usd: Option<f64>,
    pub min_median_dollar_volume_20d_usd: Option<f64>,
    pub max_order_pct_of_dollar_volume_20d: Option<f64>,
    pub rebalance: Option<String>,
    pub rebalance_spread_max_market_days: Option<i64>,
    /// Control 6 g (dcf-stocks): the cap of an order day and the order days.
    pub order_day_cap_per_name: Option<i64>,
    pub order_day_cap_extra: Option<i64>,
    pub order_day_cap_max: Option<i64>,
    pub order_day_extra_market_days: Option<i64>,
    pub fraction_decimals: Option<i64>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvAccount {
    pub host: String,
    pub paper_only: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvTask {
    pub max_life_days: i64,
    pub earliest_new_york: String,
    pub no_new_position_after_new_york: String,
    pub latest_until_new_york: String,
    pub order_types: Vec<String>,
    pub time_in_force: Vec<String>,
    pub brokers: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvStock {
    pub long_only: bool,
    /// Text of the envelope that the order code does not read (the universe of the stock sleeves and its price floor).
    pub universe_limit: Option<String>,
    pub min_price_usd: Option<f64>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvCaps {
    pub max_orders_per_day: usize,
    pub max_orders_per_minute: usize,
    /// G5: the request budget of one sleeve's process (the account plan allows `ACCOUNT_REQUESTS_PER_MIN`; the sleeves together stay inside it).
    pub max_requests_per_minute_per_sleeve: usize,
    pub max_order_pct_of_sleeve: f64,
    pub margin: bool,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvStops {
    pub daily_loss_pct: f64,
    pub sleeve_drawdown_pct: f64,
    pub max_api_errors: usize,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvOptions {
    pub allowed: bool,
    pub underlyings: Vec<String>,
    pub long_only: bool,
    pub max_contracts: i64,
    pub max_open_positions: usize,
    pub multi_leg: bool,
    pub exercise_by_program: bool,
    pub max_loss_is_debit_x100: bool,
    pub limit_at_most_ask: bool,
    pub max_quote_age_secs: i64,
    pub max_spread_pct_of_mid: f64,
    pub min_open_interest: f64,
    pub min_days_to_expiry: i32,
    pub max_days_to_expiry: i32,
    pub close_before_new_york: String,
    pub alert_last_trading_days: i64,
}

pub fn parse_envelope(text: &str) -> Result<Envelope, String> {
    toml::from_str::<Envelope>(text).map_err(|e| format!("{ENVELOPE_FILE}: {e}"))
}

/// The run-time limits are the constants of the code. The envelope never widens one: each difference is a refusal to start (a change of a limit needs a
/// change of the code and of the envelope, each with its gate).
pub fn check_envelope_constants(e: &Envelope) -> Result<(), String> {
    let mut bad: Vec<String> = vec![];
    let mut same = |name: &str, ok: bool, env: String, code: String| {
        if !ok {
            bad.push(format!("{name}: envelope {env}, code {code}"));
        }
    };
    same("version", e.version == ENVELOPE_VERSION, e.version.to_string(), ENVELOPE_VERSION.to_string());
    let list = |v: &[String]| format!("{v:?}");
    let code_list = |v: &[&str]| format!("{v:?}");
    let eq = |a: &[String], b: &[&str]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y);
    let f = |a: f64, b: f64| (a - b).abs() < 1e-9;
    same("account.host", e.account.host == PAPER_HOST, e.account.host.clone(), PAPER_HOST.into());
    same("account.paper_only", e.account.paper_only, e.account.paper_only.to_string(), "true".into());
    same("task.max_life_days", e.task.max_life_days == MAX_TASK_LIFE_DAYS, e.task.max_life_days.to_string(), MAX_TASK_LIFE_DAYS.to_string());
    same("task.earliest_new_york", e.task.earliest_new_york == EARLIEST_NEW_YORK, e.task.earliest_new_york.clone(), EARLIEST_NEW_YORK.into());
    same("task.no_new_position_after_new_york", e.task.no_new_position_after_new_york == NO_NEW_POSITION_AFTER_NEW_YORK, e.task.no_new_position_after_new_york.clone(), NO_NEW_POSITION_AFTER_NEW_YORK.into());
    same("task.latest_until_new_york", e.task.latest_until_new_york == LATEST_UNTIL_NEW_YORK, e.task.latest_until_new_york.clone(), LATEST_UNTIL_NEW_YORK.into());
    same("task.order_types", eq(&e.task.order_types, &ORDER_TYPES), list(&e.task.order_types), code_list(&ORDER_TYPES));
    same("task.time_in_force", eq(&e.task.time_in_force, &TIME_IN_FORCE), list(&e.task.time_in_force), code_list(&TIME_IN_FORCE));
    same("task.brokers", eq(&e.task.brokers, &BROKERS), list(&e.task.brokers), code_list(&BROKERS));
    same("stock.long_only", e.stock.long_only == LONG_ONLY, e.stock.long_only.to_string(), LONG_ONLY.to_string());
    same("caps.max_orders_per_day", e.caps.max_orders_per_day == LIMITS.orders_per_day, e.caps.max_orders_per_day.to_string(), LIMITS.orders_per_day.to_string());
    same("caps.max_orders_per_minute", e.caps.max_orders_per_minute == LIMITS.orders_per_min, e.caps.max_orders_per_minute.to_string(), LIMITS.orders_per_min.to_string());
    same("caps.max_requests_per_minute_per_sleeve", e.caps.max_requests_per_minute_per_sleeve == REQUESTS_PER_MIN_PER_SLEEVE, e.caps.max_requests_per_minute_per_sleeve.to_string(), REQUESTS_PER_MIN_PER_SLEEVE.to_string());
    same("caps.max_order_pct_of_sleeve", f(e.caps.max_order_pct_of_sleeve, LIMITS.order_pct), e.caps.max_order_pct_of_sleeve.to_string(), LIMITS.order_pct.to_string());
    same("caps.margin", e.caps.margin == MARGIN, e.caps.margin.to_string(), MARGIN.to_string());
    same("stops.daily_loss_pct", f(e.stops.daily_loss_pct, LIMITS.day_loss_pct), e.stops.daily_loss_pct.to_string(), LIMITS.day_loss_pct.to_string());
    same("stops.sleeve_drawdown_pct", f(e.stops.sleeve_drawdown_pct, LIMITS.sleeve_stop_pct), e.stops.sleeve_drawdown_pct.to_string(), LIMITS.sleeve_stop_pct.to_string());
    same("stops.max_api_errors", e.stops.max_api_errors == MAX_API_ERRORS, e.stops.max_api_errors.to_string(), MAX_API_ERRORS.to_string());
    let o = &e.options;
    same("options.allowed", o.allowed, o.allowed.to_string(), "true".into());
    same("options.underlyings", eq(&o.underlyings, &SYMBOLS), list(&o.underlyings), code_list(&SYMBOLS));
    same("options.long_only", o.long_only, o.long_only.to_string(), "true".into());
    same("options.max_contracts", o.max_contracts == LIMITS.max_qty, o.max_contracts.to_string(), LIMITS.max_qty.to_string());
    same("options.max_open_positions", o.max_open_positions == MAX_OPEN_OPTION_POSITIONS, o.max_open_positions.to_string(), MAX_OPEN_OPTION_POSITIONS.to_string());
    same("options.multi_leg", !o.multi_leg, o.multi_leg.to_string(), "false".into());
    same("options.exercise_by_program", !o.exercise_by_program, o.exercise_by_program.to_string(), "false".into());
    same("options.max_loss_is_debit_x100", o.max_loss_is_debit_x100, o.max_loss_is_debit_x100.to_string(), "true".into());
    same("options.limit_at_most_ask", o.limit_at_most_ask, o.limit_at_most_ask.to_string(), "true".into());
    same("options.max_quote_age_secs", o.max_quote_age_secs == option::MAX_QUOTE_AGE_SECS, o.max_quote_age_secs.to_string(), option::MAX_QUOTE_AGE_SECS.to_string());
    same("options.max_spread_pct_of_mid", f(o.max_spread_pct_of_mid, option::MAX_SPREAD_SHARE * 100.0), o.max_spread_pct_of_mid.to_string(), (option::MAX_SPREAD_SHARE * 100.0).to_string());
    same("options.min_open_interest", f(o.min_open_interest, option::MIN_OPEN_INTEREST), o.min_open_interest.to_string(), option::MIN_OPEN_INTEREST.to_string());
    same("options.min_days_to_expiry", o.min_days_to_expiry == option::MIN_DAYS, o.min_days_to_expiry.to_string(), option::MIN_DAYS.to_string());
    same("options.max_days_to_expiry", o.max_days_to_expiry == option::MAX_DAYS, o.max_days_to_expiry.to_string(), option::MAX_DAYS.to_string());
    let hm = |s: &str| super::cli::until_secs(s).ok();
    same("options.close_before_new_york", hm(&o.close_before_new_york) == Some(option::CLOSE_BEFORE_SECS), o.close_before_new_york.clone(), format!("{} s", option::CLOSE_BEFORE_SECS));
    same("options.alert_last_trading_days", o.alert_last_trading_days == option::ALERT_LAST_TRADING_DAYS, o.alert_last_trading_days.to_string(), option::ALERT_LAST_TRADING_DAYS.to_string());
    // The sleeves: the two that the code runs must be in the envelope with the values of the code. The sleeves together are at most the account.
    match e.sleeve.iter().find(|x| x.name == SLEEVE_STOCK) {
        Some(x) => {
            same("sleeve spy-a capital_share_pct", f(x.capital_share_pct, SLEEVE_STOCK_SHARE_PCT), x.capital_share_pct.to_string(), SLEEVE_STOCK_SHARE_PCT.to_string());
            same("sleeve spy-a instruments", x.instruments == ["stock"], format!("{:?}", x.instruments), "[\"stock\"]".into());
            same("sleeve spy-a symbols", x.symbols.as_deref().is_some_and(|v| eq(v, &SYMBOLS)), format!("{:?}", x.symbols), code_list(&SYMBOLS));
            same("sleeve spy-a max_qty", x.max_qty == Some(LIMITS.max_qty), format!("{:?}", x.max_qty), LIMITS.max_qty.to_string());
        }
        None => same("sleeve spy-a", false, "missing".into(), "present".into()),
    }
    match e.sleeve.iter().find(|x| x.name == SLEEVE_OPTION) {
        Some(x) => {
            same("sleeve spy-opt-b capital_share_pct", f(x.capital_share_pct, SLEEVE_OPTION_SHARE_PCT), x.capital_share_pct.to_string(), SLEEVE_OPTION_SHARE_PCT.to_string());
            same("sleeve spy-opt-b instruments", x.instruments == ["option"], format!("{:?}", x.instruments), "[\"option\"]".into());
            same("sleeve spy-opt-b underlyings", x.underlyings.as_deref().is_some_and(|v| eq(v, &SYMBOLS)), format!("{:?}", x.underlyings), code_list(&SYMBOLS));
        }
        None => same("sleeve spy-opt-b", false, "missing".into(), "present".into()),
    }
    let total: f64 = e.sleeve.iter().map(|x| x.capital_share_pct).sum();
    same("the sum of the sleeve shares", total <= 100.0, total.to_string(), "at most 100".into());
    // G5: the ledger knows the prefix of each sleeve of the envelope, and no other: the envelope has exactly the known sleeves.
    let mut names: Vec<&str> = e.sleeve.iter().map(|x| x.name.as_str()).collect();
    names.sort_unstable();
    let mut known = KNOWN_SLEEVES.to_vec();
    known.sort_unstable();
    same("the sleeves of the envelope", names == known, format!("{names:?}"), format!("{known:?}"));
    if let Some(x) = e.sleeve.iter().find(|x| x.name == SLEEVE_DCF) {
        use super::targets as tg;
        same("sleeve dcf-stocks capital_share_pct", f(x.capital_share_pct, SLEEVE_DCF_SHARE_PCT), x.capital_share_pct.to_string(), SLEEVE_DCF_SHARE_PCT.to_string());
        // Control 6 g: the numbers of the targets code.
        let int = |name: &str, v: Option<i64>, want: i64, same: &mut dyn FnMut(&str, bool, String, String)| same(name, v == Some(want), format!("{v:?}"), want.to_string());
        int("sleeve dcf-stocks order_day_cap_per_name", x.order_day_cap_per_name, tg::CAP_PER_NAME as i64, &mut same);
        int("sleeve dcf-stocks order_day_cap_extra", x.order_day_cap_extra, tg::CAP_EXTRA as i64, &mut same);
        int("sleeve dcf-stocks order_day_cap_max", x.order_day_cap_max, tg::CAP_MAX as i64, &mut same);
        int("sleeve dcf-stocks order_day_extra_market_days", x.order_day_extra_market_days, tg::EXTRA_ORDER_DAYS as i64, &mut same);
        int("sleeve dcf-stocks rebalance_spread_max_market_days", x.rebalance_spread_max_market_days, tg::EXTRA_ORDER_DAYS as i64 + 1, &mut same);
        int("sleeve dcf-stocks fraction_decimals", x.fraction_decimals, tg::FRACTION_DECIMALS as i64, &mut same);
        int("sleeve dcf-stocks max_names", x.max_names, tg::MAX_NAMES as i64, &mut same);
        int("sleeve dcf-stocks max_orders_per_name_per_day", x.max_orders_per_name_per_day, 1, &mut same);
        same("sleeve dcf-stocks max_name_pct_at_rebalance", x.max_name_pct_at_rebalance.is_some_and(|v| f(v, tg::MAX_WEIGHT * 100.0)), format!("{:?}", x.max_name_pct_at_rebalance), (tg::MAX_WEIGHT * 100.0).to_string());
    }
    // The request budgets of the sleeves that run at the same time fit in the plan of the account.
    same("the request budgets of the sleeves together", REQUESTS_PER_MIN_PER_SLEEVE * SLEEVES_AT_THE_SAME_TIME <= ACCOUNT_REQUESTS_PER_MIN, (REQUESTS_PER_MIN_PER_SLEEVE * SLEEVES_AT_THE_SAME_TIME).to_string(), format!("at most {ACCOUNT_REQUESTS_PER_MIN}"));
    same("sleeve names", e.sleeve.iter().enumerate().all(|(i, x)| e.sleeve.iter().skip(i + 1).all(|y| y.name != x.name)), "a name twice".into(), "each name once".into());
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("the envelope {ENVELOPE_FILE} and the code differ, so no run starts: {}", bad.join("; ")))
    }
}

/// The admission of a task: each field is inside the envelope, the end date is not past, and the task lives at most `max_life_days`. `today` is the
/// New York date. Nothing here reads a key or makes a request.
pub fn admit(t: &OrderTask, e: &Envelope, today: &str) -> Result<(), String> {
    use crate::trading::calendar::parse_iso;
    let mut no: Vec<String> = vec![];
    if !e.task.brokers.contains(&t.broker) {
        no.push(format!("broker {} is not in {:?}", t.broker, e.task.brokers));
    }
    if t.sleeve == "dcf-stocks" && !SLEEVE_OWN_VALUE_STOPS {
        no.push("sleeve dcf-stocks is blocked: its sleeve stop and daily loss line would use the account equity, not the own value of the sleeve (capital + the cash flows of its fills + the mark of its positions); SLEEVE_OWN_VALUE_STOPS is false".into());
    }
    if !STRATEGIES.contains(&t.strategy.as_str()) {
        no.push(format!("strategy '{}' is not a strategy of the code {:?}", t.strategy, STRATEGIES));
    }
    // The sleeve of the task: its limits narrow the account limits. A sleeve whose fields cannot be checked here is refused.
    match e.sleeve.iter().find(|x| x.name == t.sleeve) {
        None => no.push(format!("sleeve '{}' is not in the envelope", t.sleeve)),
        Some(sl) => {
            if !sl.instruments.contains(&t.instrument) {
                no.push(format!("instrument {} is not in the instruments {:?} of sleeve {}", t.instrument, sl.instruments, sl.name));
            }
            if !(sl.capital_share_pct > 0.0 && sl.capital_share_pct <= 100.0) {
                no.push(format!("sleeve {} has the capital share {}, not in (0, 100]", sl.name, sl.capital_share_pct));
            }
            if (t.strategy == STRATEGY_TARGETS) != (sl.name == SLEEVE_DCF) {
                no.push(format!("strategy {} with sleeve {}: the strategy targets runs the sleeve {SLEEVE_DCF} only, and that sleeve runs no other strategy", t.strategy, sl.name));
            }
            match t.instrument.as_str() {
                // S3: the sleeve dcf-stocks trades the names of its targets files (6 g), inside its universe; the task names no symbol.
                "stock" if sl.name == SLEEVE_DCF => {
                    if sl.universe.is_none() || sl.max_names.is_none() {
                        no.push(format!("sleeve {} has no universe or max_names", sl.name));
                    }
                    if !t.symbol.is_empty() {
                        no.push(format!("task {}: the sleeve {SLEEVE_DCF} trades the names of its targets file; the task names no symbol ({})", t.name, t.symbol));
                    }
                }
                "stock" => match (&sl.symbols, sl.max_qty) {
                    (Some(sym), Some(q)) if q >= 1 => {
                        if !sym.contains(&t.symbol) {
                            no.push(format!("symbol {} is not in the symbols {:?} of sleeve {}", t.symbol, sym, sl.name));
                        }
                    }
                    _ => no.push(format!("sleeve {} has no symbols and max_qty, so this code cannot check a task for it (its rule is not built)", sl.name)),
                },
                "option" => {
                    if !e.options.allowed {
                        no.push("options are not allowed by the envelope".into());
                    }
                    match &sl.underlyings {
                        Some(u) => {
                            if !u.contains(&t.symbol) || !e.options.underlyings.contains(&t.symbol) {
                                no.push(format!("underlying {} is not in the underlyings {:?} of sleeve {} and of the account", t.symbol, u, sl.name));
                            }
                        }
                        None => no.push(format!("sleeve {} has no underlyings, so this code cannot check a task for it", sl.name)),
                    }
                }
                other => no.push(format!("instrument '{other}' is not stock or option")),
            }
        }
    }
    match (super::cli::until_secs(t.latest()), super::cli::until_secs(&e.task.latest_until_new_york)) {
        (Ok(u), Ok(l)) if u > l => no.push(format!("latest_until {} is after the envelope time {}", t.latest(), e.task.latest_until_new_york)),
        (Ok(u), Ok(l)) => {
            // The full session is the default. A shorter window needs its reason (the hypothesis file states it).
            if u < l && t.window_reason.as_deref().is_none_or(|r| r.trim().is_empty()) {
                no.push(format!("latest_until {} is before the end of the session {}: a shorter window needs a window_reason", t.latest(), e.task.latest_until_new_york));
            }
        }
        _ => no.push("latest_until or the envelope time is not HH:MM".into()),
    }
    if !(t.poll_secs.is_finite() && t.poll_secs > 0.0) {
        no.push(format!("poll_secs {} is not valid", t.poll_secs));
    }
    match (parse_iso(&t.owner_word), parse_iso(&t.end), parse_iso(today)) {
        (Some(w), Some(en), Some(now)) => {
            if en < now {
                no.push(format!("the end date {} is in the past (today {today})", t.end));
            }
            if en < w {
                no.push(format!("the end date {} is before the owner word {}", t.end, t.owner_word));
            }
            if w > now {
                no.push(format!("the owner word is dated {}, after today ({today})", t.owner_word));
            }
            if (en - w) as i64 > e.task.max_life_days {
                no.push(format!("the task lives {} days from the owner word {} to the end {}; the envelope allows {}", en - w, t.owner_word, t.end, e.task.max_life_days));
            }
        }
        _ => no.push("owner_word, end or today is not a date".into()),
    }
    if no.is_empty() {
        Ok(())
    } else {
        Err(format!("task {} is NOT admitted: {}", t.name, no.join("; ")))
    }
}

/// The strategy name that the report form of a task must have. The sleeve `dcf-stocks` runs the strategy `targets` (it trades a
/// targets file); its backtest is the rule `dcf-sleeve`. Each other task has the name of its own strategy.
pub fn report_strategy(t: &OrderTask) -> &str {
    if t.sleeve == SLEEVE_DCF {
        "dcf-sleeve"
    } else {
        &t.strategy
    }
}

/// The text of a file on origin/main, by its path from the repository root (`cli::remote_file_text`). Any error refuses (fail closed).
pub type MainText<'a> = &'a mut dyn FnMut(&str) -> Result<String, String>;

/// The report form of a task (`report = "..."`). Each error refuses the task: the path is not inside the repository (an
/// absolute path, `..`, or a link that leads out), the file is missing, it is not on origin/main or is different from the
/// one there (only a reviewed form counts), it does not parse, `check()` finds a fault, the strategy is not the one of the
/// task, the code was dirty, there is no hypothesis, or the verdict is not `pass`. `Ok` gives the form of origin/main.
pub fn check_task_report(repo: &Path, t: &OrderTask, rel: &str, read: &dyn Fn(&Path) -> Result<String, String>, main: MainText) -> Result<ReportForm, String> {
    use std::path::Component;
    let path = Path::new(rel);
    if rel.trim().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err("the path must be a file inside the repository: no empty path, no absolute path, no '..'".into());
    }
    let root = repo.canonicalize().map_err(|e| format!("the repository folder is not readable: {e}"))?;
    let full = repo.join(path).canonicalize().map_err(|e| format!("the file is missing or not readable: {e}"))?;
    if !full.starts_with(&root) {
        return Err("a link leads outside the repository".into());
    }
    if !full.is_file() {
        return Err("it is not a file".into());
    }
    // Git needs the path with '/' and with no './'.
    let git_path: Vec<String> = path.components().filter(|c| matches!(c, Component::Normal(_))).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let reviewed = main(&git_path.join("/"))?.replace("\r\n", "\n");
    if read(&full)?.replace("\r\n", "\n") != reviewed {
        return Err("the file of this checkout is different from the one on origin/main".into());
    }
    let form = ReportForm::parse(&reviewed)?;
    let mut no = form.check();
    if form.strategy != report_strategy(t) {
        no.push(format!("the report is of the strategy '{}', the task needs a report of '{}'", form.strategy, report_strategy(t)));
    }
    if form.code.dirty {
        no.push("code.dirty is true: the run used code with a change that was not committed".into());
    }
    if form.hypothesis.as_deref().is_none_or(|h| h.trim().is_empty()) {
        no.push("the report names no hypothesis".into());
    }
    if form.verdict.result != VerdictResult::Pass {
        no.push(format!("the verdict is not pass: {} ({})", if form.verdict.result == VerdictResult::Fail { "fail" } else { "none" }, form.verdict.reason));
    }
    if no.is_empty() {
        Ok(form)
    } else {
        Err(no.join("; "))
    }
}

/// The checks at `--send`, before any key is read: the envelope parses, its limits equal the constants, and the named task (if any) is admitted.
/// `read` reads a file under the repo. The close commands use this check: it does not read the report form, because a bad
/// report must never stop a close. A run that can open a position uses `admit_open`.
pub fn admit_send(repo: &Path, task_name: Option<&str>, today: &str, read: &dyn Fn(&Path) -> Result<String, String>) -> Result<(), String> {
    let env = parse_envelope(&read(&repo.join(ENVELOPE_FILE))?)?;
    check_envelope_constants(&env)?;
    if let Some(name) = task_name {
        let tasks = parse_order_tasks(&read(&repo.join(ORDER_TASKS_FILE))?)?;
        let t = tasks.iter().find(|t| t.name == name).ok_or_else(|| format!("--order-task {name}: no such task in {ORDER_TASKS_FILE}"))?;
        admit(t, &env, today)?;
    }
    Ok(())
}

/// `admit_send`, and the report form of the task when it names one: the check of each run that can open a position. `main` is
/// called only for a task that names a form.
pub fn admit_open(repo: &Path, task_name: Option<&str>, today: &str, read: &dyn Fn(&Path) -> Result<String, String>, main: MainText) -> Result<(), String> {
    admit_send(repo, task_name, today, read)?;
    let Some(name) = task_name else { return Ok(()) };
    let tasks = parse_order_tasks(&read(&repo.join(ORDER_TASKS_FILE))?)?;
    let t = tasks.iter().find(|t| t.name == name).ok_or_else(|| format!("--order-task {name}: no such task in {ORDER_TASKS_FILE}"))?;
    if let Some(rel) = &t.report {
        check_task_report(repo, t, rel, read, main).map_err(|e| format!("task {0} is NOT admitted: report {rel}: {e}. A held position is not managed by this task: use fa algo close --order-task {0}", t.name))?;
    }
    Ok(())
}

/// `fa algo admit <file>`: one line for each task of the file, and one `report:` line for a task that names a report form.
/// `Ok(true)` when all are admitted.
pub fn admit_report(repo: &Path, env_text: &str, tasks_text: &str, today: &str, main: MainText) -> Result<(Vec<String>, bool), String> {
    let env = parse_envelope(env_text)?;
    check_envelope_constants(&env)?;
    let tasks = parse_order_tasks(tasks_text)?;
    let mut lines = vec![format!("envelope version {} of {}: its limits equal the constants of the code", env.version, env.date)];
    let mut all = true;
    let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("the file is not readable: {e}"));
    for t in &tasks {
        let report = t.report.as_deref().map(|rel| (rel, check_task_report(repo, t, rel, &read, &mut *main)));
        match admit(t, &env, today) {
            Ok(()) if matches!(report, Some((_, Err(_)))) => {
                all = false;
                lines.push(format!("task {} is NOT admitted: its report is refused", t.name));
            }
            Ok(()) => lines.push(format!("task {} ({}, {} {}): admitted", t.name, t.instrument, t.symbol, t.broker)),
            Err(e) => {
                all = false;
                lines.push(e);
            }
        }
        if let Some((rel, result)) = report {
            let text = match result {
                Ok(f) => format!("ok, strategy {}, hypothesis {}, verdict pass ({})", f.strategy, f.hypothesis.as_deref().unwrap_or(""), f.verdict.reason),
                Err(e) => format!("REFUSED: {e}"),
            };
            // One line: a text from a file cannot start a second line.
            lines.push(format!("report: {rel} (task {}): {text}", t.name).replace(['\n', '\r'], " "));
        }
    }
    if tasks.is_empty() {
        // A file with no task admits nothing: the result is a refusal (exit 1), not a pass.
        all = false;
        lines.push("NOT ADMITTED: the file has no task".into());
    }
    Ok((lines, all))
}
