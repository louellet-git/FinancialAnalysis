use super::*;

// ---------------------------------------------------------------- the hook

pub(super) struct Tracked {
    pub(super) decision_id: Option<usize>,
    pub(super) client_order_id: String,
    /// The symbol of the order: the stock, or the option contract.
    pub(super) symbol: String,
    /// Shares for each unit of quantity: 1, or 100 for an option contract.
    pub(super) mult: i64,
    pub(super) side: Side,
    pub(super) qty: i64,
    pub(super) limit: f64,
    pub(super) bid: f64,
    pub(super) ask: f64,
    pub(super) decision_ms: i64,
    pub(super) request: Value,
    pub(super) broker_id: Option<String>,
    pub(super) broker: Option<Value>,
    pub(super) status: String,
    pub(super) filled_qty: i64,
    pub(super) filled_avg: f64,
    pub(super) refused: Vec<String>,
    pub(super) dry: bool,
    pub(super) sim: Option<Value>,
    pub(super) sent_ms: i64,
    pub(super) cancel_sent: bool,
    pub(super) written: bool,
    /// The comparison with the simulator fill is done (`paper_sync` written when they differ).
    pub(super) synced: bool,
    /// A working order (the program close of 6 e): no cancel after `ORDER_TTL_MS`; its limit follows the bid at most every `REPRICE_EVERY_MS`.
    pub(super) working: bool,
    pub(super) last_reprice_ms: i64,
    /// The deterministic client id of the first program close of a day (control 6 e, two processes): see `fixed_close_id`. Taken by `submit`.
    pub(super) fixed_id: Option<String>,
}

impl Tracked {
    pub(super) fn open(&self) -> bool {
        !self.dry && self.refused.is_empty() && self.broker_id.is_some() && !is_terminal(&self.status)
    }
    pub(super) fn done(&self) -> bool {
        self.dry || !self.refused.is_empty() || is_terminal(&self.status) || self.broker_id.is_none()
    }
}

/// The contract of one option decision, with the indicative quote that the checks used.
pub(super) struct Chosen {
    pub(super) symbol: String,
    pub(super) expiry: String,
    pub(super) strike: f64,
    pub(super) bid: f64,
    pub(super) ask: f64,
    pub(super) limit: f64,
    pub(super) oi: f64,
    pub(super) oi_source: &'static str,
    pub(super) days: i32,
    pub(super) age_secs: i64,
    /// The strikes tried before this one and why each failed (the debit cap of 6 b, the quote tests of 6 c), nearest first;
    /// journaled with the chosen contract (Quality, 2026-12-02: the JOURNAL shows the candidates tried and the one chosen).
    pub(super) tried: Vec<String>,
}

pub struct PaperHook {
    pub(super) tr: Option<Box<dyn Transport>>,
    secrets: Vec<String>,
    pub(super) symbol: String,
    pub(super) strategy: String,
    pub(super) stop_file: PathBuf,
    journal: Box<dyn Write>,
    pub(super) seen_ids: HashSet<String>,
    pub(super) counter: usize,
    pub(super) sent_ms: VecDeque<i64>,
    pub(super) orders_today: usize,
    pub(super) budget: Budget,
    pub(super) facts: Facts,
    pub(super) tracked: Vec<Tracked>,
    pub(super) now_ms: i64,
    pub(super) api_errors: usize,
    pub(super) stopped: bool,
    /// The scope of a stop that holds for the day (the sleeve, or `account`): `stop` writes its marker (control 4, item 2).
    pub(super) stop_scope: Option<String>,
    /// True after `start` completed. Before that the hook cancels nothing: the open orders may be the person's own.
    pub(super) started: bool,
    pub(super) failed: Option<String>,
    pub(super) broker_pos: i64,
    /// This sleeve's ledger at the start outside `broker_pos` (`BrokerState::own_rest`). `None`: the ledger is not read.
    pub(super) own_rest: Option<Vec<(String, i64)>>,
    pub(super) cash_flow: f64,
    pub(super) last_mid: f64,
    pub(super) day_loss_limit: f64,
    pub(super) last_poll_ms: i64,
    /// A second kill file: the committed `trading/algo/KILL` of the repo checkout (a cloud order task).
    pub(super) kill_file: Option<PathBuf>,
    /// The client ids that this process knows at the broker today: those at the start and those that it sent.
    pub(super) known_ids: HashSet<String>,
    /// The position that the run continues at its start (`qty`, entry price): the engine starts with it. `None`: the run starts flat.
    pub(super) start_position: Option<(i64, f64)>,
    pub paper_check: String,
    /// Step A: `Stock`. Step B: `Option` (a long SPY call), with `opt`.
    pub(super) instrument: Instrument,
    pub(super) opt: Option<OptRun>,
    /// The sleeve in the client id (`fa-<date>-<sleeve>-<strategy>-<tag>-NNNN`). `None`: the old id of step A.
    sleeve: Option<String>,
    /// The fills of the journal: `client id -> (option order, cash, filled quantity, average price)`.
    /// Stock orders and option orders are not mixed (a sleeve has its own journal, but an old shared file can hold both).
    pub(super) prior_cash: std::collections::BTreeMap<String, (bool, f64, f64, f64)>,
    /// The last day of the order task (`YYYY-MM-DD`). Step B refuses an entry whose expiry is after it. `None`: not known (a real entry is refused).
    pub(super) task_end: Option<String>,
    /// The clock of the option reads, UTC seconds. A test gives its own.
    pub(super) clock: Box<dyn Fn() -> i64>,
    /// The close of today from the market calendar (seconds after New York midnight): 16:00, or earlier on an early-close day. `None` before the start
    /// and in a dry run (the full session is assumed).
    pub(super) day_close: Option<i64>,
    /// The task asks the program to close our position between the no-new time and the latest time.
    pub(super) flat_at_close: bool,
    pub(super) last_flat_try_ms: i64,
    /// The differences with the simulator that the engine has not taken yet.
    pub(super) syncs: Vec<super::engine::BrokerSync>,
    /// The sleeve P&L of the whole history is `day_pnl() + sleeve_pnl_offset` (the cash flows of the earlier days and the carried position).
    pub(super) sleeve_pnl_offset: f64,
    /// The peak of the sleeve P&L (0 at least, the local file, and each loop).
    pub(super) sleeve_pnl_peak: f64,
    /// The sleeve stop: a fall of this many USD from the peak of the sleeve P&L (10% of the sleeve capital). Infinite before the start.
    pub(super) sleeve_stop_usd: f64,
    /// The last read of the account for the account daily loss stop (ms).
    pub(super) last_account_read_ms: i64,
    /// The sum of the capital shares of the sleeves that run (`Running::pct`): the base of the account limits. `None`: a start refuses.
    pub(super) running_pct: Option<f64>,
    /// ONE basis of the sleeve stops (S3 gate): the start capital of the first-fill day, the value at the previous close, and the numbers of the start.
    pub(super) start_capital: f64,
    pub(super) prev_close_value: f64,
    pub(super) stop_numbers: Option<StopNumbers>,
    /// The last try of the program close of 6 e (ms).
    pub(super) last_expiry_close_try_ms: i64,
    /// The adjustments of `trading/algo/adjustments.toml` (read from origin/main by the caller).
    pub(super) adjustments: Vec<Adjustment>,
    /// The daily closes for the peak of the sleeve P&L (rebuilt at each start from the broker history).
    pub(super) closes: Option<DailyCloses>,
    /// `fa algo close`: a close by a person (one sell of the sleeve's own position).
    pub(super) close: Option<CloseRun>,
    /// The local file of the peak of the sleeve P&L (set at the start; written at the start, when the peak rises, and at the finish).
    pub(super) sleeve_peak_file: Option<PathBuf>,
    pub(super) peak_written: f64,
    /// `fa algo run --close-only`: this run only sells the held call to close (control 6 e). `submit` refuses every order that is not a sell of an
    /// option contract, so it can never open or add.
    pub(super) close_only: bool,
    /// True while the program close of 6 e is sending its order: a sell of the same sleeve that another process made is then a wait, not a stop.
    pub(super) closing_by_program: bool,
}

/// The state of `fa algo close`.
pub(super) struct CloseRun {
    /// The close may run while a kill file exists (`--after-kill`; the journal records it).
    pub(super) after_kill: bool,
    /// A dry run: the reads and the checks, no order request.
    pub(super) dry: bool,
    /// The order of this close is the one closing order above the cap of the day.
    pub(super) cap: bool,
    /// The broker has a closing order above the cap of today for this sleeve already: a second one is refused.
    pub(super) cap_used: bool,
    /// The option sleeve: the notices of the last 7 days (named in the journal line of the order), and the shares of the underlying in its ledger
    /// (from an exercise), which the close sells when the sleeve holds no call.
    pub(super) notices: Vec<String>,
    pub(super) shares: i64,
}

/// The end of a close-only run (`fa algo run --close-only`).
#[derive(Debug, Clone, PartialEq)]
pub enum CloseOnlyEnd {
    /// The sleeve holds no option: the run ends at once (exit 0, no request for an order).
    NoOption(String),
    /// The sleeve holds a call and its close window is not open yet (exit 0).
    NotDue(String),
    Filled(String),
    NotFilled(String),
    Refused(String),
}

impl CloseOnlyEnd {
    /// The last line of the run.
    pub fn line(&self) -> String {
        match self {
            CloseOnlyEnd::NoOption(t) | CloseOnlyEnd::NotDue(t) => t.clone(),
            CloseOnlyEnd::Filled(t) => format!("CLOSE FILLED: {t}"),
            CloseOnlyEnd::NotFilled(t) => format!("CLOSE NOT FILLED: {t}"),
            CloseOnlyEnd::Refused(t) => format!("CLOSE REFUSED: {t}"),
        }
    }

    /// The exit code: 0 for nothing to do and for a fill; 1 for a close that did not fill or was refused.
    pub fn code(&self) -> i32 {
        match self {
            CloseOnlyEnd::NoOption(_) | CloseOnlyEnd::NotDue(_) | CloseOnlyEnd::Filled(_) => 0,
            CloseOnlyEnd::NotFilled(_) | CloseOnlyEnd::Refused(_) => 1,
        }
    }
}

/// A refusal of a client id that the broker already knows (HTTP 422 or 409).
pub(super) fn is_duplicate_refusal(e: &str) -> bool {
    e.starts_with("HTTP 422") || e.starts_with("HTTP 409")
}

/// The limit of a working order (the program close of 6 e) follows the bid at most this often (ms).
pub const REPRICE_EVERY_MS: i64 = 300_000;

/// The default source of the daily closes: none (a start whose sleeve has fills then refuses: the peak cannot be rebuilt). The tests have one that
/// gives no close (the last fill price values a position).
#[cfg(not(test))]
fn default_closes() -> Option<DailyCloses> {
    None
}

#[cfg(test)]
fn default_closes() -> Option<DailyCloses> {
    Some(Box::new(|_: &[String], _: &str, _: &str| Ok(vec![])))
}

/// The state of a step B run.
pub(super) struct OptRun {
    pub(super) feed: Box<dyn OptionFeed>,
    /// The contract that the run holds or chose last: symbol and expiry.
    pub(super) contract: Option<(String, String)>,
    /// The bid of the held contract at the last loop, zero with no bid (control 6 e: the mark of the daily stop).
    pub(super) mark: f64,
    pub(super) last_position_read_ms: i64,
    pub(super) last_notice_read_ms: i64,
    pub(super) previewed: bool,
    /// The market calendar of the paper host (`GET /v2/calendar`): holidays and early closes.
    pub(super) calendar: Option<option::MarketCalendar>,
    /// The time (ms) of the last failed read of the calendar: it is not asked again for 5 minutes.
    pub(super) calendar_failed_ms: Option<i64>,
    /// Failed reads of the option feed in a row (counted with the API errors: `MAX_API_ERRORS` end the run).
    pub(super) feed_errors: usize,
}

/// Step B reads the account positions and the exercise notices at these intervals (ms), inside the request budget.
pub const OPTION_POSITION_EVERY_MS: i64 = 10_000;

pub const OPTION_NOTICE_EVERY_MS: i64 = 300_000;

impl PaperHook {
    /// `prior` is the text of the order journal of the day (a restart): its ids are never sent again, and its orders count.
    pub fn new(mode: Mode, symbol: &str, strategy: &str, stop_file: PathBuf, journal: Box<dyn Write>, prior: &str, budget: usize) -> PaperHook {
        let (tr, secrets) = match mode {
            Mode::DryRun => (None, vec![]),
            Mode::Send(t, s) => (Some(t), s),
        };
        let (mut seen, mut counter, mut today, mut sent) = (HashSet::new(), 0usize, 0usize, VecDeque::new());
        for l in prior.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
            if let Some(id) = v["client_order_id"].as_str() {
                seen.insert(id.to_string());
            }
            if v["kind"] == "paper_intent" {
                counter += 1;
                if v["dry_run"] == false {
                    today += 1;
                    if let Some(t) = v["t_ms"].as_i64() {
                        sent.push_back(t);
                    }
                }
            }
            // A cancel counts as an order (control 6): each cancel line of a real run is one.
            if v["kind"] == "paper_cancel" && v["dry_run"] != true {
                today += 1;
                if let Some(t) = v["t_ms"].as_i64() {
                    sent.push_back(t);
                }
            }
        }
        // A restart keeps the P&L of the day: the fills of the journal are the first cash flow. An option contract is 100 shares.
        let mut prior_cash: std::collections::BTreeMap<String, (bool, f64, f64, f64)> = std::collections::BTreeMap::new();
        for l in prior.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(v) = serde_json::from_str::<Value>(l) else { continue };
            if v["kind"] == "paper_order" || v["kind"] == "paper_status" {
                let (Some(cid), Some(fq), Some(avg)) = (v["client_order_id"].as_str(), num(&v["broker"]["filled_qty"]), num(&v["broker"]["filled_avg_price"])) else { continue };
                let sign = if v["broker"]["side"] == "buy" { 1.0 } else { -1.0 };
                let symbol = v["broker"]["symbol"].as_str().unwrap_or("");
                prior_cash.insert(cid.to_string(), (option::parse_occ(symbol).is_some(), -sign * fq * avg * order_mult(symbol) as f64, fq, avg));
            }
        }
        let prior_cash_flow: f64 = prior_cash.values().filter(|x| !x.0).map(|x| x.1).sum();
        PaperHook {
            tr,
            secrets,
            symbol: symbol.to_string(),
            strategy: strategy.to_string(),
            stop_file,
            journal,
            seen_ids: seen,
            counter,
            sent_ms: sent,
            orders_today: today,
            budget: Budget::new(budget),
            facts: Facts::default(),
            tracked: vec![],
            now_ms: 0,
            api_errors: 0,
            stopped: false,
            stop_scope: None,
            started: false,
            failed: None,
            broker_pos: 0,
            own_rest: None,
            cash_flow: prior_cash_flow,
            last_mid: 0.0,
            day_loss_limit: f64::INFINITY,
            last_poll_ms: 0,
            kill_file: None,
            known_ids: HashSet::new(),
            start_position: None,
            paper_check: "not checked (dry run)".into(),
            instrument: Instrument::Stock,
            opt: None,
            sleeve: None,
            prior_cash,
            task_end: None,
            clock: Box::new(crate::market::alpaca::now_utc),
            day_close: None,
            flat_at_close: false,
            last_flat_try_ms: 0,
            syncs: vec![],
            sleeve_pnl_offset: 0.0,
            sleeve_pnl_peak: 0.0,
            sleeve_stop_usd: f64::INFINITY,
            last_account_read_ms: 0,
            running_pct: default_running_pct(),
            start_capital: 0.0,
            prev_close_value: 0.0,
            stop_numbers: None,
            last_expiry_close_try_ms: 0,
            adjustments: vec![],
            closes: default_closes(),
            close: None,
            sleeve_peak_file: None,
            peak_written: f64::NEG_INFINITY,
            close_only: false,
            closing_by_program: false,
        }
    }

    /// The sleeves that run today (`running_sleeves`): the base of the account limits.
    pub fn with_running(mut self, r: &Running) -> Self {
        self.running_pct = Some(r.pct());
        self
    }

    /// The adjustments of the ledger (read from origin/main by the caller).
    pub fn with_adjustments(mut self, a: Vec<Adjustment>) -> Self {
        self.adjustments = a;
        self
    }

    /// The source of the daily closes (the data host) for the peak of the sleeve P&L.
    pub fn with_closes(mut self, c: DailyCloses) -> Self {
        self.closes = Some(c);
        self
    }

    /// No source of the daily closes (the production default of `PaperHook::new`): a start whose sleeve has fills refuses.
    pub fn with_no_closes(mut self) -> Self {
        self.closes = None;
        self
    }

    /// `fa algo close`: this hook makes one sell of the sleeve's own position. `after_kill`: it may run while a kill file exists. `dry`: it reads and
    /// checks, and sends no order.
    pub fn with_close(mut self, after_kill: bool, dry: bool) -> Self {
        self.close = Some(CloseRun { after_kill, dry, cap: false, cap_used: false, notices: vec![], shares: 0 });
        self
    }

    /// `fa algo run --close-only`: a run that only sells the held call to close, inside the close window of control 6 e. It never sends an order that
    /// opens or adds (`submit` refuses it), and it needs the option feed (`with_options`).
    pub fn with_close_only(mut self) -> Self {
        self.close_only = true;
        self
    }

    /// The task closes our position at the end of the session (`flat_at_close`).
    pub fn with_flat_at_close(mut self, on: bool) -> Self {
        self.flat_at_close = on;
        self
    }

    /// The window of today: the times move with the close of an early-close day.
    pub(super) fn window(&self) -> Window {
        window_for(self.day_close.unwrap_or(16 * 3600))
    }

    /// The last day of the order task: step B refuses an entry whose expiry is after it.
    pub fn with_task_end(mut self, end: Option<String>) -> Self {
        self.task_end = end;
        self
    }

    /// A clock for the option reads (UTC seconds). The real one is the system clock.
    #[cfg(test)]
    pub(super) fn with_clock(mut self, clock: Box<dyn Fn() -> i64>) -> Self {
        self.clock = clock;
        self
    }

    /// The capital share of the sleeve (percent of the account).
    pub(super) fn sleeve_share(&self) -> f64 {
        self.sleeve.as_deref().and_then(sleeve_share_pct).unwrap_or(if self.is_option() { SLEEVE_OPTION_SHARE_PCT } else { SLEEVE_STOCK_SHARE_PCT })
    }

    /// The stop numbers of the start (`sleeve_stop_numbers`).
    pub fn stop_numbers(&self) -> Option<&StopNumbers> {
        self.stop_numbers.as_ref()
    }

    /// The capital of every percent limit: the capital share of the sleeve times the account equity.
    pub(super) fn sleeve_capital(&self, equity: f64) -> f64 {
        let share = self.sleeve.as_deref().and_then(sleeve_share_pct).unwrap_or(if self.is_option() { SLEEVE_OPTION_SHARE_PCT } else { SLEEVE_STOCK_SHARE_PCT });
        equity * share / 100.0
    }

    /// The sleeve of the run: it is part of each client order id.
    pub fn with_sleeve(mut self, sleeve: &str) -> Self {
        self.sleeve = Some(sleeve.to_string());
        self
    }

    /// The client id prefix of today for this run: `fa-<date>-[<sleeve>-]<strategy>-<tag>-`.
    /// The sleeve of this run: the one set by `with_sleeve`, else the sleeve of the instrument.
    pub(super) fn sleeve_name(&self) -> String {
        self.sleeve.clone().unwrap_or_else(|| sleeve_for(self.instrument).to_string())
    }

    /// The sleeve P&L of the whole history now (USD).
    pub fn sleeve_pnl(&self) -> f64 {
        self.day_pnl() + self.sleeve_pnl_offset
    }

    pub(super) fn id_prefix(&self, date: &str) -> String {
        if let Some(c) = &self.close {
            return format!("fa-{date}-{}-{}-{}-", self.sleeve_name(), if c.cap { CLOSE_CAP_ID } else { CLOSE_ID }, self.tag());
        }
        match &self.sleeve {
            Some(sl) => format!("fa-{date}-{sl}-{}-{}-", self.strategy, self.tag()),
            None => format!("fa-{date}-{}-{}-", self.strategy, self.tag()),
        }
    }

    /// Step B: orders are one long call of the underlying. `feed` reads the option data. Everything else (controls 1 to 5, 7, 8) is the same.
    pub fn with_options(mut self, feed: Box<dyn OptionFeed>) -> Self {
        self.instrument = Instrument::Option;
        self.opt = Some(OptRun { feed, contract: None, mark: 0.0, last_position_read_ms: 0, last_notice_read_ms: 0, previewed: false, calendar: None, calendar_failed_ms: None, feed_errors: 0 });
        self.cash_flow = self.prior_cash.values().filter(|x| x.0).map(|x| x.1).sum();
        self
    }

    pub(super) fn is_option(&self) -> bool {
        self.instrument == Instrument::Option
    }

    /// The symbol part of our client ids.
    pub(super) fn tag(&self) -> String {
        if self.is_option() {
            option_tag(&self.symbol)
        } else {
            self.symbol.clone()
        }
    }

    pub(super) fn mult(&self) -> i64 {
        if self.is_option() {
            option::MULTIPLIER
        } else {
            1
        }
    }

    pub fn is_send(&self) -> bool {
        self.tr.is_some()
    }

    /// A second kill file that refuses each new order (the engine stops at it too).
    pub fn with_kill_file(mut self, path: PathBuf) -> Self {
        self.kill_file = Some(path);
        self
    }

    /// The position that this run continues (`qty`, entry price), when the account held a position of ours at the start.
    pub fn start_position(&self) -> Option<(i64, f64)> {
        self.start_position
    }

    pub(super) fn kill_present(&self) -> bool {
        super::marker_present(&self.stop_file) || self.kill_file.as_ref().is_some_and(|k| super::marker_present(k))
    }

    /// The daily loss limit in USD (2% of the capital). Infinite before `start` and in a dry run.
    pub fn day_loss_limit(&self) -> f64 {
        self.day_loss_limit
    }

    pub(super) fn clean(&self, text: &str) -> String {
        let refs: Vec<&str> = self.secrets.iter().map(String::as_str).collect();
        scrub_all(&strip_account_numbers(&text.chars().take(300).collect::<String>()), &refs)
    }

    /// Append one line to the order journal, with the time. A failure is an error: the caller refuses to send.
    pub(super) fn log(&mut self, mut v: Value) -> Result<(), String> {
        if let Some(m) = v.as_object_mut() {
            m.insert("t_ms".into(), json!(self.now_ms));
        }
        writeln!(self.journal, "{v}").and_then(|_| self.journal.flush()).map_err(|e| format!("order journal: {e}"))
    }

    pub(super) fn log_soft(&mut self, v: Value) {
        if let Err(e) = self.log(v) {
            self.failed.get_or_insert(e);
        }
    }

    /// One call to the paper API. The budget and the error count are here.
    pub(super) fn call(&mut self, method: Method, path: &str, body: Option<&str>) -> Result<Value, String> {
        self.call_with(method, path, body, true, true)
    }

    /// A read of an order by its client id after a failed send: it uses the budget, but it does not count as a second API error.
    pub(super) fn call_lookup(&mut self, method: Method, path: &str, body: Option<&str>) -> Result<Value, String> {
        self.call_with(method, path, body, true, false)
    }

    /// A call at a stop: a cancel must not wait for the request budget, and it does not count in the error count.
    pub(super) fn call_critical(&mut self, method: Method, path: &str, body: Option<&str>) -> Result<Value, String> {
        self.call_with(method, path, body, false, false)
    }
}

impl Tracked {
    pub(super) fn side_text(&self) -> String {
        format!("{:?}", self.side).to_lowercase()
    }
    pub(super) fn blank() -> Tracked {
        Tracked { decision_id: None, client_order_id: String::new(), symbol: String::new(), mult: 1, side: Side::Buy, qty: 0, limit: 0.0, bid: 0.0, ask: 0.0, decision_ms: 0, request: Value::Null, broker_id: None, broker: None, status: String::new(), filled_qty: 0, filled_avg: 0.0, refused: vec![], dry: false, sim: None, sent_ms: 0, cancel_sent: false, written: true, synced: false, working: false, last_reprice_ms: 0, fixed_id: None }
    }
}

impl OrderHook for PaperHook {
    fn poll(&mut self, input: &Input) {
        self.now_ms = input.read_ms;
        self.last_mid = input.mid();
        self.poll_orders();
        self.check_syncs();
        if self.is_option() {
            self.option_poll(input);
        }
        self.flat_at_close_step(input);
        self.stop_checks();
    }

    fn decision(&mut self, ctx: &DecisionCtx) {
        self.now_ms = ctx.input.read_ms;
        if self.is_option() {
            self.decision_option(ctx);
            return;
        }
        let (bid, ask) = (ctx.input.bid, ctx.input.ask);
        // A limit order at the touch: a buy at the ask, a sell at the bid (the NBBO is at least as good as the IEX quote: its ask is not above the IEX ask, its bid is not below the IEX bid, so a limit at the IEX touch is marketable).
        let touch = if ctx.side == Side::Buy { ask } else { bid };
        let limit = match (ctx.limit, ctx.side) {
            (Some(l), Side::Buy) => touch.min(l),
            (Some(l), Side::Sell) => touch.max(l),
            (None, _) => touch,
        };
        let t = Tracked {
            decision_id: Some(ctx.id),
            side: ctx.side,
            qty: ctx.qty.min(LIMITS.max_qty).max(0),
            limit: cents(limit),
            bid,
            ask,
            decision_ms: ctx.input.read_ms,
            written: false,
            symbol: self.symbol.clone(),
            ..Tracked::blank()
        };
        if ctx.qty > LIMITS.max_qty {
            self.log_soft(json!({"kind": "paper_note", "decision_id": ctx.id, "note": format!("the size {} is cut to {} share (step A)", ctx.qty, LIMITS.max_qty)}));
        }
        self.submit(t);
    }

    fn sim_result(&mut self, id: usize, record: &Value) {
        if let Some(t) = self.tracked.iter_mut().find(|t| t.decision_id == Some(id)) {
            t.sim = Some(record.clone());
        }
        self.check_syncs();
        self.write_pairs(false);
    }

    /// Control 4: cancel all open orders, KEEP the position, write the log line, send no new order. A person closes a position.
    /// The simulator closes its own position for its P&L (`sim` is that record); the broker position is not touched.
    fn stop(&mut self, why: Stop, input: &Input, sim: Option<&Value>) {
        self.now_ms = input.read_ms;
        self.stopped = true;
        if self.tr.is_none() {
            println!("  DRY RUN stop ({}): would cancel the open orders, keep the position ({} shares), send no new order", why.label(), self.broker_pos);
            self.log_soft(json!({"kind": "paper_stop", "reason": why.label(), "dry_run": true, "position_kept_qty": self.broker_pos, "simulator_close": sim}));
            self.write_pairs(true);
            return;
        }
        println!("  STOP ({}): cancel all open orders, keep the position, send no new order", why.label());
        let cancelled = self.cancel_all(why.label());
        if let Some(scope) = self.stop_scope.clone() {
            self.record_stop(&scope);
        }
        for i in 0..self.tracked.len() {
            if self.tracked[i].open() {
                if let Some(bid) = self.tracked[i].broker_id.clone() {
                    if let Ok(v) = self.call_critical(Method::Get, &format!("/v2/orders/{bid}"), None) {
                        self.update_from(i, &v);
                    }
                }
            }
        }
        // The position that is kept: quantity and average entry price (no account number).
        let kept = self.call_critical(Method::Get, "/v2/positions", None).and_then(|v| {
            if self.is_option() {
                parse_option_positions(&v).map(|ps| (ps.iter().map(|p| p.qty).sum::<i64>(), ps.first().and_then(|p| p.avg_entry)))
            } else {
                parse_positions(&v, &self.symbol).map(|(q, _)| (q, avg_entry(&v, &self.symbol)))
            }
        });
        match kept {
            Ok((total, avg)) => {
                // The position that this sleeve keeps is its own (its ledger: the start position and the fills of this run), never the broker total
                // of all sleeves (G5).
                let q = self.broker_pos;
                self.log_soft(json!({"kind": "paper_stop", "reason": why.label(), "dry_run": false, "cancelled": cancelled, "position_kept_qty": q, "broker_total_qty": total, "position_kept_avg_entry_price": avg, "simulator_close": sim}));
                if q != 0 {
                    println!("  position kept: {q} {} of {} (average entry {}); a person closes it", if self.is_option() { "contract(s)" } else { "shares" }, self.opt.as_ref().and_then(|o| o.contract.as_ref()).map_or(self.symbol.as_str(), |c| c.0.as_str()), avg.map(|a| format!("{a:.2}")).unwrap_or_else(|| "not known".into()));
                } else {
                    println!("  position kept: 0 shares");
                }
            }
            Err(e) => {
                self.log_soft(json!({"kind": "paper_stop", "reason": why.label(), "dry_run": false, "cancelled": cancelled, "position_kept_qty": Value::Null, "error": e, "simulator_close": sim}));
                println!("  WARNING: the position at the broker is not known: check the paper account by hand");
            }
        }
        self.write_pairs(true);
    }

    fn stop_request(&self) -> Option<String> {
        self.failed.clone()
    }

    fn take_syncs(&mut self) -> Vec<super::engine::BrokerSync> {
        std::mem::take(&mut self.syncs)
    }

    fn finish(&mut self) {
        self.write_pairs(true);
        if self.tr.is_some() && self.started && self.close.is_none() {
            self.sleeve_pnl_peak = self.sleeve_pnl_peak.max(self.sleeve_pnl());
            self.write_peak();
        }
        if self.tr.is_some() {
            println!("  position kept: {} shares; a person closes it (the engine and the broker close nothing)", self.broker_pos);
        }
        let n = self.tracked.iter().filter(|t| !t.dry && t.refused.is_empty()).count();
        self.log_soft(json!({"kind": "paper_end", "orders_sent": n, "orders_today": self.orders_today, "trading_requests_api_errors_in_a_row": self.api_errors, "broker_pos": self.broker_pos, "broker_day_pnl": self.day_pnl()}));
    }
}

impl Drop for PaperHook {
    /// An exit with no stop (an error path, a panic that unwinds) still cancels the open orders. The position is kept.
    fn drop(&mut self) {
        if self.tr.is_some() && !self.stopped && self.started {
            self.stopped = true;
            let n = self.cancel_all("abnormal exit");
            self.log_soft(json!({"kind": "paper_stop", "reason": "abnormal exit", "dry_run": false, "cancelled": n}));
            let _ = writeln!(std::io::stderr(), "  abnormal exit: {n} open order(s) cancelled; the position is kept; a person checks the paper account");
        }
    }
}

/// The path of the order journal of a sleeve: one file for each sleeve, so that the fills of a sleeve never enter the cash flow of another. It is
/// under `data/processed/algo/`, which git ignores.
pub fn journal_path(algo_dir: &Path, date: &str, strategy: &str, sleeve: &str) -> PathBuf {
    algo_dir.join(date).join(format!("{strategy}-{sleeve}-orders.jsonl"))
}

/// The journals of one day that the report reads: the old file of step A (before the files of the sleeves) and the file of each sleeve of the code.
pub fn journal_paths(algo_dir: &Path, date: &str, strategy: &str) -> Vec<PathBuf> {
    let mut v = vec![algo_dir.join(date).join(format!("{strategy}-orders.jsonl"))];
    v.extend([SLEEVE_STOCK, SLEEVE_OPTION].iter().map(|s| journal_path(algo_dir, date, strategy, s)));
    v
}

/// The end date of the order task of a run: the task of the given name, else the first task of the sleeve.
pub fn task_end_for(tasks: &[OrderTask], name: Option<&str>, sleeve: &str) -> Option<String> {
    task_for(tasks, name, sleeve).map(|t| t.end.clone())
}

/// The task of a run: the one of the given name, else the first task of the sleeve.
pub fn task_for<'a>(tasks: &'a [OrderTask], name: Option<&str>, sleeve: &str) -> Option<&'a OrderTask> {
    tasks.iter().find(|t| name.map_or(t.sleeve == sleeve, |n| t.name == n))
}

pub fn peak_path(algo_dir: &Path) -> PathBuf {
    algo_dir.join("paper-sleeve-peak.json")
}

/// The reply to an order call must be the order that we asked for: id, client id, symbol, side, quantity, type, day and limit price.
pub(super) fn verify_order(t: &Tracked, v: &Value) -> Result<(), String> {
    let symbol = t.symbol.as_str();
    let bad = |name: &str| Err(format!("the broker reply does not match the request: {name}"));
    if v["id"].as_str().is_none_or(str::is_empty) {
        return bad("id");
    }
    if v["client_order_id"].as_str() != Some(t.client_order_id.as_str()) {
        return bad("client_order_id");
    }
    if v["symbol"].as_str() != Some(symbol) {
        return bad("symbol");
    }
    if v["side"].as_str() != Some(t.side_text().as_str()) {
        return bad("side");
    }
    if num(&v["qty"]) != Some(t.qty as f64) {
        return bad("qty");
    }
    if v["type"].as_str() != Some("limit") || v["time_in_force"].as_str() != Some("day") {
        return bad("type or time_in_force");
    }
    if !num(&v["limit_price"]).is_some_and(|p| (p - t.limit).abs() < 1e-9) {
        return bad("limit_price");
    }
    if t.mult != 1 {
        // An option order: when the reply has these fields they must say an option and the intent of the side.
        if v["asset_class"].as_str().is_some_and(|a| a != "us_option") {
            return bad("asset_class");
        }
        let want = if t.side == Side::Buy { "buy_to_open" } else { "sell_to_close" };
        if v["position_intent"].as_str().is_some_and(|i| i != want) {
            return bad("position_intent");
        }
    }
    Ok(())
}
