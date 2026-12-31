//! S3 phase 2: the run of the strategy `targets` of the sleeve dcf-stocks (control 6 g). One process for the sleeve: the names of the latest valid
//! targets file (read from origin/main by the caller), one quote read a poll in turn, orders only on an order day and inside its cap, sells first,
//! one order a name a day, limit day orders (a sell at least the bid, a buy at most the ask), a fractional quantity for a fractionable name, else
//! whole shares. The G5 checks stay: the ledger in units and the reconcile with the broker at the start, the sleeve's own cash and the account cash,
//! the account daily loss stop, the kill files, the order lock (the caller holds it). The orders go to the paper host only (`paper::paper_url`).

use super::paper::{self, Budget, Method, Transport, Window, UNITS_PER_SHARE};
use super::targets::{self, AssetFacts, CloseStep, SizeRule, Target};
use super::Side;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Write;
use std::path::PathBuf;

/// The quote checks of a name (control 6 and the brief of S3): a quote at most `source::STALE_SECS` old, not crossed, and a spread of at most 1% of
/// the mid. A name that fails is not traded that day (a journal line).
pub const MAX_SPREAD_SHARE: f64 = 0.01;
/// The id segment of the orders of the rule (`fa-<date>-dcf-stocks-targets-<TICKER>-NNNN`).
pub const RULE_ID: &str = "targets";
/// The requests of the minute budget that one buy needs (the account read, the positions read and the order). The quote reads leave them free (the account first, then
/// the quotes), and an order action waits while the budget has less.
const ORDER_REQUESTS: usize = 3;
/// A buy over the account gross limit waits for this many tries (one a poll, about a minute: the broker can show a sold position some seconds longer),
/// then it is refused for the day.
const ACCOUNT_GROSS_TRIES: usize = 12;

/// Is an error text the broker's reject of a fractional order (HTTP 403 or 422 that names a fraction)? It is a refusal of that order.
/// Is an error text the broker's reject of a fractional order (an HTTP 4xx whose reason names a fraction or the order type; 6 g amended)? Any
/// other reject stays a plain refusal.
pub fn is_fractional_reject(e: &str) -> bool {
    let low = e.to_lowercase();
    e.strip_prefix("HTTP 4").is_some_and(|r| r.len() >= 2 && r.as_bytes()[..2].iter().all(u8::is_ascii_digit)) && (low.contains("fraction") || low.contains("order type") || low.contains("order_type"))
}

struct TOrd {
    cid: String,
    id: String,
    ticker: String,
    sell: bool,
    units: i64,
    status: String,
    filled: i64,
    sent_ms: i64,
    cancel_sent: bool,
}

/// The default source of the daily closes: none in production (a sleeve with fills then refuses to start); the tests have one with no close.
#[cfg(not(test))]
fn default_closes() -> Option<paper::DailyCloses> {
    None
}
#[cfg(test)]
fn default_closes() -> Option<paper::DailyCloses> {
    Some(Box::new(|_: &[String], _: &str, _: &str| Ok(vec![])))
}

/// The read of the latest quote of a name: `(quote time ms, bid, ask)`.
pub type QuoteRead<'a> = &'a mut dyn FnMut(&str) -> Result<(i64, f64, f64), String>;

/// The run of the sleeve dcf-stocks.
pub struct TargetsRun {
    tr: Box<dyn Transport>,
    /// A dry run: the reads and the checks; the orders are written to the journal, never sent.
    send: bool,
    journal: Box<dyn Write>,
    budget: Budget,
    targets: Vec<Target>,
    tdate: String,
    today: String,
    /// The sleeve's own positions (its ledger), in units.
    pub held: BTreeMap<String, i64>,
    facts: BTreeMap<String, Option<AssetFacts>>,
    /// Names whose fractional order was rejected on an earlier order day of this file (the broker history and the journals): whole shares now.
    whole_names: BTreeSet<String>,
    /// Names with an order of the rule today (one order a name a day).
    done_today: BTreeSet<String>,
    alerted: BTreeSet<String>,
    /// The names whose buy waits for a sell with no usable quote (one journal line a name).
    wait_logged: BTreeSet<String>,
    /// The tries of a buy over the account gross limit (`ACCOUNT_GROSS_TRIES`).
    gross_tries: BTreeMap<String, usize>,
    pub orders_today: usize,
    pub cap: usize,
    pub order_day: Option<i32>,
    capital: f64,
    open: Vec<TOrd>,
    counter: usize,
    quotes: BTreeMap<String, (i64, f64, f64)>,
    /// The names whose quote was asked for at least once in this process.
    asked: BTreeSet<String>,
    /// The names whose last read gave no fresh two-sided quote (one-sided, old or not readable): the plan leaves them out until a good read.
    no_quote: BTreeSet<String>,
    turn: usize,
    now_ms: i64,
    window: Window,
    pub failed: Option<String>,
    api_errors: usize,
    kill: Vec<PathBuf>,
    /// The 6 g close of a fractional position after a rejected fractional limit sell: the steps still to send.
    pending_close: Vec<(String, CloseStep)>,
    sent_ms: VecDeque<i64>,
    /// The daily closes of the names of the sleeve (the peak of the sleeve value is rebuilt at each start). `None` with fills: no start.
    closes: Option<paper::DailyCloses>,
    /// ONE basis of the sleeve stops (`paper::sleeve_stop_numbers`): the start capital, the cash flows of the sleeve's fills, the value at the
    /// previous close, and the peak of its P&L.
    start_capital: f64,
    cash_all: f64,
    prev_close_value: f64,
    peak_pnl: f64,
    pub stop_numbers: Option<paper::StopNumbers>,
    /// The extra days 1 to 3 (6 g): the names of the order day that are not filled, with their side and remaining units (`paper::dcf_remaining`,
    /// rebuilt from the broker's orders of the order day).
    extra_plan: Option<BTreeMap<String, (Side, i64)>>,
    /// The cap of the day is set once the plan of the order day is known (the names whose target is not the held position).
    cap_set: bool,
    /// The sells of the rule of the day: name -> the units that the sleeve keeps after the sell. A name above it is not sold yet.
    sell_down_to: BTreeMap<String, i64>,
    /// (Gate cycle 2) The names that got an order of the rule on the order day of the targets file (sent, from the broker history or this
    /// firing). A target name off its target without one is never retried (6 g: no new sizing): an ALERT at the end of each order day.
    day0_ordered: BTreeSet<String>,
    cap_logged: bool,
    /// The names whose 6 g close is in progress (a part that does not close is an ALERT).
    close_parts: BTreeSet<String>,
    /// `fa algo close`: the names that a person closes, and `--after-kill`.
    person: Option<(Vec<String>, bool)>,
    done_today_close: BTreeSet<String>,
    closecap_used: bool,
    /// 6 g amended: a fractional order of this firing was rejected as fractional: whole shares for all the remaining names of the day.
    whole_today: bool,
    /// The one exception to one order a name a day: the name whose fractional order was rejected gets its whole-share order at once.
    fallback_names: BTreeSet<String>,
    /// The last fill price of each name (the start reads the history; the run its own fills).
    fill_prices: BTreeMap<String, f64>,
    last_account_ms: i64,
    /// The sum of the capital shares of the sleeves that run (`paper::Running::pct`): the base of the account daily loss stop. `None`: a start refuses.
    running_pct: Option<f64>,
    last_poll_ms: i64,
    stopped: bool,
    /// The scope of a stop that holds for the day (the sleeve, or `account`): `stop` writes its marker (control 4, item 2).
    pub stop_scope: Option<String>,
}

impl TargetsRun {
    pub fn new(tr: Box<dyn Transport>, send: bool, journal: Box<dyn Write>, budget: usize, targets: Vec<Target>, tdate: &str, kill: Vec<PathBuf>) -> TargetsRun {
        TargetsRun {
            tr,
            send,
            journal,
            budget: Budget::new(budget),
            targets,
            tdate: tdate.to_string(),
            today: String::new(),
            held: BTreeMap::new(),
            facts: BTreeMap::new(),
            whole_names: BTreeSet::new(),
            done_today: BTreeSet::new(),
            alerted: BTreeSet::new(),
            wait_logged: BTreeSet::new(),
            gross_tries: BTreeMap::new(),
            orders_today: 0,
            cap: 0,
            order_day: None,
            capital: 0.0,
            open: vec![],
            counter: 0,
            quotes: BTreeMap::new(),
            asked: BTreeSet::new(),
            no_quote: BTreeSet::new(),
            turn: 0,
            now_ms: 0,
            window: paper::window_for(16 * 3600),
            failed: None,
            api_errors: 0,
            kill,
            pending_close: vec![],
            sent_ms: VecDeque::new(),
            closes: default_closes(),
            start_capital: 0.0,
            cash_all: 0.0,
            prev_close_value: 0.0,
            peak_pnl: 0.0,
            stop_numbers: None,
            extra_plan: None,
            cap_set: false,
            sell_down_to: BTreeMap::new(),
            day0_ordered: BTreeSet::new(),
            cap_logged: false,
            close_parts: BTreeSet::new(),
            person: None,
            done_today_close: BTreeSet::new(),
            closecap_used: false,
            whole_today: false,
            fallback_names: BTreeSet::new(),
            fill_prices: BTreeMap::new(),
            last_account_ms: 0,
            running_pct: paper::default_running_pct(),
            last_poll_ms: 0,
            stopped: false,
            stop_scope: None,
        }
    }

    fn log(&mut self, mut v: Value) {
        if let Some(m) = v.as_object_mut() {
            m.insert("t_ms".into(), json!(self.now_ms));
            m.insert("sleeve".into(), json!(paper::SLEEVE_DCF));
        }
        if writeln!(self.journal, "{v}").and_then(|_| self.journal.flush()).is_err() {
            self.failed.get_or_insert("the order journal cannot be written".into());
        }
    }

    /// One request on the paper host inside the budget (a call at a stop is counted, never refused). 3 API errors in a row end the run.
    fn call(&mut self, method: Method, path: &str, body: Option<&str>, critical: bool) -> Result<Value, String> {
        if critical {
            self.budget.force(self.now_ms);
        } else if !self.budget.take(self.now_ms) {
            return Err("the request budget of the minute is used".into());
        }
        // Control 7: the intent of each call before it goes (the path without the query, no key, no account number), then its answer or error.
        let what = path.split('?').next().unwrap_or(path).to_string();
        self.log(json!({"kind": "targets_call_intent", "method": method.name(), "path": what}));
        let out = match self.tr.send(method, &paper::paper_url(path)?, body) {
            Err(e) => Err(format!("transport: {}", e.chars().take(200).collect::<String>())),
            Ok(r) if (200..300).contains(&r.status) => if r.body.trim().is_empty() { Ok(Value::Null) } else { serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string()) },
            Ok(r) => Err(format!("HTTP {}: {}", r.status, paper::strip_account_numbers(&r.body.chars().take(200).collect::<String>()))),
        };
        match &out {
            Ok(_) => self.log(json!({"kind": "targets_call", "method": method.name(), "path": what, "ok": true})),
            Err(e) => self.log(json!({"kind": "targets_call", "method": method.name(), "path": what, "ok": false, "error": e})),
        }
        let refusal = matches!(&out, Err(e) if is_fractional_reject(e) || paper::is_wash_refusal(e));
        if out.is_err() && !refusal && !critical {
            self.api_errors += 1;
            if self.api_errors >= paper::MAX_API_ERRORS {
                self.failed.get_or_insert(format!("{} API errors in a row", paper::MAX_API_ERRORS));
            }
        } else if out.is_ok() {
            self.api_errors = 0;
        }
        out
    }

    fn get(&mut self, path: &str) -> Result<Value, String> {
        self.call(Method::Get, path, None, false)
    }

    fn kill_present(&self) -> bool {
        self.kill.iter().any(|k| super::marker_present(k))
    }

    /// The start: the account check and the account daily loss stop, the calendar of today, the whole order history (the ledger in units, the
    /// broker events, the adjustments, the reconcile with the broker), the orders of today of the sleeve (the counter, the names done, the count
    /// for the cap), the fractional rejects of the earlier order days of this file (`prior_rejects`: the journals; and the broker history), the open
    /// orders (an open order of the sleeve refuses the start), and the asset flags of each name (`GET /v2/assets/{symbol}`; not readable: whole
    /// shares). Any failure refuses the start (fail closed).
    pub fn start(&mut self, now_ms: i64, adjustments: &[paper::Adjustment], prior_rejects: &BTreeSet<String>) -> Result<Vec<String>, String> {
        self.now_ms = now_ms;
        let now = now_ms.div_euclid(1000);
        self.today = crate::market::alpaca::ny_day(now).0;
        let today = self.today.clone();
        let acct = self.get("/v2/account").and_then(|v| paper::parse_paper_account(&v)).map_err(|e| format!("account check failed (paper: no): {e}. No order was sent"))?;
        let last = acct.last_equity.ok_or("the account has no readable equity of the day before (last_equity): no start")?;
        // Control 4 (item 2): a stop of this sleeve, or an account stop, earlier today (in any container) holds the sleeve for the day. The markers
        // not readable: no start. A close by a person may run after a stop.
        let marks = self.get("/v2/watchlists").and_then(|v| paper::parse_stop_markers(&v)).map_err(|e| format!("the stop markers are not readable ({e}): no start (control 4)"))?;
        if let Some(why) = paper::stop_mark_refusal(&marks, paper::SLEEVE_DCF, &today) {
            if self.person.is_none() {
                return Err(why);
            }
            self.log(json!({"kind": "targets_note", "note": format!("{why}: a close by a person may run")}));
        }
        if self.running_pct.is_none() && self.person.is_none() {
            return Err(paper::RUNNING_NOT_KNOWN.into());
        }
        if let Some(why) = self.running_pct.and_then(|pct| paper::account_loss_stop(&acct, pct)).filter(|_| self.person.is_none()) {
            self.record_stop(paper::ACCOUNT_SCOPE);
            return Err(why);
        }
        self.capital = last * paper::SLEEVE_DCF_SHARE_PCT / 100.0;
        let cal = self.get(&format!("/v2/calendar?start={today}&end={today}")).and_then(|v| super::option::MarketCalendar::parse(&v)).map_err(|e| format!("the market calendar is not readable ({e}): no start"))?;
        self.window = paper::window_for(cal.close_of(&today).ok_or_else(|| format!("today {today} is not a trading day: no start"))?);
        let positions = self.get("/v2/positions").and_then(|v| paper::parse_all_positions(&v)).map_err(|e| format!("positions: {e}"))?;
        let mut get = |p: &str| self.get(p);
        let all = paper::follow_replace_chains(paper::read_order_history(&mut get, paper::LEDGER_FROM)?)?;
        let events = paper::read_option_events(&mut get)?;
        let ledger = paper::build_ledger(&paper::ledger_orders(&all)?, &events, adjustments)?;
        paper::reconcile(&positions.iter().map(|p| (p.symbol.clone(), p.units)).collect::<Vec<_>>(), &ledger)?;
        self.held = paper::ledger_positions(&ledger).into_iter().filter_map(|(sym, m)| m.get(paper::SLEEVE_DCF).filter(|u| **u != 0).map(|u| (sym, *u))).collect();
        if let Some((sym, u)) = self.held.iter().find(|(_, u)| **u < 0) {
            return Err(format!("the ledger of sleeve dcf-stocks is short {} {sym}: no start", paper::fmt_units(*u)));
        }
        // The orders of the sleeve: today (the cap, the counter, one order a name a day) and the rejects of the earlier order days of this file.
        let prefix_today = format!("fa-{today}-{}-", paper::SLEEVE_DCF);
        for o in &all {
            let cid = o["client_order_id"].as_str().unwrap_or("");
            if paper::known_sleeve_of(cid) != Some(paper::SLEEVE_DCF) {
                continue;
            }
            let date = cid.get(3..13).unwrap_or("");
            let ticker = o["symbol"].as_str().unwrap_or("").to_string();
            if let Some(p) = o["filled_avg_price"].as_str().and_then(|p| p.parse::<f64>().ok()).filter(|p| *p > 0.0) {
                self.fill_prices.insert(ticker.clone(), p);
            }
            if cid.starts_with(&prefix_today) {
                self.orders_today += 1 + usize::from(o["status"] == "canceled");
                if let Some(n) = cid.rsplit('-').next().and_then(|n| n.parse::<usize>().ok()) {
                    self.counter = self.counter.max(n);
                }
                if cid.contains(&format!("-{RULE_ID}-")) {
                    self.done_today.insert(ticker.clone());
                }
                // Control 4: ONE closing order above the cap a day, also across two `fa algo close` of the same day (gate cycle 3, item 1).
                if paper::is_close_cap_id(cid, paper::SLEEVE_DCF) {
                    self.closecap_used = true;
                }
            }
            // The names with an order of the rule on the order day that the broker accepted (a rejected order is not an order: gate cycle 3, item 5).
            if date == self.tdate.as_str() && cid.contains(&format!("-{}-{RULE_ID}-", paper::SLEEVE_DCF)) && o["status"] != "rejected" {
                self.day0_ordered.insert(ticker.clone());
            }
            if date >= self.tdate.as_str() && date < today.as_str() && o["status"] == "rejected" && paper::units_of(&o["qty"]).is_ok_and(|u| u % UNITS_PER_SHARE != 0) {
                self.whole_names.insert(ticker);
            }
        }
        self.whole_names.extend(prior_rejects.iter().cloned());
        let open = self.get(&format!("/v2/orders?status=open&limit={}", paper::MAX_ORDER_LIST))?;
        let list = open.as_array().ok_or("open orders: the reply is not a list")?;
        if list.iter().any(|o| o["client_order_id"].as_str().and_then(paper::known_sleeve_of) == Some(paper::SLEEVE_DCF)) {
            return Err("sleeve dcf-stocks has an open order from an earlier firing: no start while one is open".into());
        }
        let names: Vec<String> = self.targets.iter().map(|t| t.ticker.clone()).collect();
        for n in names {
            let f = self.get(&format!("/v2/assets/{}", crate::market::alpaca::api_symbol(&n))).and_then(|v| targets::parse_asset(&v));
            if let Err(e) = &f {
                self.log(json!({"kind": "targets_note", "ticker": n, "note": format!("the asset flags are not readable ({e}): whole shares (fail closed)")}));
            }
            self.facts.insert(n, f.ok());
        }
        // The sleeve stops (gate cycle 1, MAJ 1): ONE basis with PaperHook and the report (`paper::sleeve_stop_numbers`), the peak rebuilt from the
        // broker history at each start.
        let report_orders = paper::parse_report_list(&all)?;
        let mine: Vec<&paper::ReportOrder> = report_orders.iter().filter(|o| o.filled_units > 0 && paper::known_sleeve_of(&o.cid) == Some(paper::SLEEVE_DCF)).collect();
        let mut steps: Vec<paper::PnlStep> = mine
            .iter()
            .map(|o| {
                let u = o.side.sign() * o.filled_units;
                paper::PnlStep { date: o.date.clone(), t: o.submitted_secs.unwrap_or(0), symbol: o.symbol.clone(), qty: u, mult: 1, cash: Some(-(u as f64) / UNITS_PER_SHARE as f64 * o.filled_avg), price: Some(o.filled_avg), kind: "fill" }
            })
            .collect();
        for x in ledger.iter().filter(|x| x.sleeve == paper::SLEEVE_DCF && !x.cid.starts_with("fa-")) {
            let adj = x.cid.starts_with("aj-");
            steps.push(paper::PnlStep { date: x.cid[3..13].to_string(), t: i64::MAX, symbol: x.symbol.clone(), qty: x.side.sign() * x.filled_units, mult: 1, cash: if adj { None } else { Some(0.0) }, price: None, kind: if adj { "adjustment" } else { "event" } });
        }
        let first_fill = steps.iter().map(|x| x.date.clone()).min();
        let mut closes: BTreeMap<(String, String), f64> = BTreeMap::new();
        let mut days: Vec<String> = steps.iter().map(|x| x.date.clone()).collect();
        if let Some(from) = &first_fill {
            let mut symbols: Vec<String> = steps.iter().map(|x| x.symbol.clone()).collect();
            symbols.sort();
            symbols.dedup();
            self.budget.take(self.now_ms);
            let read = match self.closes.as_mut() {
                Some(c) => c(&symbols, from, &today),
                None => Err("no source of the daily closes".into()),
            };
            match read {
                Ok(list) => {
                    for (sym, d, c) in list.into_iter().filter(|x| x.2 > 0.0) {
                        days.push(d.clone());
                        closes.insert((sym, d), c);
                    }
                }
                Err(e) if self.person.is_some() => self.log(json!({"kind": "targets_note", "note": format!("the daily closes are not readable ({e}): a close by a person goes on")})),
                Err(e) => return Err(format!("the daily closes are not readable ({e}): the peak of the sleeve cannot be rebuilt (fail closed)")),
            }
        }
        days.retain(|d| d.as_str() < today.as_str());
        days.sort();
        days.dedup();
        let (path, cash_all, _, _) = paper::sleeve_pnl_path(&steps, &closes, &days, &today);
        self.cash_all = cash_all;
        for p in &positions {
            if let Some(px) = p.current_price.or(p.last_day_price) {
                self.fill_prices.insert(p.symbol.clone(), px);
            }
        }
        if let Some((s, _)) = self.held.iter().find(|(s, _)| self.mark(s).is_none()) {
            return Err(format!("{s} has no mark: the sleeve stop cannot be checked, so no start"));
        }
        let pnl_now = cash_all + self.held.iter().map(|(s, u)| *u as f64 / UNITS_PER_SHARE as f64 * self.mark(s).unwrap_or(0.0)).sum::<f64>();
        let history = self.get(&format!("/v2/account/portfolio/history?period={}&timeframe=1D", paper::REPORT_HISTORY_PERIOD)).map(|v| paper::parse_history_points(&v)).unwrap_or_default();
        self.start_capital = match paper::sleeve_start_capital(&history, first_fill.as_deref(), paper::SLEEVE_DCF_SHARE_PCT, Some(last)) {
            Some(c) => c,
            None if self.person.is_some() => self.capital,
            None => return Err("the account equity of the first fill of sleeve dcf-stocks is not in the broker history: its start capital is not known, so no start".into()),
        };
        let numbers = paper::sleeve_stop_numbers(self.start_capital, &path, pnl_now, &today, 0.0);
        self.prev_close_value = numbers.prev_value;
        self.peak_pnl = numbers.peak_value - self.start_capital;
        if (numbers.day_stop() || numbers.drawdown_stop()) && self.person.is_none() {
            self.record_stop(paper::SLEEVE_DCF);
            return Err(format!("a stop of sleeve dcf-stocks: its value {:.2} USD (at the previous close {:.2} USD, its peak {:.2} USD): the daily loss of 2% or the fall of 10% from the peak (only this sleeve stops)", numbers.value, numbers.prev_value, numbers.peak_value));
        }
        self.stop_numbers = Some(numbers);
        self.order_day = targets::order_day(&self.tdate, &today);
        // 6 g: on an extra day only the names of the order day that are not filled, with their remaining quantity (rebuilt from the broker's orders).
        if self.order_day.is_some_and(|k| k > 0) {
            let rem = paper::dcf_remaining(&report_orders, &self.tdate, &today);
            self.cap = targets::order_day_cap(rem.len());
            self.cap_set = true;
            self.sell_down_to = rem.iter().filter(|(_, (side, _))| *side == Side::Sell).map(|(n, (_, left))| (n.clone(), (self.held.get(n).copied().unwrap_or(0) - left).max(0))).collect();
            self.extra_plan = Some(rem);
        }
        let line = match self.order_day {
            Some(0) => format!("the order day of the targets of {}: the cap is set when the plan is known (2 x the names whose target is not the held position + 4, at most {})", self.tdate, targets::CAP_MAX),
            Some(k) => format!("extra day {k} of {} of the targets of {}: {} name(s) with an order of the order day not filled; the cap is {} (a target name with no order on the order day is not retried: an ALERT at the end of the day)", targets::EXTRA_ORDER_DAYS, self.tdate, self.extra_plan.as_ref().map_or(0, |p| p.len()), self.cap),
            None => format!("not an order day of the targets of {}: no new order today (cancels, stop actions and fa algo close only)", self.tdate),
        };
        if let Some((names, after_kill)) = self.person.clone() {
            self.log(json!({"kind": "paper_close_start", "names": names, "after_kill": after_kill, "kill_file_present": self.kill_present(), "dry_run": !self.send}));
            if self.kill_present() && !after_kill {
                return Err("a kill file exists: a close by a person after a kill needs --after-kill".into());
            }
        }
        self.log(json!({"kind": "targets_start", "targets_date": self.tdate, "send": self.send, "order_day": self.order_day, "cap": self.cap, "orders_today": self.orders_today, "sleeve_capital": self.capital, "held": self.held.iter().map(|(s, u)| (s.clone(), paper::fmt_units(*u))).collect::<BTreeMap<_, _>>(), "whole_share_names": self.whole_names}));
        Ok(vec![line, format!("sleeve capital {:.2} USD (20% of last_equity), start capital {:.2} USD, value {:.2} USD (the previous close {:.2}, the peak {:.2}), {} names held, {} names in the file; the names are read one a poll, in turn", self.capital, self.start_capital, self.start_capital + pnl_now, self.prev_close_value, self.start_capital + self.peak_pnl, self.held.len(), self.targets.len())])
    }

    /// One loop: the kill files, the account daily loss stop (every 30 s), the open orders (cancelled after 30 s; a cancel counts), one quote in
    /// turn, then at most one new order (on an order day only).
    pub fn step(&mut self, now_ms: i64, quote: QuoteRead) {
        self.now_ms = now_ms;
        if self.stopped || self.failed.is_some() {
            return;
        }
        if self.kill_present() && !self.after_kill() {
            self.stop("kill file");
            return;
        }
        if now_ms - self.last_account_ms >= paper::ACCOUNT_READ_EVERY_MS {
            self.last_account_ms = now_ms;
            if let Ok(a) = self.get("/v2/account").and_then(|v| paper::parse_paper_account(&v)) {
                // A close by a person may run after the account stop.
                if let Some(why) = self.running_pct.and_then(|pct| paper::account_loss_stop(&a, pct)).filter(|_| self.person.is_none()) {
                    self.failed = Some(why);
                    self.stop_scope = Some(paper::ACCOUNT_SCOPE.into());
                    return;
                }
            }
            // The sleeve stops on ONE basis (gate cycle 1, MAJ 1): its value now against its value at the previous close and its own peak.
            if self.person.is_none() {
                if let Some(why) = self.sleeve_stop_now() {
                    self.failed = Some(why);
                    self.stop_scope = Some(paper::SLEEVE_DCF.into());
                    return;
                }
            }
        }
        self.poll_open();
        let mut names: Vec<String> = self.targets.iter().map(|t| t.ticker.clone()).collect();
        names.extend(self.held.keys().filter(|k| !names.contains(k)).cloned().collect::<Vec<_>>());
        if !names.is_empty() && self.budget.left(now_ms) > ORDER_REQUESTS {
            let n = names[self.turn % names.len()].clone();
            self.turn += 1;
            self.budget.take(now_ms);
            self.asked.insert(n.clone());
            match quote(&n) {
                Ok(q) => {
                    if now_ms - q.0 > super::source::STALE_SECS * 1000 {
                        self.no_quote.insert(n.clone());
                    } else {
                        self.no_quote.remove(&n);
                    }
                    self.quotes.insert(n, q);
                }
                Err(e) => {
                    self.log(json!({"kind": "targets_note", "ticker": n, "note": format!("the quote is not readable: {e}")}));
                    self.no_quote.insert(n);
                }
            }
        }
        if !self.open.is_empty() || self.budget.left(now_ms) < ORDER_REQUESTS {
            return;
        }
        if let Some((n, step)) = self.pending_close.first().cloned() {
            self.close_step(&n, &step);
            return;
        }
        if self.person.is_some() {
            self.next_person_close();
            return;
        }
        if self.order_day.is_none() {
            return;
        }
        self.next_order();
    }

    /// `fa algo close` of the sleeve dcf-stocks: a person closes `names` (one name, or all the held names). Each is a limit sell of the held units at
    /// least at the bid (`-close-`); after a fractional-sell reject, the whole shares with a limit sell and the part below one share with ONE market
    /// order (09:35 to 15:55). The G5 rules of a close stay: only sells, at most the ledger, the kill file only with `after_kill`, and at the cap one
    /// closing order above it (`-closecap-`, a note in the report; a second one is refused).
    /// The source of the daily closes (the data host).
    /// The sleeves that run today (`paper::running_sleeves`): the base of the account daily loss stop.
    pub fn with_running(mut self, r: &paper::Running) -> Self {
        self.running_pct = Some(r.pct());
        self
    }

    pub fn with_closes(mut self, c: paper::DailyCloses) -> Self {
        self.closes = Some(c);
        self
    }

    pub fn with_person_close(mut self, names: Vec<String>, after_kill: bool) -> Self {
        self.person = Some((names, after_kill));
        self
    }

    fn after_kill(&self) -> bool {
        self.person.as_ref().is_some_and(|p| p.1)
    }

    /// Is the close of the person over (each of its names sold, refused or with no position)?
    pub fn person_close_done(&self) -> bool {
        self.person.as_ref().is_some_and(|(names, _)| names.iter().all(|n| self.done_today_close.contains(n) || self.held.get(n).copied().unwrap_or(0) <= 0)) && self.open.is_empty() && self.pending_close.is_empty()
    }

    /// (Gate cycle 2, NEW-2) The cap of a person's close: max(the order-day cap, 10). A person's close never runs the plan, so on an order day the
    /// cap of the rule can be 0 (not set) or small (an extra day with few names); the 10 of a day of control 6 stays the floor. The one closing order
    /// above it (`-closecap-`, and its cancel) is on top.
    fn person_cap(&self) -> usize {
        paper::dcf_person_cap((self.order_day.is_some() && self.cap_set).then_some(self.cap))
    }

    fn next_person_close(&mut self) {
        let Some((names, _)) = self.person.clone() else { return };
        // At 6 orders a minute the close waits for the window (gate cycle 3, item 2): the name stays to do, and the one closing order above the
        // cap is not used up.
        self.sent_ms.retain(|t| *t > self.now_ms - 60_000);
        if self.sent_ms.len() >= paper::LIMITS.orders_per_min {
            return;
        }
        let Some(n) = names.into_iter().find(|n| self.held.get(n).copied().unwrap_or(0) > 0 && !self.done_today_close.contains(n) && self.mid(n).is_some()) else { return };
        let units = self.held.get(&n).copied().unwrap_or(0);
        // The cap of a close: at least the 10 of a day (control 6), the cap of the order day when it is higher; at the cap one closing order above it.
        let cap = self.person_cap();
        let segment = if self.orders_today + 2 > cap {
            if self.closecap_used {
                self.done_today_close.insert(n.clone());
                self.log(json!({"kind": "targets_refused", "ticker": n, "reason": format!("{} orders today: the cap is {cap}; the one closing order above the cap of today was sent already, so a second one is refused", self.orders_today)}));
                return;
            }
            self.closecap_used = true;
            paper::CLOSE_CAP_ID
        } else {
            paper::CLOSE_ID
        };
        self.done_today_close.insert(n.clone());
        self.send_order(&n, true, units, segment, "a close by a person (fa algo close): a limit sell of the held quantity at least at the bid");
    }

    /// The sleeve P&L now: the cash flows of its fills plus its positions at their marks.
    fn pnl_now(&self) -> f64 {
        self.cash_all + self.held.iter().map(|(s, u)| *u as f64 / UNITS_PER_SHARE as f64 * self.mark(s).unwrap_or(0.0)).sum::<f64>()
    }

    /// The sleeve stops now (`paper::StopNumbers`, the same rule as the start, the run of the other sleeves and the report).
    pub fn sleeve_stop_now(&mut self) -> Option<String> {
        let pnl = self.pnl_now();
        self.peak_pnl = self.peak_pnl.max(pnl);
        let n = paper::StopNumbers {
            start_capital: self.start_capital,
            value: self.start_capital + pnl,
            prev_value: self.prev_close_value,
            peak_value: self.start_capital + self.peak_pnl,
            day_limit: self.prev_close_value * paper::LIMITS.day_loss_pct / 100.0,
            drawdown_limit: (self.start_capital + self.peak_pnl) * paper::LIMITS.sleeve_stop_pct / 100.0,
        };
        let why = if n.day_stop() {
            Some(format!("the daily loss stop of sleeve dcf-stocks: its value {:.2} USD is {:.2} USD below its value at the previous close {:.2} USD, more than {}% (only this sleeve stops)", n.value, n.prev_value - n.value, n.prev_value, paper::LIMITS.day_loss_pct))
        } else if n.drawdown_stop() {
            Some(format!("the sleeve stop of dcf-stocks: its value {:.2} USD is {:.2} USD below its peak {:.2} USD, at least {}% of the peak (only this sleeve stops)", n.value, n.peak_value - n.value, n.peak_value, paper::LIMITS.sleeve_stop_pct))
        } else {
            None
        };
        self.stop_numbers = Some(n);
        if let Some(w) = &why {
            self.log(json!({"kind": "targets_stop_check", "stop": w}));
        }
        why
    }

    /// The last known price of a name (its last quote mid, else its last fill price), for the sleeve's own cash.
    fn mark(&self, n: &str) -> Option<f64> {
        self.quotes.get(n).map(|q| (q.1 + q.2) / 2.0).or_else(|| self.fill_prices.get(n).copied())
    }

    /// The held names that the rule sells and that are not sold yet, whatever the reason: a sell of the plan of the day that is not filled (not sent,
    /// refused or open), or a name with no usable quote that is not in the file, is worth more than its target at the last known price, or has no
    /// known price.
    fn unsold_names(&self) -> Vec<String> {
        let over = |n: &String, u: i64| {
            let goal = self.targets.iter().find(|t| t.ticker == *n).map_or(0.0, |t| t.weight * self.capital);
            self.mark(n).is_none_or(|m| m * u as f64 / UNITS_PER_SHARE as f64 > goal)
        };
        let no_quote = |n: &String, u: i64| self.no_quote.contains(n) && !self.done_today.contains(n) && over(n, u);
        self.held.iter().filter(|(n, u)| **u > 0 && (self.sell_down_to.get(*n).is_some_and(|keep| **u > *keep) || no_quote(n, **u))).map(|(n, _)| n.clone()).collect()
    }

    fn mid(&self, n: &str) -> Option<f64> {
        let (t, b, a) = *self.quotes.get(n)?;
        (self.now_ms - t <= super::source::STALE_SECS * 1000).then_some((a + b) / 2.0)
    }

    /// The quote checks of a name: `Ok((bid, ask))` or the reason (the name is not traded that day).
    fn quote_ok(&self, n: &str) -> Result<(f64, f64), String> {
        let (t, b, a) = *self.quotes.get(n).ok_or("no quote")?;
        if self.now_ms - t > super::source::STALE_SECS * 1000 {
            return Err(format!("the quote is {} s old", (self.now_ms - t) / 1000));
        }
        if !(b > 0.0 && a >= b) {
            return Err(format!("the quote is crossed or has no bid (bid {b:.2}, ask {a:.2})"));
        }
        let mid = (a + b) / 2.0;
        if a - b > MAX_SPREAD_SHARE * mid {
            return Err(format!("the spread {:.2} is above 1% of the mid {mid:.2}", a - b));
        }
        Ok((b, a))
    }

    /// The size rule of a name: after a fractional reject in this firing, whole shares for ALL the names of the day (6 g amended).
    fn rule_of(&self, n: &str) -> SizeRule {
        targets::size_rule(self.facts.get(n).copied().flatten().map(|f| f.fractionable), self.whole_today || self.whole_names.contains(n))
    }

    /// The plan of now (the names with a fresh quote), sells first; the first order that may go is sent. A buy waits while a sell of the plan is
    /// still to send.
    fn next_order(&mut self) {
        let before = self.fallback_names.len();
        self.next_order_once();
        // A fractional reject: the whole-share order of the same name follows at once (the same firing, the same step).
        if self.fallback_names.len() > before {
            self.next_order_once();
        }
    }

    fn next_order_once(&mut self) {
        if let Some(rem) = self.extra_plan.clone() {
            return self.next_extra_order(&rem);
        }
        // The order day: the cap needs the plan of every name (the names whose target is not the held position), so the first order waits until the
        // quote of each name of the file and each held name was asked for once. A name with no usable quote does not hold the day.
        if !self.cap_set && self.targets.iter().map(|t| &t.ticker).chain(self.held.keys()).any(|n| !self.asked.contains(n)) {
            return;
        }
        let held: Vec<(String, f64)> = self.held.iter().map(|(s, u)| (s.clone(), *u as f64 / UNITS_PER_SHARE as f64)).collect();
        // The size is set at the ask (the limit of a buy), so that a buy never passes its weight or the 5% of one order.
        let price = |n: &str| self.mid(n).and_then(|_| self.quotes.get(n).map(|q| super::option::cents_down(q.2)));
        let rule = |n: &str| self.rule_of(n);
        let facts_map = self.facts.clone();
        let facts = |n: &str| facts_map.get(n).copied().flatten();
        let (plan, notes) = targets::plan(&self.targets, &held, self.capital, &price, &rule, &facts);
        let mut cap_line = None;
        if !self.cap_set {
            // 6 g (gate cycle 1, MAJ 3): n = the names whose target is not the held position: the plan of every name at its last quote (also one
            // that is some seconds old), written to the journal (the order day's plan).
            // A held name with no quote is sized at its fill price. A name of the file that is not held and has no price is off its target.
            let any_price = |n: &str| self.quotes.get(n).map(|q| super::option::cents_down(q.2)).or_else(|| self.held.contains_key(n).then(|| self.fill_prices.get(n).copied()).flatten());
            let (all, _) = targets::plan(&self.targets, &held, self.capital, &any_price, &rule, &facts);
            let unpriced: Vec<&str> = self.targets.iter().filter(|t| t.weight > 0.0 && any_price(&t.ticker).is_none() && !self.held.contains_key(&t.ticker) && facts(&t.ticker).is_none_or(|f| f.tradable)).map(|t| t.ticker.as_str()).collect();
            let off = all.len() + unpriced.len();
            let cap = targets::order_day_cap(off);
            let line = json!({"kind": "targets_cap", "names_off_target": off, "cap": cap, "no_price": unpriced, "plan": all.iter().map(|o| json!({"ticker": o.ticker, "sell": o.sell, "qty": format!("{:.4}", o.qty)})).collect::<Vec<_>>()});
            let down_to = all.iter().filter(|o| o.sell).map(|o| (o.ticker.clone(), (self.held.get(&o.ticker).copied().unwrap_or(0) - (o.qty * UNITS_PER_SHARE as f64).round() as i64).max(0))).collect();
            cap_line = Some((cap, line, down_to));
        }
        if let Some((cap, line, down_to)) = cap_line {
            self.cap = cap;
            self.cap_set = true;
            self.sell_down_to = down_to;
            self.log(line);
        }
        for n in notes.into_iter().filter(|n| n.starts_with("ALERT")) {
            let key = n.split(':').nth(1).unwrap_or("").trim().split(' ').next().unwrap_or("").to_string();
            if self.alerted.insert(key) {
                println!("  {n}");
                self.log(json!({"kind": "targets_alert", "alert": n}));
            }
        }
        let pending: Vec<targets::PlannedOrder> = plan.into_iter().filter(|o| !self.done_today.contains(&o.ticker) && !self.no_quote.contains(&o.ticker)).collect();
        let sells_left = pending.iter().any(|o| o.sell);
        // Sells first: a sell of a name with no fresh quote holds the buys back; held names that are sold in full have a quote in turn too.
        let Some(o) = pending.into_iter().find(|o| o.sell || !sells_left) else { return };
        if self.mid(&o.ticker).is_none() {
            return;
        }
        let units = paper::parse_units(&format!("{:.4}", o.qty)).unwrap_or(0);
        let held = self.held.get(&o.ticker).copied().unwrap_or(0);
        if o.sell && held % UNITS_PER_SHARE != 0 && units == held {
            // A sell of the rule of a whole fractional position: a limit sell of all of it first (6 g close).
            self.send_order(&o.ticker, true, units, RULE_ID, "fractional close: a limit sell of the held quantity at least at the bid (6 g)");
        } else if o.sell && units % UNITS_PER_SHARE != 0 {
            self.send_order(&o.ticker, true, units, RULE_ID, "fractional trim: a limit sell of part of the held quantity at least at the bid (6 g)");
        } else {
            let text = if o.rule == SizeRule::FractionalLimit { SizeRule::FractionalLimit.text() } else { SizeRule::WholeShares.text() };
            self.send_order(&o.ticker, o.sell, units, RULE_ID, text);
        }
    }

    /// An extra day (6 g): only the names of the order day that are not filled, with their remaining units from the order day's plan (never sized
    /// again from today's equity and ask). Sells first; a whole-share rule rounds the remaining units down to whole shares.
    fn next_extra_order(&mut self, rem: &BTreeMap<String, (Side, i64)>) {
        let mut todo: Vec<(&String, &(Side, i64))> = rem.iter().filter(|(n, _)| !self.done_today.contains(*n) && !self.no_quote.contains(*n)).collect();
        todo.sort_by_key(|(_, (side, _))| *side == Side::Buy);
        let Some((n, (side, left))) = todo.first().map(|(n, x)| ((*n).clone(), **x)) else { return };
        if self.mid(&n).is_none() {
            return;
        }
        let sell = side == Side::Sell;
        let mut units = if sell { left.min(self.held.get(&n).copied().unwrap_or(0)) } else { left };
        if self.rule_of(&n) == SizeRule::WholeShares {
            units -= units % UNITS_PER_SHARE;
        }
        if units <= 0 {
            self.done_today.insert(n);
            return;
        }
        self.send_order(&n, sell, units, RULE_ID, "an extra day of 6 g: the remaining quantity of the order day's plan");
    }

    /// The 6 g close steps after a rejected fractional limit sell: the whole shares with a limit sell, then the part below one share with ONE
    /// market day order between 09:35 and 15:55.
    fn close_step(&mut self, n: &str, step: &CloseStep) {
        let tod = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1;
        match step {
            CloseStep::WholeLimit(q) | CloseStep::Limit(q) => {
                let u = (*q * UNITS_PER_SHARE as f64).round() as i64;
                self.pending_close.remove(0);
                let seg = if self.person.is_some() { paper::CLOSE_ID } else { RULE_ID };
                self.send_order(n, true, u, seg, "whole-share fallback: a limit sell of the whole shares at least at the bid (6 g)");
            }
            CloseStep::MarketPart(q) => {
                if !targets::market_part_allowed(*q, tod, self.window.earliest, self.window.latest) {
                    return; // waits for the window; at the finish a part that did not close is an ALERT
                }
                let u = (*q * UNITS_PER_SHARE as f64).round() as i64;
                self.pending_close.remove(0);
                self.send_order(n, true, u, paper::MARKET_PART_ID, "market close of the part below one share (6 g: one market day order, 09:35 to 15:55)");
            }
        }
    }

    /// The checks of one order and its send. A refusal is a journal line (`targets_refused`), and the name gets no other order today.
    fn send_order(&mut self, n: &str, sell: bool, units: i64, segment: &str, rule_text: &str) {
        let side = if sell { Side::Sell } else { Side::Buy };
        let market = segment == paper::MARKET_PART_ID;
        let refuse = |me: &mut TargetsRun, why: String, final_today: bool| {
            me.log(json!({"kind": "targets_refused", "ticker": n, "side": if sell { "sell" } else { "buy" }, "qty": paper::fmt_units(units), "rule": rule_text, "reason": why}));
            if final_today {
                me.done_today.insert(n.to_string());
            }
        };
        if units <= 0 {
            return;
        }
        let tod = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1;
        if let Some(why) = paper::window_refusal(&self.window, tod, side) {
            return refuse(self, why, false);
        }
        let person = self.person.is_some();
        if self.kill_present() && !self.after_kill() {
            return refuse(self, "a kill file exists".into(), false);
        }
        if !sell && person {
            return refuse(self, "a close by a person never buys".into(), true);
        }
        // The cap: the order-day cap for the rule; for a person's close max(the order-day cap, 10), the whole-share order and
        // the market part included; the one closing order above the cap (and its cancel) is the only exception (control 4).
        let cap = if person { self.person_cap() } else { self.cap };
        if segment != paper::CLOSE_CAP_ID && self.orders_today + 2 > cap {
            let why = format!("{} orders today: the cap of the day is {cap} ({})", self.orders_today, paper::CAP_REACHED_TEXT);
            if market || self.close_parts.contains(n) {
                self.alert(n, &format!("the close of {n} cannot go on: {why}; a person closes the rest"));
            }
            // One refusal line at the cap, not one each poll.
            if !self.cap_logged {
                self.cap_logged = true;
                refuse(self, why, false);
            }
            return;
        }
        self.sent_ms.retain(|t| *t > self.now_ms - 60_000);
        if self.sent_ms.len() >= paper::LIMITS.orders_per_min || self.budget.left(self.now_ms) < if sell { 1 } else { ORDER_REQUESTS } {
            // The order waits for the window (of the orders, or of the request budget; it is not a refusal): a person's close keeps the name to do (and its one closing order above the cap).
            if person {
                self.done_today_close.remove(n);
                if segment == paper::CLOSE_CAP_ID {
                    self.closecap_used = false;
                }
            }
            return;
        }
        let (bid, ask) = match self.quote_ok(n) {
            Ok(q) => q,
            Err(e) => {
                if market || self.close_parts.contains(n) {
                    self.alert(n, &format!("the close of {n} is refused ({e}); a person closes the rest"));
                }
                return refuse(self, format!("{e}: the name is not traded today"), true);
            }
        };
        if sell && units > self.held.get(n).copied().unwrap_or(0) {
            return refuse(self, format!("a sell of {} is more than the sleeve holds ({}): long only", paper::fmt_units(units), paper::fmt_units(self.held.get(n).copied().unwrap_or(0))), true);
        }
        let limit = if sell { super::option::cents_up(bid) } else { super::option::cents_down(ask) };
        let value = units as f64 / UNITS_PER_SHARE as f64 * limit;
        if !sell {
            if value > self.capital * paper::LIMITS.order_pct / 100.0 + 1e-9 {
                return refuse(self, format!("one order: {value:.2} USD is over 5% of the sleeve capital {:.2} USD", self.capital), true);
            }
            // The sleeve's own cash, then the cash of the account (both a refusal, never a retry).
            // The mark of a held name: its last quote mid, else its last fill price (the names are read in turn, so a mark may be some seconds old).
            // The sleeve's own cash (gate cycle 1): its start capital plus the cash flows of its fills (as `sleeve_pnl_path`), less its open buys; a
            // loss of a held name is never counted as cash.
            let open_buys: f64 = self.open.iter().filter(|o| !o.sell).map(|o| (o.units - o.filled) as f64 / UNITS_PER_SHARE as f64 * self.mark(&o.ticker).unwrap_or(0.0)).sum();
            let own_cash = self.start_capital + self.cash_all - open_buys;
            // A buy ahead of a sell that is not done (6 g, Quality and Risk, 2026-12-22): the name to sell counts as still held, at its full value,
            // in the sleeve's cash and in its gross exposure. A buy that does not fit waits for the sell; it is not a refusal of the day.
            let waiting = self.unsold_names();
            if !waiting.is_empty() {
                let gross: Option<f64> = self.held.iter().filter(|(_, u)| **u != 0).map(|(s, u)| self.mark(s).map(|m| m * *u as f64 / UNITS_PER_SHARE as f64)).sum();
                let why = match gross {
                    None => Some("a held name has no known price".to_string()),
                    Some(g) if g + open_buys + value > self.capital * paper::LIMITS.gross_pct / 100.0 => Some(format!("the gross exposure {g:.2} USD plus {open_buys:.2} USD of open buys plus {value:.2} USD is over the sleeve capital {:.2} USD", self.capital)),
                    Some(_) if value > own_cash => Some(format!("the sleeve's own cash: {value:.2} USD is over {own_cash:.2} USD")),
                    Some(_) => None,
                };
                if let Some(why) = why {
                    if self.wait_logged.insert(n.to_string()) {
                        self.log(json!({"kind": "targets_note", "ticker": n, "note": format!("the buy waits for the sell of {}: {why}", waiting.join(", "))}));
                    }
                    return;
                }
            }
            if value > own_cash {
                return refuse(self, format!("the sleeve's own cash: {value:.2} USD is over {own_cash:.2} USD"), true);
            }
            let equity = match self.get("/v2/account").and_then(|v| paper::parse_paper_account(&v)) {
                Ok(a) if value <= a.cash => a.equity,
                Ok(a) => return refuse(self, format!("no margin: {value:.2} USD is over the cash of the account {:.2} USD", a.cash), true),
                Err(e) => return refuse(self, format!("the cash of the account is not known ({e})"), false),
            };
            // Control 3, the account limit: the positions of the whole account (each sleeve, and a position of no sleeve) plus the open buys and this
            // order are at most the smaller of the account equity and the capitals of the sleeves that run (`paper::account_gross_limit`).
            let Some(pct) = self.running_pct else { return refuse(self, paper::RUNNING_NOT_KNOWN.into(), false) };
            let all = match self.get("/v2/positions").and_then(|v| paper::parse_positions(&v, n)) {
                Ok((_, gross)) => gross + open_buys,
                Err(e) => return refuse(self, format!("the gross exposure of the account is not known ({e})"), false),
            };
            let max = paper::account_gross_limit(equity, pct);
            if all + value > max {
                let why = format!("account gross exposure {all:.2} USD plus {value:.2} USD is over {max:.2} USD, the smaller of the account equity {equity:.2} USD and the capital of the sleeves that run ({pct}%)");
                let tries = self.gross_tries.entry(n.to_string()).or_insert(0);
                *tries += 1;
                if *tries >= ACCOUNT_GROSS_TRIES {
                    return refuse(self, why, true);
                }
                if *tries == 1 {
                    self.log(json!({"kind": "targets_note", "ticker": n, "note": format!("the buy waits: {why}")}));
                }
                return;
            }
        }
        self.counter += 1;
        let cid = format!("fa-{}-{}-{segment}-{n}-{:04}", self.today, paper::SLEEVE_DCF, self.counter);
        let mut req = json!({"symbol": n, "qty": paper::fmt_units(units), "side": if sell { "sell" } else { "buy" }, "type": if market { "market" } else { "limit" }, "time_in_force": "day", "client_order_id": cid});
        if !market {
            req["limit_price"] = json!(format!("{limit:.2}"));
        }
        self.log(json!({"kind": "targets_intent", "client_order_id": cid, "request": req, "rule": rule_text, "dry_run": !self.send}));
        self.done_today.insert(n.to_string());
        // An order of the rule on the order day counts as ordered only when the broker accepts it (gate cycle 3, item 5); a dry run counts the
        // order that it would send.
        let day0 = segment == RULE_ID && self.order_day == Some(0);
        if !self.send {
            if day0 {
                self.day0_ordered.insert(n.to_string());
            }
            println!("  DRY RUN would send: {req}");
            return;
        }
        self.orders_today += 1;
        self.sent_ms.push_back(self.now_ms);
        match self.call(Method::Post, "/v2/orders", Some(&req.to_string()), false) {
            Ok(v) => {
                let ok = v["client_order_id"].as_str() == Some(cid.as_str()) && v["symbol"].as_str() == Some(n) && paper::units_of(&v["qty"]).ok() == Some(units) && v["id"].as_str().is_some();
                if !ok {
                    self.failed.get_or_insert("the broker reply does not match the request".into());
                    return;
                }
                self.log(json!({"kind": "targets_order", "client_order_id": cid, "status": v["status"], "rule": rule_text}));
                if day0 && v["status"] != "rejected" {
                    self.day0_ordered.insert(n.to_string());
                }
                self.open.push(TOrd { cid, id: v["id"].as_str().unwrap_or("").to_string(), ticker: n.to_string(), sell, units, status: v["status"].as_str().unwrap_or("").to_string(), filled: 0, sent_ms: self.now_ms, cancel_sent: false });
                let i = self.open.len() - 1;
                self.update(i, &v);
            }
            Err(e) if is_fractional_reject(&e) => {
                self.whole_names.insert(n.to_string());
                self.whole_today = true;
                self.log(json!({"kind": "targets_reject", "client_order_id": cid, "ticker": n, "rule": rule_text, "error": e, "note": "a fractional order rejected by the broker as fractional: a refusal of this order; its whole-share order follows at once, and the rest of the day is in whole shares (6 g amended)"}));
                // The one exception to one order a name a day: this name's whole-share order follows in this firing (both count in the cap).
                if !sell && self.fallback_names.insert(n.to_string()) {
                    self.done_today.remove(n);
                }
                // A rejected fractional limit SELL (gate cycle 1, MAJ 4): the steps are limited to the sell quantity. The market part only in a full close
                // of a name that leaves the targets, or a person's close; a trim of a name that stays sells its whole shares only.
                let held = self.held.get(n).copied().unwrap_or(0);
                if sell && !market && units % UNITS_PER_SHARE != 0 {
                    let full = units == held && (person || !self.targets.iter().any(|t| t.ticker == n));
                    let steps = if full { targets::close_steps(units as f64 / UNITS_PER_SHARE as f64, true) } else { vec![CloseStep::WholeLimit((units / UNITS_PER_SHARE) as f64)].into_iter().filter(|s| !matches!(s, CloseStep::WholeLimit(q) if *q < 1.0)).collect() };
                    if full {
                        self.close_parts.insert(n.to_string());
                    }
                    for st in steps {
                        self.pending_close.push((n.to_string(), st));
                    }
                }
            }
            Err(e) if paper::is_wash_refusal(&e) => refuse(self, format!("the broker refused a possible wash trade ({e})"), true),
            Err(e) => {
                // The order may exist (a timeout): read it by its client id, never send it again with a new id.
                match self.call(Method::Get, &format!("/v2/orders:by_client_order_id?client_order_id={cid}"), None, false) {
                    Ok(v) if v["client_order_id"].as_str() == Some(cid.as_str()) => {
                        self.open.push(TOrd { cid, id: v["id"].as_str().unwrap_or("").to_string(), ticker: n.to_string(), sell, units, status: String::new(), filled: 0, sent_ms: self.now_ms, cancel_sent: false });
                        let i = self.open.len() - 1;
                        self.update(i, &v);
                    }
                    Err(e2) if e2.starts_with("HTTP 404") => refuse(self, format!("the send failed and the broker has no such order: {e}"), true),
                    _ => {
                        self.failed.get_or_insert("the state of an order is not known".into());
                    }
                }
            }
        }
    }

    /// The fills of an order: the sleeve's position follows each new filled unit.
    fn update(&mut self, i: usize, v: &Value) {
        let Ok(f) = paper::units_of(&v["filled_qty"]) else {
            self.failed.get_or_insert("the filled quantity of an order is not readable".into());
            return;
        };
        let o = &mut self.open[i];
        if f < o.filled || f > o.units {
            self.failed.get_or_insert("the filled quantity of an order fell or is above the order".into());
            return;
        }
        let delta = f - o.filled;
        o.filled = f;
        o.status = v["status"].as_str().unwrap_or(&o.status).to_string();
        let (t, s) = (o.ticker.clone(), o.sell);
        let avg = v["filled_avg_price"].as_str().and_then(|p| p.parse::<f64>().ok()).filter(|p| *p > 0.0);
        if let Some(p) = avg {
            self.fill_prices.insert(t.clone(), p);
        }
        if delta != 0 {
            // The position follows the broker in all cases; a fill with no fill price and no mark has no cash flow: never a price of 0 (a free buy
            // and a weaker stop). Fail closed: the run stops (no new order; the positions are kept) and an ALERT says so (gate cycle 2).
            *self.held.entry(t.clone()).or_insert(0) += if s { -delta } else { delta };
            let Some(px) = avg.or_else(|| self.mark(&t)) else {
                // The journal has the fill, and a position of 0 leaves the ledger (gate cycle 3, item 4).
                self.log(json!({"kind": "targets_fill", "ticker": t, "filled": paper::fmt_units(f), "status": v["status"], "price": Value::Null}));
                if self.held.get(&t) == Some(&0) {
                    self.held.remove(&t);
                }
                self.alert(&t, &format!("a fill of {} with no fill price and no mark: the sleeve's own cash and its stops cannot be checked; the run stops (fail closed)", paper::fmt_units(delta)));
                self.failed.get_or_insert(format!("a fill of {t} has no fill price and no mark (fail closed)"));
                return;
            };
            self.cash_all -= if s { -1.0 } else { 1.0 } * delta as f64 / UNITS_PER_SHARE as f64 * px;
            self.log(json!({"kind": "targets_fill", "ticker": t, "filled": paper::fmt_units(f), "status": v["status"]}));
        }
        if self.held.get(&t) == Some(&0) {
            self.held.remove(&t);
        }
    }

    fn poll_open(&mut self) {
        if self.open.is_empty() || self.now_ms - self.last_poll_ms < paper::POLL_EVERY_MS {
            return;
        }
        self.last_poll_ms = self.now_ms;
        let mut i = 0;
        while i < self.open.len() {
            let id = self.open[i].id.clone();
            if let Ok(v) = self.get(&format!("/v2/orders/{id}")) {
                self.update(i, &v);
            }
            let o = &self.open[i];
            let done = matches!(o.status.as_str(), "filled" | "canceled" | "expired" | "rejected" | "replaced");
            if !done && !o.cancel_sent && self.now_ms - o.sent_ms >= paper::ORDER_TTL_MS {
                self.open[i].cancel_sent = true;
                let r = self.call(Method::Delete, &format!("/v2/orders/{id}"), None, false);
                self.orders_today += 1;
                let cid = self.open[i].cid.clone();
                self.log(json!({"kind": "targets_cancel", "client_order_id": cid, "reason": "not filled within the time limit", "ok": r.is_ok()}));
            }
            if done {
                self.open.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Control 4: cancel the open orders of the sleeve, keep the positions, send no new order.
    pub fn stop(&mut self, why: &str) {
        self.stopped = true;
        let ids: Vec<(String, String)> = self.open.iter().map(|o| (o.id.clone(), o.cid.clone())).collect();
        for (id, cid) in ids {
            let r = self.call(Method::Delete, &format!("/v2/orders/{id}"), None, true);
            self.orders_today += 1;
            self.log(json!({"kind": "targets_cancel", "client_order_id": cid, "reason": why, "ok": r.is_ok()}));
        }
        if let Some(scope) = self.stop_scope.clone() {
            self.record_stop(&scope);
        }
        self.log(json!({"kind": "targets_stop", "reason": why, "held": self.held.iter().map(|(s, u)| (s.clone(), paper::fmt_units(*u))).collect::<BTreeMap<_, _>>(), "note": "the positions are kept; a person closes a position"}));
    }

    /// Control 4 (item 2): write the marker of a stop that holds for the day, so that a later start in any container reads it. Not confirmed after
    /// `STOP_MARKER_TRIES`: the run stays stopped and writes the ALERT line. A dry run writes nothing.
    fn record_stop(&mut self, scope: &str) {
        if !self.send {
            return;
        }
        let today = self.today.clone();
        let r = paper::write_stop_marker(&mut |m: Method, p: &str, b: Option<&str>| self.call(m, p, b, true), scope, &today);
        match r {
            Ok(()) => self.log(json!({"kind": "targets_stop_marker", "marker": paper::stop_marker_name(scope, &today)})),
            Err(e) => {
                let line = paper::stop_marker_alert(scope, self.now_ms.div_euclid(1000), &e);
                println!("  {line}");
                self.log(json!({"kind": "targets_alert", "alert": line}));
            }
        }
    }

    /// The end of the run: a part below one share that did not close is an ALERT (a person closes it).
    fn alert(&mut self, n: &str, text: &str) {
        let line = format!("ALERT: {n}: {text}");
        if self.alerted.insert(line.clone()) {
            println!("  {line}");
            self.log(json!({"kind": "targets_alert", "alert": line}));
        }
    }

    /// `now_ms`: the time at the end of the run (the order day is over from the last time of an order).
    pub fn finish(&mut self, now_ms: i64) {
        self.now_ms = now_ms;
        self.no_order_alerts();
        // A 6 g close whose part did not close (after a send, a cancel, a reject or a refusal): an ALERT; a person closes it.
        let open_parts: Vec<String> = self.close_parts.iter().filter(|n| self.held.get(*n).copied().unwrap_or(0) > 0 && !self.pending_close.iter().any(|(p, _)| p == *n)).cloned().collect();
        for n in open_parts {
            let left = paper::fmt_units(self.held.get(&n).copied().unwrap_or(0));
            self.alert(&n, &format!("the 6 g close did not close {left} (sent, cancelled, rejected or refused): a person closes it"));
        }
        let left: Vec<(String, CloseStep)> = self.pending_close.drain(..).collect();
        for (n, s) in left {
            let line = format!("ALERT: {n}: {} did not happen: a person closes it", s.text());
            println!("  {line}");
            self.log(json!({"kind": "targets_alert", "alert": line}));
        }
        self.log(json!({"kind": "targets_end", "orders_today": self.orders_today, "held": self.held.iter().map(|(s, u)| (s.clone(), paper::fmt_units(*u))).collect::<BTreeMap<_, _>>()}));
    }

    /// (Gate cycle 2) At the end of the order day and of each run of an extra day (a rule run only): each name of the targets file that got NO order of the
    /// rule on the order day (no fresh quote, a refusal, the cap, a missed firing) and is not held at its target gets an ALERT. It is never retried
    /// on the extra days (6 g: the extra days take only the remaining quantity of the orders of the order day; no new sizing). The scorecard counts
    /// it as not bought. "Not held at its target": in the plan at the last mark (quote mid, else the last fill price); a name with no mark at all
    /// is not known to be at its target, so it gets the ALERT too (fail loud).
    fn no_order_alerts(&mut self) {
        if self.person.is_some() || self.order_day.is_none() {
            return;
        }
        // On the order day a later run of the day can still order the name: the ALERT waits for the end of the order day (the last time of an order),
        // or for a stop, an error or a kill that ends the run early (a later run of the day can still order the name). An extra day writes it at the
        // end of each run.
        let tod = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1;
        if self.order_day == Some(0) && tod < self.window.latest && !self.stopped && !self.kill_present() {
            return;
        }
        let held: Vec<(String, f64)> = self.held.iter().map(|(s, u)| (s.clone(), *u as f64 / UNITS_PER_SHARE as f64)).collect();
        let price = |n: &str| self.mark(n);
        let rule = |n: &str| self.rule_of(n);
        let facts_map = self.facts.clone();
        let facts = |n: &str| facts_map.get(n).copied().flatten();
        let (off, _) = targets::plan(&self.targets, &held, self.capital, &price, &rule, &facts);
        let off: BTreeSet<String> = off.into_iter().map(|o| o.ticker).collect();
        let k = self.order_day.unwrap_or(0);
        let names: Vec<String> = self
            .targets
            .iter()
            .map(|t| t.ticker.clone())
            .filter(|n| !self.day0_ordered.contains(n) && (off.contains(n) || self.mark(n).is_none()))
            .collect();
        for n in names {
            let left = paper::fmt_units(self.held.get(&n).copied().unwrap_or(0));
            self.alert(&n, &format!("no order of the rule on the order day {} (no fresh quote, a refusal, the cap or a missed firing) and not at its target (held {left}; day {k} of {}): it is not retried on the extra days (6 g: no new sizing); the scorecard counts it as not bought", self.tdate, targets::EXTRA_ORDER_DAYS));
        }
    }

    /// The names of the journal lines of a rejected fractional order (`targets_reject`), for the next order days of the same file.
    pub fn rejects_in_journal(text: &str) -> BTreeSet<String> {
        text.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["kind"] == "targets_reject").filter_map(|v| v["ticker"].as_str().map(String::from)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const T: &str = "2027-03-22";

    fn ms(date: &str, h: i64, m: i64) -> i64 {
        (crate::trading::calendar::parse_iso(date).unwrap() as i64 * 86_400 + (h + 4) * 3600 + m * 60) * 1000
    }

    #[derive(Default)]
    struct Broker {
        cash: f64,
        last_equity: f64,
        equity: f64,
        positions: Vec<(String, String)>,
        orders: Vec<Value>,
        fractionable: BTreeMap<String, bool>,
        /// A fractional LIMIT order is rejected with HTTP 422 (the last note of the Alpaca page: market orders only).
        reject_fractional: bool,
        /// A new order fills at once.
        fill: bool,
        log: Vec<(Method, String, Option<String>)>,
        /// The current price of a position (`current_price`), when a test sets it.
        prices: BTreeMap<String, f64>,
        /// Every request gets this HTTP status (for example 429).
        status_all: Option<u16>,
        /// The order replies have no `filled_avg_price`.
        no_avg: bool,
        /// A whole-share order is rejected (HTTP 403, a plain refusal).
        reject_whole: bool,
        markers: paper::marker_mock::Markers,
    }

    struct Mock(Rc<RefCell<Broker>>);

    impl Transport for Mock {
        fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<paper::Reply, String> {
            let mut b = self.0.borrow_mut();
            b.log.push((method, url.to_string(), body.map(String::from)));
            let path = url.strip_prefix(paper::PAPER_HOST).unwrap_or("NOT-PAPER").to_string();
            let ok = |v: Value| Ok(paper::Reply { status: 200, body: v.to_string() });
            if let Some(code) = b.status_all {
                return Ok(paper::Reply { status: code, body: "{\"message\":\"too many requests\"}".into() });
            }
            if let Some(r) = b.markers.reply(method, &path, body) {
                return Ok(r);
            }
            match (method, path.as_str()) {
                (Method::Get, "/v2/account") => ok(json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": b.equity.to_string(), "cash": b.cash.to_string(), "last_equity": b.last_equity.to_string()})),
                (Method::Get, "/v2/positions") => ok(Value::Array(b.positions.iter().map(|(s, q)| json!({"symbol": s, "qty": q, "current_price": b.prices.get(s).map(|p| p.to_string()), "market_value": (q.parse::<f64>().unwrap() * b.prices.get(s).copied().unwrap_or(100.0)).to_string()})).collect())),
                (Method::Get, p) if p.starts_with("/v2/calendar") => ok(json!([{"date": p.split("start=").nth(1).unwrap().split('&').next().unwrap(), "open": "09:30", "close": "16:00"}])),
                (Method::Get, p) if p.starts_with("/v2/account/activities") => ok(json!([])),
                (Method::Get, p) if p.starts_with("/v2/account/portfolio/history") => ok(json!({"timestamp": [1], "equity": [100_000.0]})),
                (Method::Get, p) if p.starts_with("/v2/orders?status=all") => ok(Value::Array(b.orders.clone())),
                (Method::Get, p) if p.starts_with("/v2/orders?status=open") => ok(Value::Array(b.orders.iter().filter(|o| o["status"] == "accepted").cloned().collect())),
                (Method::Get, p) if p.starts_with("/v2/assets/") => {
                    let s = p.trim_start_matches("/v2/assets/");
                    match b.fractionable.get(s) {
                        Some(f) => ok(json!({"symbol": s, "tradable": true, "fractionable": f})),
                        None => Ok(paper::Reply { status: 404, body: "{}".into() }),
                    }
                }
                (Method::Post, "/v2/orders") => {
                    let r: Value = serde_json::from_str(body.unwrap()).unwrap();
                    let u = paper::parse_units(r["qty"].as_str().unwrap()).unwrap();
                    if b.reject_fractional && u % UNITS_PER_SHARE != 0 && r["type"] == "limit" {
                        return Ok(paper::Reply { status: 422, body: "{\"message\":\"fractional orders are not supported for this order type\"}".into() });
                    }
                    if b.reject_whole && u % UNITS_PER_SHARE == 0 {
                        return Ok(paper::Reply { status: 403, body: "{\"message\":\"insufficient buying power\"}".into() });
                    }
                    let mut o = r.clone();
                    o["id"] = json!(format!("o{}", b.orders.len() + 1));
                    o["status"] = json!(if b.fill { "filled" } else { "accepted" });
                    o["filled_qty"] = json!(if b.fill { r["qty"].as_str().unwrap().to_string() } else { "0".into() });
                    o["filled_avg_price"] = if b.no_avg { Value::Null } else { json!("100") };
                    o["submitted_at"] = json!("2027-03-22T14:00:00Z");
                    if b.fill {
                        let sym = r["symbol"].as_str().unwrap().to_string();
                        let sign = if r["side"] == "buy" { 1 } else { -1 };
                        let cur = b.positions.iter().find(|p| p.0 == sym).map(|p| paper::parse_units(&p.1).unwrap()).unwrap_or(0);
                        let new = cur + sign * u;
                        b.positions.retain(|p| p.0 != sym);
                        if new != 0 {
                            b.positions.push((sym, paper::fmt_units(new)));
                        }
                    }
                    b.orders.push(o.clone());
                    ok(o)
                }
                (Method::Get, p) if p.starts_with("/v2/orders/") => {
                    let id = p.trim_start_matches("/v2/orders/");
                    match b.orders.iter().find(|o| o["id"] == id) {
                        Some(o) => ok(o.clone()),
                        None => Ok(paper::Reply { status: 404, body: "{}".into() }),
                    }
                }
                (Method::Delete, _) => Ok(paper::Reply { status: 204, body: String::new() }),
                _ => Ok(paper::Reply { status: 404, body: format!("no route {path}") }),
            }
        }
    }

    #[derive(Clone, Default)]
    struct Buf(Rc<RefCell<Vec<u8>>>);
    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl Buf {
        fn lines(&self) -> Vec<Value> {
            String::from_utf8_lossy(&self.0.borrow()).lines().map(|l| serde_json::from_str(l).unwrap()).collect()
        }
    }

    fn target(t: &str, w: f64) -> Target {
        Target { rebalance_date: T.into(), ticker: t.into(), rank: 1, weight: w, written_by: "louellet-git".into() }
    }

    /// Invented values: last_equity 100,000, so the sleeve capital is 20,000 USD; 5% a name = 1,000 USD.
    fn broker() -> Rc<RefCell<Broker>> {
        let mut fr = BTreeMap::new();
        for (s, f) in [("AAA", true), ("BBB", true), ("CCC", false), ("OLD", true)] {
            fr.insert(s.to_string(), f);
        }
        Rc::new(RefCell::new(Broker { cash: 100_000.0, last_equity: 100_000.0, equity: 100_000.0, fractionable: fr, fill: true, ..Broker::default() }))
    }

    fn run(b: &Rc<RefCell<Broker>>, targets: Vec<Target>, buf: &Buf) -> TargetsRun {
        TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, targets, T, vec![])
    }

    fn quotes(at: i64) -> impl FnMut(&str) -> Result<(i64, f64, f64), String> {
        move |s: &str| Ok((at - 500, if s == "CCC" { 299.95 } else { 99.95 }, if s == "CCC" { 300.05 } else { 100.05 }))
    }

    fn posts(b: &Rc<RefCell<Broker>>) -> Vec<Value> {
        b.borrow().log.iter().filter(|x| x.0 == Method::Post && x.1.ends_with("/v2/orders")).map(|x| serde_json::from_str(x.2.as_deref().unwrap()).unwrap()).collect()
    }

    fn loop_for(r: &mut TargetsRun, from: i64, steps: i64) {
        for k in 0..steps {
            let t = from + k * 5_000;
            r.step(t, &mut quotes(t));
        }
    }

    #[test]
    fn a_buy_over_the_account_gross_limit_waits_and_is_then_refused_and_one_inside_it_goes() {
        // Invented: equity 100,000 USD, dcf-stocks alone runs (20%), so all the positions of the account are at most 20,000 USD. SPY is a position of the
        // sleeve spy-a that stayed open; the sleeve dcf-stocks holds nothing. The buy: 9.995 AAA at 100.05 = 999.99975 USD.
        let with_spy = |price: f64| {
            let b = broker();
            hist(&b, "fa-2027-03-19-spy-a-demo-SPY-0001", "SPY", "buy", "10", "10", "filled", "100");
            b.borrow_mut().positions.push(("SPY".into(), "10".into()));
            b.borrow_mut().prices.insert("SPY".into(), price);
            b
        };
        let go = |b: &Rc<RefCell<Broker>>, steps: i64| {
            let buf = Buf::default();
            let mut r = run(b, vec![target("AAA", 0.05)], &buf);
            r.running_pct = Some(paper::SLEEVE_DCF_SHARE_PCT);
            r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
            loop_for(&mut r, ms(T, 10, 0), steps);
            buf
        };
        // 19,000 plus 999.99975 is inside 20,000.
        let b = with_spy(1_900.0);
        go(&b, 5);
        assert_eq!(ordered(&b), vec!["AAA".to_string()]);
        // 19,001 plus 999.99975 is over it: one note, then one refusal for the day, and no order.
        let b = with_spy(1_900.1);
        let buf = go(&b, 60);
        assert!(posts(&b).is_empty());
        let notes = |kind: &str| buf.lines().iter().filter(|v| v["kind"] == kind && v.to_string().contains("account gross exposure 19001.00 USD plus 1000.00 USD is over 20000.00 USD")).count();
        assert_eq!((notes("targets_note"), notes("targets_refused")), (1, 1), "{:?}", buf.lines());
        // The position goes down before the last try: the buy goes.
        let b = with_spy(1_900.1);
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.running_pct = Some(paper::SLEEVE_DCF_SHARE_PCT);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 4);
        assert!(posts(&b).is_empty());
        b.borrow_mut().prices.insert("SPY".into(), 1_000.0);
        loop_for(&mut r, ms(T, 10, 1), 3);
        assert_eq!(ordered(&b), vec!["AAA".to_string()]);
    }

    #[test]
    fn an_order_day_sells_first_then_buys_fractional_and_whole_shares_one_order_a_name() {
        // The sleeve holds 3 OLD (not in the file); the file: AAA and BBB (fractionable) and CCC (not fractionable), 5% each.
        let b = broker();
        b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "3", "filled_qty": "3", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
        b.borrow_mut().positions.push(("OLD".into(), "3".into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05), target("CCC", 0.05)], &buf);
        let lines = r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        assert!(lines[0].contains("the order day") && r.cap == 0, "the cap is set when the plan is known: {lines:?}");
        loop_for(&mut r, ms(T, 10, 0), 40);
        assert_eq!(r.cap, 12, "2 x 4 names off target + 4");
        let p = posts(&b);
        let mut got: Vec<(&str, &str, &str)> = p.iter().map(|o| (o["symbol"].as_str().unwrap(), o["side"].as_str().unwrap(), o["qty"].as_str().unwrap())).collect();
        assert_eq!(got[0], ("OLD", "sell", "3"), "sells first");
        got[1..].sort();
        assert_eq!(got[1..], [("AAA", "buy", "9.9950"), ("BBB", "buy", "9.9950"), ("CCC", "buy", "3")], "1,000 / 100.05 rounded down to 4 decimals; CCC whole (3.33 -> 3); the buys go as their quotes come in turn");
        let p: Vec<Value> = ["OLD", "AAA"].iter().map(|n| p.iter().find(|o| o["symbol"] == *n).unwrap().clone()).collect();
        assert!(p.iter().all(|o| o["type"] == "limit" && o["time_in_force"] == "day"));
        assert_eq!((p[0]["limit_price"].as_str(), p[1]["limit_price"].as_str()), (Some("99.95"), Some("100.05")), "a sell at the bid, a buy at the ask");
        assert!(p[1]["client_order_id"].as_str().unwrap().starts_with("fa-2027-03-22-dcf-stocks-targets-AAA-"));
        assert_eq!(r.held.get("AAA"), Some(&99_950));
        assert!(!r.held.contains_key("OLD"));
        // The journal says which rule applied.
        let intents: Vec<Value> = buf.lines().into_iter().filter(|v| v["kind"] == "targets_intent").collect();
        let rule_of = |n: &str| intents.iter().find(|v| v["request"]["symbol"] == n).unwrap()["rule"].as_str().unwrap().to_string();
        assert!(rule_of("AAA").contains("fractional limit") && rule_of("CCC").contains("whole shares"));
        // One order a name a day: more loops send nothing more.
        loop_for(&mut r, ms(T, 11, 0), 20);
        assert_eq!(posts(&b).len(), 4);
    }

    #[test]
    fn not_an_order_day_sends_no_new_order_and_the_cap_holds() {
        // The 5th market day after the file: no order.
        let b = broker();
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![target("AAA", 0.05)], T, vec![]);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        assert_eq!((r.order_day, r.cap), (None, 0));
        loop_for(&mut r, ms("2027-03-29", 10, 0), 10);
        assert!(posts(&b).is_empty());
        // An order day at its cap: 1 name, cap 6; 5 orders counted today: no new order (the order and its cancel would pass 6).
        let b = broker();
        for k in 1..=5 {
            b.borrow_mut().orders.push(json!({"id": format!("c{k}"), "client_order_id": format!("fa-2027-03-22-dcf-stocks-targets-ZZZ{k}-{k:04}"), "symbol": "ZZZ", "side": "buy", "status": "filled", "qty": "0", "filled_qty": "0", "submitted_at": "2027-03-22T14:00:00Z"}));
        }
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        assert_eq!(r.orders_today, 5);
        loop_for(&mut r, ms(T, 10, 0), 10);
        assert_eq!(r.cap, 6, "1 name off target: 2 x 1 + 4");
        assert!(posts(&b).is_empty());
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("cap reached")));
    }

    #[test]
    fn a_fractional_reject_is_followed_at_once_by_whole_shares_and_the_rest_of_the_day_is_whole() {
        // A broker that rejects fractional orders: in ONE firing, AAA gets one reject and one whole-share order; BBB gets whole shares only.
        let b = broker();
        b.borrow_mut().reject_fractional = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 20);
        assert!(r.failed.is_none(), "a reject is not an API error");
        let p = posts(&b);
        let of = |n: &str| p.iter().filter(|o| o["symbol"] == n).map(|o| o["qty"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        // 1,000 / 100.05 = 9.995: the fractional 9.9950 is rejected; whole shares: the nearest 10 is above 5% of the sleeve, so 9.
        let (first, second) = if p[0]["symbol"] == "AAA" { ("AAA", "BBB") } else { ("BBB", "AAA") };
        assert_eq!(of(first), vec!["9.9950", "9"], "one reject and one whole-share order at once");
        assert_eq!(of(second), vec!["9"], "whole shares only for the others");
        let rej = buf.lines().into_iter().find(|v| v["kind"] == "targets_reject").unwrap();
        assert!(rej["rule"].as_str().unwrap().contains("fractional limit") && rej["note"].as_str().unwrap().contains("follows at once"));
        // Both the reject and the whole-share order count in the cap.
        assert_eq!(r.orders_today, 3);
        // An order-type reason is a fractional reject too; another 4xx is a plain refusal.
        assert!(is_fractional_reject("HTTP 422: {\"message\":\"order type not supported for this asset\"}"));
        assert!(!is_fractional_reject("HTTP 403: {\"message\":\"insufficient buying power\"}"));
    }

    #[test]
    fn a_name_that_cannot_be_traded_gets_an_alert_and_no_replacement() {
        // DDD has no asset reply (not readable: whole shares); one share of DDD (1,500) is above 5% of the sleeve and it is not fractionable.
        let b = broker();
        b.borrow_mut().fractionable.insert("DDD".into(), false);
        let buf = Buf::default();
        let mut r = run(&b, vec![target("DDD", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..6 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut |_s: &str| Ok((t - 500, 1_499.9, 1_500.1)));
        }
        assert!(posts(&b).is_empty());
        let alerts: Vec<Value> = buf.lines().into_iter().filter(|v| v["kind"] == "targets_alert").collect();
        assert_eq!(alerts.len(), 1, "one ALERT a name");
        assert!(alerts[0]["alert"].as_str().unwrap().contains("DDD") && alerts[0]["alert"].as_str().unwrap().contains("no replacement"));
    }

    #[test]
    fn the_close_of_a_fractional_position_after_a_rejected_fractional_limit_sell() {
        // The sleeve holds 3.4567 OLD, which is not in the file: the sell of the rule is a limit sell of all of it; the broker rejects it (a fraction);
        // then the 3 whole shares go with a limit sell and the part 0.4567 with ONE market day order.
        let b = broker();
        b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "3.4567", "filled_qty": "3.4567", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
        b.borrow_mut().positions.push(("OLD".into(), "3.4567".into()));
        b.borrow_mut().reject_fractional = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 10);
        // The posts: the rejected fractional sell 3.4567, the whole-share sell 3, the market part 0.4567; the fractional buy of AAA is rejected too.
        let p = posts(&b);
        let old: Vec<(&str, &str, &str)> = p.iter().filter(|o| o["symbol"] == "OLD").map(|o| (o["qty"].as_str().unwrap(), o["type"].as_str().unwrap(), o["client_order_id"].as_str().unwrap())).collect();
        assert_eq!(old.len(), 3, "{p:?}");
        assert_eq!((old[0].0, old[0].1), ("3.4567", "limit"));
        assert_eq!((old[1].0, old[1].1), ("3", "limit"));
        assert_eq!((old[2].0, old[2].1), ("0.4567", "market"));
        assert!(old[2].2.contains("-dcf-stocks-mpart-OLD-"), "the market part has its own id");
        assert!(p.iter().filter(|o| o["symbol"] == "OLD").all(|o| o["side"] == "sell"));
        assert!(!r.held.contains_key("OLD"), "closed: {:?}", r.held);
        let rules: Vec<String> = buf.lines().into_iter().filter(|v| v["kind"] == "targets_intent" && v["request"]["symbol"] == "OLD").map(|v| v["rule"].as_str().unwrap().to_string()).collect();
        assert!(rules[1].contains("whole-share fallback") && rules[2].contains("market close of the part"), "{rules:?}");
        // The part outside 09:35 to 15:55 waits; at the finish a part that did not close is an ALERT.
        let b = broker();
        b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "0.25", "filled_qty": "0.25", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
        b.borrow_mut().positions.push(("OLD".into(), "0.25".into()));
        b.borrow_mut().reject_fractional = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![], &buf);
        r.start(ms(T, 15, 50), &[], &BTreeSet::new()).unwrap();
        r.step(ms(T, 15, 50), &mut quotes(ms(T, 15, 50)));
        r.step(ms(T, 15, 56), &mut quotes(ms(T, 15, 56)));
        r.finish(ms(T, 15, 56));
        assert!(posts(&b).iter().all(|o| o["type"] != "market"), "no market order from 15:55");
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("a person closes it")));
    }

    #[test]
    fn the_start_keeps_the_g5_checks_the_reconcile_and_the_sleeve_cash() {
        // A position that no order of ours made: no start.
        let b = broker();
        b.borrow_mut().positions.push(("ZZZ".into(), "1".into()));
        let buf = Buf::default();
        assert!(run(&b, vec![target("AAA", 0.05)], &buf).start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("position not ours"));
        // The account daily loss stop: no start.
        let b = broker();
        b.borrow_mut().equity = 99_000.0;
        assert!(run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("account daily loss stop"));
        // The sleeves that run are not known (no order task was read): no start, with an account that has no loss.
        let mut r = run(&broker(), vec![target("AAA", 0.05)], &Buf::default());
        r.running_pct = None;
        assert_eq!(r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap_err(), paper::RUNNING_NOT_KNOWN);
        // The sleeve's own cash: a sleeve that holds 19,500 USD of BBB (bought today, so no sell of BBB today: one order a name a day) has 500 USD
        // of its own: the buy of 1,000 USD of AAA does not go, although the account has the cash. BBB is not in the file, so AAA waits for its sell.
        let b = broker();
        b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-22-dcf-stocks-targets-BBB-0001", "symbol": "BBB", "side": "buy", "status": "filled", "qty": "195", "filled_qty": "195", "filled_avg_price": "100", "submitted_at": "2027-03-22T13:40:00Z"}));
        b.borrow_mut().positions.push(("BBB".into(), "195".into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 10);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_note" && v["ticker"] == "AAA" && v["note"].as_str().unwrap().contains("the buy waits for the sell of BBB")), "{:?}", buf.lines());
        assert!(ordered(&b).iter().all(|n| n != "AAA"));
        // A kill file stops the run: the open orders are cancelled, the positions are kept.
        let dir = std::env::temp_dir().join(format!("fa-targets-kill-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let kill = dir.join("KILL");
        std::fs::write(&kill, "x").unwrap();
        let b = broker();
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![target("AAA", 0.05)], T, vec![kill]);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 5);
        assert!(posts(&b).is_empty());
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_stop"));
    }

    #[test]
    fn a_dry_run_sends_nothing_and_a_fractional_reject_text_is_recognized() {
        let b = broker();
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), false, Box::new(buf.clone()), 60, vec![target("AAA", 0.05)], T, vec![]);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 5);
        assert!(posts(&b).is_empty());
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_intent" && v["dry_run"] == true));
        assert!(is_fractional_reject("HTTP 422: {\"message\":\"fractional orders are not supported\"}"));
        assert!(!is_fractional_reject("HTTP 422: {\"message\":\"insufficient buying power\"}") && !is_fractional_reject("HTTP 500: fraction"));
    }

    #[test]
    fn fa_algo_close_of_the_dcf_sleeve_sells_the_held_units_and_after_a_reject_the_whole_shares_and_one_market_part() {
        let held = |b: &Rc<RefCell<Broker>>, q: &str| {
            b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": q, "filled_qty": q, "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
            b.borrow_mut().positions.push(("OLD".into(), q.into()));
        };
        // A person closes OLD (3.4567) on a day that is not an order day; the broker rejects the fractional limit sell.
        let b = broker();
        held(&b, "3.4567");
        b.borrow_mut().reject_fractional = true;
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into()], false);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        assert!(r.order_day.is_none());
        for k in 0..8 {
            let t = ms("2027-03-29", 10, 0) + k * 5_000;
            r.step(t, &mut quotes(t));
        }
        let p = posts(&b);
        assert_eq!(p.iter().map(|o| (o["qty"].as_str().unwrap(), o["type"].as_str().unwrap(), o["side"].as_str().unwrap())).collect::<Vec<_>>(), vec![("3.4567", "limit", "sell"), ("3", "limit", "sell"), ("0.4567", "market", "sell")]);
        assert!(p[0]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-close-OLD-") && p[1]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-close-OLD-") && p[2]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-mpart-OLD-"));
        assert!(r.person_close_done() && !r.held.contains_key("OLD"));
        // A kill file refuses it without --after-kill; with it the close goes and the journal records the flag.
        let dir = std::env::temp_dir().join(format!("fa-targets-close-kill-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let kill = dir.join("KILL");
        std::fs::write(&kill, "x").unwrap();
        let b = broker();
        held(&b, "2");
        assert!(TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(Buf::default()), 60, vec![], T, vec![kill.clone()]).with_person_close(vec!["OLD".into()], false).start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("--after-kill"));
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![kill]).with_person_close(vec!["OLD".into()], true);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..4 {
            let t = ms("2027-03-29", 10, 0) + k * 5_000;
            r.step(t, &mut quotes(t));
        }
        assert_eq!(posts(&b).len(), 1);
        assert!(buf.lines().iter().any(|v| v["kind"] == "paper_close_start" && v["after_kill"] == true && v["kill_file_present"] == true));
        // At the cap of the day (10 on a day that is not an order day): one closing order above the cap goes (`-closecap-`), a second one is refused.
        let b = broker();
        held(&b, "2");
        b.borrow_mut().positions.push(("NEW".into(), "1".into()));
        b.borrow_mut().orders.push(json!({"id": "x2", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-NEW-0002", "symbol": "NEW", "side": "buy", "status": "filled", "qty": "1", "filled_qty": "1", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
        for k in 1..=5 {
            b.borrow_mut().orders.push(json!({"id": format!("c{k}"), "client_order_id": format!("fa-2027-03-29-dcf-stocks-close-ZZZ-{:04}", k + 10), "symbol": "ZZZ", "side": "sell", "status": "canceled", "qty": "1", "filled_qty": "0", "submitted_at": "2027-03-29T14:00:00Z"}));
        }
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into(), "NEW".into()], false);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..10 {
            let t = ms("2027-03-29", 10, 0) + k * 5_000;
            r.step(t, &mut quotes(t));
        }
        let p = posts(&b);
        assert_eq!(p.len(), 1, "one closing order above the cap");
        assert!(p[0]["client_order_id"].as_str().unwrap().contains("-dcf-stocks-closecap-"));
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("a second one is refused")));
    }

    #[test]
    fn fa_algo_close_all_reads_the_held_names_from_the_ledger_of_the_broker_history_and_sells_at_most_the_held_units() {
        // No local file: the broker history alone. dcf-stocks holds 3 OLD (by its prefix); spy-a holds 1 SPY (another prefix: not this sleeve's).
        let b = broker();
        b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "symbol": "OLD", "side": "buy", "status": "filled", "qty": "3", "filled_qty": "3", "filled_avg_price": "100", "submitted_at": "2027-03-19T15:00:00Z"}));
        b.borrow_mut().orders.push(json!({"id": "x2", "client_order_id": "fa-2027-03-19-spy-a-demo-SPY-0001", "symbol": "SPY", "side": "buy", "status": "filled", "qty": "1", "filled_qty": "1", "filled_avg_price": "700", "submitted_at": "2027-03-19T15:00:00Z"}));
        b.borrow_mut().positions = vec![("OLD".into(), "3".into()), ("SPY".into(), "1".into())];
        let buf = Buf::default();
        // As `fa algo close --all`: the names are the held names of the ledger after the start.
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec![], false);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        assert_eq!(r.held.keys().cloned().collect::<Vec<_>>(), vec!["OLD".to_string()], "the sleeve's prefix only, from the broker history");
        let all: Vec<String> = r.held.keys().cloned().collect();
        let mut r = r.with_person_close(all, false);
        for k in 0..4 {
            let t = ms("2027-03-29", 10, 0) + k * 5_000;
            r.step(t, &mut quotes(t));
        }
        let p = posts(&b);
        assert_eq!(p.iter().map(|o| (o["symbol"].as_str().unwrap(), o["side"].as_str().unwrap(), o["qty"].as_str().unwrap())).collect::<Vec<_>>(), vec![("OLD", "sell", "3")], "at most the held units; never SPY");
        // A sell above the held units is refused (long only).
        r.held.insert("OLD".into(), 10_000);
        r.done_today.remove("OLD");
        let now = r.now_ms;
        r.quotes.insert("OLD".into(), (now - 100, 99.95, 100.05));
        r.send_order("OLD", true, 20_000, paper::CLOSE_ID, "test");
        assert_eq!(posts(&b).len(), 1);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("more than the sleeve holds")));
    }

    #[test]
    fn a_closecap_order_in_the_history_of_today_refuses_a_second_one() {
        // Invented: today (not an order day) the history has 5 closes and their 5 cancels (the cap of 10) and the one closing order above the cap
        // (an earlier `fa algo close`). A second `fa algo close` of OLD the same day sends nothing: control 4 permits one.
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "2", "2", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "2".into()));
        for k in 1..=5 {
            hist(&b, &format!("fa-2027-03-29-dcf-stocks-close-ZZZ-{:04}", k + 10), "ZZZ", "sell", "1", "0", "canceled", "0");
        }
        hist(&b, "fa-2027-03-29-dcf-stocks-closecap-ZZZ-0016", "ZZZ", "sell", "1", "0", "canceled", "0");
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into()], false);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        assert!(r.closecap_used, "restored from the broker history of today");
        loop_for(&mut r, ms("2027-03-29", 10, 0), 6);
        assert!(posts(&b).is_empty(), "{:?}", posts(&b));
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("a second one is refused")));
    }

    #[test]
    fn fa_algo_close_all_of_12_names_waits_for_the_6_a_minute_and_drops_no_name() {
        // Invented: 12 names of 2 shares; not an order day (the cap of a close is 10, then the one closing order above it). At 6 orders a minute the
        // close waits for the window: 9 closes and the one -closecap- order go (10 orders); the 11th and 12th are refused at the cap, never dropped
        // silently by the 6 a minute.
        let b = broker();
        let names: Vec<String> = (0..12).map(|k| format!("N{k:02}")).collect();
        for n in &names {
            b.borrow_mut().fractionable.insert(n.clone(), true);
            hist(&b, &format!("fa-2027-03-19-dcf-stocks-targets-{n}-0001"), n, "buy", "2", "2", "filled", "100");
            b.borrow_mut().positions.push((n.clone(), "2".into()));
        }
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(names.clone(), false);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms("2027-03-29", 10, 0), 120);
        let p = posts(&b);
        assert_eq!(p.len(), 10, "{:?}", p.iter().map(|o| o["client_order_id"].clone()).collect::<Vec<_>>());
        assert_eq!(p.iter().filter(|o| o["client_order_id"].as_str().unwrap().contains("-closecap-")).count(), 1);
        let refused: Vec<String> = buf.lines().iter().filter(|v| v["kind"] == "targets_refused").map(|v| v["ticker"].as_str().unwrap_or("").to_string()).collect();
        assert_eq!(refused.len(), 2, "the 2 names above the cap are refused with a line: {refused:?}");
    }

    #[test]
    fn fa_algo_close_all_of_5_names_on_order_day_0_sends_5_orders() {
        // Invented: the sleeve holds 2 shares of 5 names; today is the order day 0 of the targets of T; `fa algo close --all` (no plan, no targets).
        let b = broker();
        for n in ["AAA", "BBB", "CCC", "DDD", "EEE"] {
            b.borrow_mut().fractionable.insert(n.into(), true);
            hist(&b, &format!("fa-2027-03-19-dcf-stocks-targets-{n}-0001"), n, "buy", "2", "2", "filled", "100");
            b.borrow_mut().positions.push((n.into(), "2".into()));
        }
        let buf = Buf::default();
        let r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec![], false);
        let mut r = r;
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        assert_eq!(r.order_day, Some(0));
        let all: Vec<String> = r.held.keys().cloned().collect();
        let mut r = r.with_person_close(all, false);
        loop_for(&mut r, ms(T, 10, 0), 60);
        let p = posts(&b);
        assert_eq!(p.len(), 5, "one sell a name, inside max(the order-day cap, 10): {p:?}");
        assert!(p.iter().all(|o| o["side"] == "sell" && o["client_order_id"].as_str().unwrap().contains("-dcf-stocks-close-")), "no -closecap- order is needed: {p:?}");
    }

    fn hist(b: &Rc<RefCell<Broker>>, cid: &str, sym: &str, side: &str, qty: &str, filled: &str, status: &str, avg: &str) {
        let n = b.borrow().orders.len() + 1;
        b.borrow_mut().orders.push(json!({"id": format!("h{n}"), "client_order_id": cid, "symbol": sym, "side": side, "status": status, "qty": qty, "filled_qty": filled, "filled_avg_price": avg, "submitted_at": format!("{}T15:00:00Z", &cid[3..13])}));
    }

    #[test]
    fn a_dcf_sleeve_fall_of_10_percent_from_its_peak_or_2_percent_in_a_day_stops_it() {
        // Invented: 100 OLD bought at 100 (10,000 of a start capital of 20,000). The close of 2027-03-19 was 130 (P&L +3,000, a peak value of
        // 23,000); now OLD is 100 (P&L 0, value 20,000): 3,000 below the peak, at least 10% of it: no start.
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "100", "100", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "100".into()));
        b.borrow_mut().prices.insert("OLD".into(), 100.0);
        let closes = |c: f64| -> paper::DailyCloses { Box::new(move |_: &[String], _: &str, _: &str| Ok(vec![("OLD".to_string(), "2027-03-19".to_string(), c)])) };
        let mut r = run(&b, vec![target("OLD", 0.05)], &Buf::default()).with_closes(closes(130.0));
        let e = r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap_err();
        assert!(e.contains("a stop of sleeve dcf-stocks") && e.contains("its peak 23000.00"), "{e}");
        // The day stop: the close before was 105 (value 20,500; 2% is 410); the start sees 105; then the quote falls to 100 (value 20,000): stopped.
        b.borrow_mut().prices.insert("OLD".into(), 105.0);
        let buf = Buf::default();
        let mut r = run(&b, vec![target("OLD", 0.05)], &buf).with_closes(closes(105.0));
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..10 {
            let t = ms("2027-03-29", 10, 0) + k * 5_000;
            r.step(t, &mut |_s: &str| Ok((t - 500, 99.95, 100.05)));
        }
        assert!(r.failed.as_deref().is_some_and(|f| f.contains("the daily loss stop of sleeve dcf-stocks")), "{:?}", r.failed);
        let n = r.stop_numbers.clone().unwrap();
        assert_eq!((n.prev_value, n.value), (20_500.0, 20_000.0));
    }

    #[test]
    fn a_dcf_sleeve_fall_of_10_percent_from_a_peak_made_after_the_start_stops_it_in_the_run() {
        // The stops are checked with the account read, every 30 s (the steps here are 30 s apart). Invented: 100 OLD bought at 100; the close before was 100 (value 20,000 = the start capital, the peak at the start). In the run OLD
        // rises to 200 (value 30,000: a new peak), then falls to 169 (value 26,900): 3,100 below the peak, at least 10% of it, and far above the
        // value at the previous close (no daily loss): the drawdown branch alone stops the sleeve.
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "100", "100", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "100".into()));
        b.borrow_mut().prices.insert("OLD".into(), 100.0);
        let closes: paper::DailyCloses = Box::new(|_: &[String], _: &str, _: &str| Ok(vec![("OLD".to_string(), "2027-03-26".to_string(), 100.0)]));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("OLD", 0.05)], &buf).with_closes(closes);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..2 {
            let t = ms("2027-03-29", 10, 0) + k * 30_000;
            r.step(t, &mut |_s: &str| Ok((t - 500, 199.95, 200.05)));
        }
        assert!(r.failed.is_none(), "{:?}", r.failed);
        assert_eq!(r.stop_numbers.clone().unwrap().peak_value, 30_000.0);
        // 171: value 27,100, 2,900 below the peak: not yet.
        for k in 2..4 {
            let t = ms("2027-03-29", 10, 0) + k * 30_000;
            r.step(t, &mut |_s: &str| Ok((t - 500, 170.95, 171.05)));
        }
        assert!(r.failed.is_none(), "{:?}", r.failed);
        for k in 4..6 {
            let t = ms("2027-03-29", 10, 0) + k * 30_000;
            r.step(t, &mut |_s: &str| Ok((t - 500, 168.95, 169.05)));
        }
        assert!(r.failed.as_deref().is_some_and(|f| f.contains("the sleeve stop of dcf-stocks") && f.contains("its peak 30000.00")), "{:?}", r.failed);
        let n = r.stop_numbers.clone().unwrap();
        assert_eq!((n.prev_value, n.value, n.peak_value), (20_000.0, 26_900.0, 30_000.0));
    }

    #[test]
    fn the_cap_of_20_names_with_18_at_target_is_2_x_2_plus_4() {
        // Invented: 20 names at 5% of 20,000 (1,000 each); whole shares (no asset flag) at an ask of 100.05: 9 shares a name; 18 names hold 9.
        let b = broker();
        let names: Vec<String> = (0..20).map(|k| format!("N{k:02}")).collect();
        for n in &names {
            b.borrow_mut().fractionable.insert(n.clone(), false);
        }
        for n in names.iter().take(18) {
            hist(&b, &format!("fa-2027-03-19-dcf-stocks-targets-{n}-0001"), n, "buy", "9", "9", "filled", "100");
            b.borrow_mut().positions.push((n.clone(), "9".into()));
        }
        let buf = Buf::default();
        let mut r = run(&b, names.iter().map(|n| target(n, 0.05)).collect(), &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 25);
        assert_eq!(r.cap, 8, "2 names off target; failed {:?} quotes {}", r.failed, r.quotes.len());
        let p = posts(&b);
        assert_eq!(p.iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect::<BTreeSet<_>>(), BTreeSet::from(["N18".to_string(), "N19".to_string()]));
    }

    #[test]
    fn a_rejected_fractional_trim_sells_only_whole_shares_of_the_sell_quantity() {
        // AAA stays in the targets: the sleeve holds 15.5; its target at 100.05 is 9.995: the trim is a sell of 5.505. The broker rejects the
        // fractional limit sell: the whole 5 shares go with a limit sell; no market order; the rest of the position stays.
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-AAA-0001", "AAA", "buy", "15.5", "15.5", "filled", "100");
        b.borrow_mut().positions.push(("AAA".into(), "15.5".into()));
        b.borrow_mut().reject_fractional = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 10);
        let p = posts(&b);
        assert_eq!(p.iter().map(|o| (o["qty"].as_str().unwrap(), o["type"].as_str().unwrap(), o["side"].as_str().unwrap())).collect::<Vec<_>>(), vec![("5.5050", "limit", "sell"), ("5", "limit", "sell")]);
        assert_eq!(r.held.get("AAA"), Some(&105_000), "10.5 stay");
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_intent" && v["rule"].as_str().unwrap().contains("fractional trim")));
        // A sell above the held units is refused (long only), also in the rule path.
        let now = r.now_ms;
        r.quotes.insert("AAA".into(), (now - 100, 99.95, 100.05));
        r.done_today.remove("AAA");
        r.send_order("AAA", true, 200_000, RULE_ID, "test");
        assert_eq!(posts(&b).len(), 2);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("more than the sleeve holds")));
    }

    #[test]
    fn an_extra_day_takes_the_remaining_quantity_of_the_order_day_and_never_sizes_again() {
        // The order day 2027-03-22: a buy of 9.995 AAA filled 5 (then cancelled). On the extra day 2027-03-23 the ask is 50: a new sizing would
        // buy 19.99; the extra day buys the remaining 4.995 of the order day's plan. BBB (not held, no order on the order day) gets nothing: it is
        // never retried, and the end of the day has an ALERT for it (gate cycle 2).
        let b = broker();
        hist(&b, "fa-2027-03-22-dcf-stocks-targets-AAA-0001", "AAA", "buy", "9.995", "5", "canceled", "100");
        b.borrow_mut().positions.push(("AAA".into(), "5".into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &buf);
        let lines = r.start(ms("2027-03-23", 10, 0), &[], &BTreeSet::new()).unwrap();
        assert!(lines[0].contains("extra day 1") && r.cap == 6, "{lines:?}");
        for k in 0..10 {
            let t = ms("2027-03-23", 10, 0) + k * 5_000;
            r.step(t, &mut |_s: &str| Ok((t - 500, 49.95, 50.05)));
        }
        let p = posts(&b);
        assert_eq!(p.iter().map(|o| (o["symbol"].as_str().unwrap(), o["qty"].as_str().unwrap())).collect::<Vec<_>>(), vec![("AAA", "4.9950")]);
        r.finish(ms("2027-03-23", 15, 55));
        let alerts: Vec<String> = buf.lines().iter().filter(|v| v["kind"] == "targets_alert").map(|v| v["alert"].as_str().unwrap().to_string()).collect();
        assert!(alerts.iter().any(|a| a.starts_with("ALERT: BBB: no order of the rule on the order day 2027-03-22") && a.contains("day 1 of 3") && a.contains("not retried")), "{alerts:?}");
        assert!(alerts.iter().all(|a| !a.starts_with("ALERT: AAA")), "AAA had an order on the order day: {alerts:?}");
    }

    #[test]
    fn a_fill_in_the_run_moves_the_own_cash_and_the_stop_numbers() {
        // Invented: an empty sleeve on the order day; the file has AAA at 5%; the broker fills the buy of 9.995 at 100 at once.
        let b = broker();
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        let (cap, cash0) = (r.start_capital, r.cash_all);
        assert_eq!(cash0, 0.0);
        loop_for(&mut r, ms(T, 10, 0), 10);
        assert_eq!(r.held.get("AAA"), Some(&99_950));
        assert!((r.cash_all - -999.5).abs() < 1e-9, "the cash flow of the fill: -9.995 x 100 = {}", r.cash_all);
        // The own cash of the next buy is the start capital plus the cash flows (no open buy left).
        assert!((cap + r.cash_all - (cap - 999.5)).abs() < 1e-9);
        // AAA falls to 90: the value is the start capital - 999.5 + 9.995 x 90 = the start capital - 99.95.
        let now = r.now_ms;
        r.quotes.insert("AAA".into(), (now, 89.95, 90.05));
        assert!(r.sleeve_stop_now().is_none());
        let n = r.stop_numbers.clone().unwrap();
        assert!((n.value - (cap - 99.95)).abs() < 1e-6, "{n:?}");
    }

    #[test]
    fn a_fill_with_no_fill_price_and_no_mark_fails_closed_with_an_alert() {
        // Invented: the buy of AAA is sent and not filled; then the broker reports it filled with no `filled_avg_price`, and the run has no mark.
        let b = broker();
        b.borrow_mut().fill = false;
        b.borrow_mut().no_avg = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 3);
        assert_eq!(posts(&b).len(), 1);
        {
            let mut bb = b.borrow_mut();
            let o = bb.orders.last_mut().unwrap();
            o["status"] = json!("filled");
            o["filled_qty"] = o["qty"].clone();
        }
        r.quotes.clear();
        r.fill_prices.clear();
        r.last_poll_ms = 0;
        let t = ms(T, 10, 1);
        r.step(t, &mut |_s: &str| Err("no quote".into()));
        assert_eq!(r.held.get("AAA"), Some(&99_950), "the position follows the broker");
        assert_eq!(r.cash_all, 0.0, "never a price of 0");
        assert!(r.failed.as_deref().is_some_and(|f| f.contains("no fill price and no mark")), "{:?}", r.failed);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("ALERT: AAA: a fill of 9.9950 with no fill price and no mark")));
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_fill" && v["ticker"] == "AAA" && v["filled"] == "9.9950" && v["price"].is_null()), "the journal has the fill");
        // A sell with no price and no mark that closes the position: the 0 entry leaves the ledger.
        r.failed = None;
        r.open.clear();
        r.open.push(TOrd { cid: "c".into(), id: "x".into(), ticker: "AAA".into(), sell: true, units: 99_950, status: "new".into(), filled: 0, sent_ms: 0, cancel_sent: false });
        r.update(0, &json!({"filled_qty": "9.995", "status": "filled"}));
        assert!(!r.held.contains_key("AAA"), "{:?}", r.held);
    }

    #[test]
    fn a_name_whose_fractional_order_and_whole_share_fallback_both_fail_is_not_ordered_on_day_0() {
        // Invented: the order day; the broker rejects the fractional buy of AAA, and the whole-share fallback is refused too (the broker answers 403
        // to it). AAA got no accepted order: it is not in the ordered set, so the end of the day has its ALERT.
        let b = broker();
        b.borrow_mut().reject_fractional = true;
        b.borrow_mut().reject_whole = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 10);
        assert_eq!(posts(&b).iter().map(|o| o["qty"].as_str().unwrap().to_string()).collect::<Vec<_>>(), vec!["9.9950", "9"], "the fractional order and its whole-share fallback were sent; both were refused");
        assert!(!r.day0_ordered.contains("AAA"), "{:?}", r.day0_ordered);
        r.finish(ms(T, 15, 55));
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().starts_with("ALERT: AAA: no order of the rule on the order day")));
    }

    #[test]
    fn a_target_name_with_no_order_on_the_order_day_gets_an_alert_at_the_end_of_the_day() {
        // Invented: the order day of AAA, BBB and CCC; the quote of BBB has a spread of 20% (no trade that day), so BBB gets no order.
        let b = broker();
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05), target("CCC", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..40 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut |s: &str| Ok(if s == "BBB" { (t - 500, 90.0, 110.0) } else if s == "CCC" { (t - 500, 299.95, 300.05) } else { (t - 500, 99.95, 100.05) }));
        }
        let mut got: Vec<String> = posts(&b).iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect();
        got.sort();
        assert_eq!(got, vec!["AAA", "CCC"]);
        r.finish(ms(T, 15, 55));
        let alerts: Vec<String> = buf.lines().iter().filter(|v| v["kind"] == "targets_alert").map(|v| v["alert"].as_str().unwrap().to_string()).collect();
        assert_eq!(alerts.iter().filter(|a| a.contains("no order of the rule on the order day")).count(), 1, "{alerts:?}");
        assert!(alerts.iter().any(|a| a.starts_with("ALERT: BBB: no order of the rule on the order day 2027-03-22") && a.contains("day 0 of 3")), "{alerts:?}");
    }

    #[test]
    fn an_http_429_is_an_api_error_and_each_call_is_journalled() {
        let b = broker();
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_call" && v["path"] == "/v2/account" && v["ok"] == true), "control 7");
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_call_intent" && v["path"] == "/v2/account"), "control 7: the intent before the call");
        b.borrow_mut().status_all = Some(429);
        loop_for(&mut r, ms(T, 10, 0), 20);
        assert!(r.failed.as_deref().is_some_and(|f| f.contains("3 API errors in a row")), "{:?}", r.failed);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_call" && v["ok"] == false && v["error"].as_str().unwrap().contains("HTTP 429")));
    }

    #[test]
    fn at_most_six_orders_a_minute_in_the_targets_run() {
        let b = broker();
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        let t0 = ms(T, 10, 0);
        r.sent_ms = (0..6).map(|k| t0 + k).collect();
        loop_for(&mut r, t0, 8);
        assert!(posts(&b).is_empty(), "6 orders in the last minute: no 7th");
        loop_for(&mut r, t0 + 61_000, 8);
        assert_eq!(posts(&b).len(), 1);
    }

    #[test]
    fn the_sleeve_cash_is_the_capital_plus_the_cash_flows_so_a_loss_is_not_cash() {
        // 195 BBB bought today at 100 (19,500 of the capital 20,000); now BBB is 5, below its target of 1,000 USD, so no sell is open. Marked positions
        // would leave 20,000 - 975 = 19,025 "cash"; the cash flows leave 500: the buy of 1,000 USD of AAA is refused.
        let b = broker();
        hist(&b, "fa-2027-03-22-dcf-stocks-targets-BBB-0001", "BBB", "buy", "195", "195", "filled", "100");
        b.borrow_mut().positions.push(("BBB".into(), "195".into()));
        b.borrow_mut().prices.insert("BBB".into(), 5.0);
        let closes: paper::DailyCloses = Box::new(|_: &[String], _: &str, _: &str| Ok(vec![]));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &buf).with_closes(closes);
        // The fall of BBB is itself a stop: this test looks at the cash only, so the stops of the start are not read here.
        let _ = r.start(ms(T, 10, 0), &[], &BTreeSet::new());
        r.prev_close_value = 0.0;
        r.peak_pnl = -1e9;
        r.failed = None;
        r.stopped = false;
        if r.order_day.is_none() {
            r.order_day = Some(0);
        }
        for k in 0..10 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut |s: &str| Ok((t - 500, if s == "BBB" { 4.99 } else { 99.95 }, if s == "BBB" { 5.01 } else { 100.05 })));
        }
        assert!(posts(&b).is_empty());
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["reason"].as_str().unwrap().contains("the sleeve's own cash")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_refused").collect::<Vec<_>>());
    }

    #[test]
    fn a_close_part_that_does_not_close_after_a_send_is_an_alert() {
        // OLD 3.4567 leaves the targets; the fractional sell is rejected; the whole 3 fill; the market part is sent and does not fill (cancelled).
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "3.4567", "3.4567", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "3.4567".into()));
        b.borrow_mut().reject_fractional = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..2 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut quotes(t));
        }
        b.borrow_mut().fill = false;
        loop_for(&mut r, ms(T, 10, 0) + 10_000, 12);
        assert!(posts(&b).iter().any(|o| o["type"] == "market"), "the market part was sent");
        r.finish(ms(T, 15, 55));
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("did not close")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_alert").collect::<Vec<_>>());
    }

    #[test]
    fn a_person_close_counts_its_steps_in_the_cap_and_the_closecap_exception_is_one_order() {
        // At the cap of a day that is not an order day (10: 5 orders and 5 cancels), a person closes OLD 2.5: the one closing order above the cap
        // goes (`-closecap-`); the broker rejects it as fractional; the whole-share step would pass the cap: it is refused and an ALERT says so.
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "2.5", "2.5", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "2.5".into()));
        for k in 1..=5 {
            hist(&b, &format!("fa-2027-03-29-dcf-stocks-close-ZZZ-{:04}", k + 10), "ZZZ", "sell", "1", "0", "canceled", "0");
        }
        b.borrow_mut().reject_fractional = true;
        let buf = Buf::default();
        let mut r = TargetsRun::new(Box::new(Mock(b.clone())), true, Box::new(buf.clone()), 60, vec![], T, vec![]).with_person_close(vec!["OLD".into()], false);
        r.start(ms("2027-03-29", 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..6 {
            let t = ms("2027-03-29", 10, 0) + k * 5_000;
            r.step(t, &mut quotes(t));
        }
        let p = posts(&b);
        assert_eq!(p.len(), 1, "only the one closing order above the cap: {p:?}");
        assert!(p[0]["client_order_id"].as_str().unwrap().contains("-closecap-"));
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().contains("cannot go on")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_alert").collect::<Vec<_>>());
    }
    // ---------------------------------------------------------------- control 4, item 2: the stop of a day holds across containers

    fn markers(b: &Rc<RefCell<Broker>>) -> Vec<String> {
        b.borrow().markers.list.iter().map(|x| x.0.clone()).collect()
    }

    #[test]
    fn a_daily_loss_stop_in_container_1_holds_the_sleeve_in_a_fresh_container_2_on_the_same_day_and_not_on_the_next_day() {
        // The case of 2026-12-10, with invented values: 100 OLD bought at 100; the close before was 105 (value 20,500; 2% is 410).
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "100", "100", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "100".into()));
        b.borrow_mut().prices.insert("OLD".into(), 105.0);
        let closes = || -> paper::DailyCloses { Box::new(|_: &[String], _: &str, _: &str| Ok(vec![("OLD".to_string(), "2027-03-26".to_string(), 105.0)])) };
        const D: &str = "2027-03-29";
        // Container 1: the quote falls to 100 (value 20,000): the daily loss stop; the stop writes the marker of the sleeve.
        let buf = Buf::default();
        let mut r = run(&b, vec![target("OLD", 0.05)], &buf).with_closes(closes());
        r.start(ms(D, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..10 {
            let t = ms(D, 11, 49) + k * 5_000;
            r.step(t, &mut |_s: &str| Ok((t - 500, 99.95, 100.05)));
        }
        let why = r.failed.clone().unwrap();
        assert!(why.contains("the daily loss stop of sleeve dcf-stocks"), "{why}");
        r.stop(&why);
        assert_eq!(markers(&b), vec!["fa-stop-dcf-stocks-2027-03-29".to_string()]);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_stop_marker"));
        // Container 2 (a new run, no journal), the quote back at 105 (no stop now): the marker refuses the start, and nothing is sent.
        let n = b.borrow().log.len();
        let buf2 = Buf::default();
        let mut r2 = run(&b, vec![target("OLD", 0.05)], &buf2).with_closes(closes());
        let e = r2.start(ms(D, 13, 45), &[], &BTreeSet::new()).unwrap_err();
        assert!(e.contains("a stop of dcf-stocks at 12:00:00 New York today (marker fa-stop-dcf-stocks-2027-03-29) holds sleeve dcf-stocks"), "{e}");
        assert!(b.borrow().log[n..].iter().all(|x| x.0 == Method::Get), "only reads: {:?}", &b.borrow().log[n..]);
        // A close by a person may run after the stop (a note).
        let mut rp = run(&b, vec![], &Buf::default()).with_closes(closes()).with_person_close(vec!["OLD".into()], false);
        assert!(rp.start(ms(D, 14, 0), &[], &BTreeSet::new()).is_ok());
        // The next New York day starts clean.
        let mut r3 = run(&b, vec![target("OLD", 0.05)], &Buf::default()).with_closes(closes());
        assert!(r3.start(ms("2027-03-30", 10, 0), &[], &BTreeSet::new()).is_ok());
        // The markers not readable: no start.
        b.borrow_mut().markers.get_fails = true;
        let mut r4 = run(&b, vec![target("OLD", 0.05)], &Buf::default()).with_closes(closes());
        assert!(r4.start(ms("2027-03-30", 10, 0), &[], &BTreeSet::new()).unwrap_err().contains("the stop markers are not readable"));
    }

    #[test]
    fn an_account_stop_writes_the_account_marker_and_a_marker_of_another_sleeve_does_not_hold_this_one() {
        // A marker of spy-a of today: the dcf sleeve starts.
        let b = broker();
        b.borrow_mut().markers.list.push(("fa-stop-spy-a-2027-03-22".into(), "2027-03-22T14:00:00Z".into()));
        assert!(run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 0), &[], &BTreeSet::new()).is_ok());
        // The account daily loss stop at the start: the account marker is written, so that every sleeve stops for the day.
        b.borrow_mut().equity = 98_000.0;
        let e = run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 5), &[], &BTreeSet::new()).unwrap_err();
        assert!(e.contains("account daily loss stop"), "{e}");
        assert_eq!(markers(&b), vec!["fa-stop-spy-a-2027-03-22".to_string(), "fa-stop-account-2027-03-22".to_string()]);
        b.borrow_mut().equity = 100_000.0;
        let e = run(&b, vec![target("AAA", 0.05)], &Buf::default()).start(ms(T, 10, 10), &[], &BTreeSet::new()).unwrap_err();
        assert!(e.contains("a stop of account") && e.contains("holds sleeve dcf-stocks"), "{e}");
    }

    #[test]
    fn a_failed_marker_write_of_the_dcf_run_gives_the_alert_line_and_the_run_stays_stopped() {
        let b = broker();
        b.borrow_mut().markers.post_fails = true;
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        r.stop_scope = Some(paper::SLEEVE_DCF.into());
        r.failed = Some("the daily loss stop of sleeve dcf-stocks (a test)".into());
        r.stop("the daily loss stop of sleeve dcf-stocks (a test)");
        assert_eq!(b.borrow().markers.posts, paper::STOP_MARKER_TRIES);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_alert" && v["alert"].as_str().unwrap().starts_with("ALERT STOP MARKER NOT WRITTEN dcf-stocks 2027-03-22 10:00:00")), "{:?}", buf.lines().iter().filter(|v| v["kind"] == "targets_alert").collect::<Vec<_>>());
        for k in 0..5 {
            let t = ms(T, 10, 1) + k * 5_000;
            r.step(t, &mut quotes(t));
        }
        assert!(posts(&b).is_empty(), "no order after the stop");
    }

    fn alerts_of(buf: &Buf) -> Vec<String> {
        buf.lines().iter().filter(|v| v["kind"] == "targets_alert").map(|v| v["alert"].as_str().unwrap().to_string()).collect()
    }

    fn refusals(buf: &Buf) -> Vec<String> {
        buf.lines().iter().filter(|v| v["kind"] == "targets_refused").map(|v| v["reason"].as_str().unwrap().to_string()).collect()
    }

    fn ordered(b: &Rc<RefCell<Broker>>) -> Vec<String> {
        let mut v: Vec<String> = posts(b).iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn the_asset_read_of_a_class_share_asks_the_dot_form_and_keeps_the_answer_under_the_store_name() {
        let b = broker();
        b.borrow_mut().fractionable.insert("BF.B".into(), true);
        let mut r = run(&b, vec![target("BF-B", 0.05)], &Buf::default());
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        let assets: Vec<String> = b.borrow().log.iter().filter(|x| x.1.contains("/v2/assets/")).map(|x| x.1.rsplit('/').next().unwrap().to_string()).collect();
        assert_eq!(assets, ["BF.B"]);
        assert!(r.facts["BF-B"].is_some_and(|f| f.fractionable), "{:?}", r.facts);
    }

    /// The quote of `bad` is one-sided (the error text of `parse_latest_quote` for an ask of 0), the others are good.
    fn quotes_but(at: i64, bad: &'static [&'static str]) -> impl FnMut(&str) -> Result<(i64, f64, f64), String> {
        move |s: &str| if bad.contains(&s) { Err("bad quote: bid 99.9, ask 0".into()) } else { quotes(at)(s) }
    }

    #[test]
    fn a_one_sided_quote_of_a_held_name_and_of_a_new_name_does_not_block_the_order_day() {
        // OLD is held and not in the file (a sell, first in the plan); VVV is a new name of the file. Both quotes have ask 0.
        let b = broker();
        b.borrow_mut().fractionable.insert("VVV".into(), true);
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "3", "3", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "3".into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05), target("VVV", 0.05), target("CCC", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..30 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut quotes_but(t, &["OLD", "VVV"]));
        }
        assert_eq!(r.cap, 12, "2 x 4 names off target (OLD, AAA, VVV, CCC) + 4");
        assert_eq!(ordered(&b), ["AAA", "CCC"]);
        assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
        // The quotes come back: the sell of OLD and the buy of VVV go.
        loop_for(&mut r, ms(T, 10, 10), 20);
        assert_eq!(ordered(&b), ["AAA", "CCC", "OLD", "VVV"]);
    }

    #[test]
    fn a_buy_ahead_of_a_sell_with_no_quote_counts_the_unsold_name_at_its_full_value() {
        // Invented: the sleeve capital is 20,000 USD. OLD (not in the file, no usable quote) was bought at 100. A buy of AAA is 9.9950 x 100.05 = 1,000.00 USD.
        let day = |old: &str, px: &str| {
            let b = broker();
            hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", old, old, "filled", px);
            b.borrow_mut().positions.push(("OLD".into(), old.into()));
            let buf = Buf::default();
            let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
            r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
            for k in 0..20 {
                let t = ms(T, 10, 0) + k * 5_000;
                r.step(t, &mut quotes_but(t, &["OLD"]));
            }
            (b, buf, r)
        };
        let notes = |buf: &Buf| buf.lines().iter().filter(|v| v["kind"] == "targets_note" && v["note"].as_str().unwrap().contains("the buy waits for the sell of OLD")).count();
        // OLD at 19,000 USD: 19,000 plus 1,000 is inside 20,000, so AAA goes ahead of the sell.
        let (b, buf, _) = day("190", "100");
        assert_eq!((ordered(&b), notes(&buf)), (vec!["AAA".to_string()], 0));
        // OLD at 19,100 USD: AAA does not fit. It waits, with one journal line and no refusal.
        let (b, buf, mut r) = day("191", "100");
        assert_eq!((ordered(&b), notes(&buf)), (vec![], 1));
        assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
        // The quote of OLD comes back: the sell goes first, then AAA gets its order on the same day.
        loop_for(&mut r, ms(T, 10, 10), 20);
        assert_eq!(posts(&b).iter().map(|o| o["symbol"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["OLD", "AAA"]);
        // The gross alone: 150 OLD bought at 100 (own cash 5,000 USD) with an old quote at 130: 19,500 plus 1,000 is over 20,000. At 120 AAA goes.
        for (px, want) in [(130.0, vec![]), (120.0, vec!["AAA".to_string()])] {
            let b = broker();
            hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "150", "150", "filled", "100");
            b.borrow_mut().positions.push(("OLD".into(), "150".into()));
            let buf = Buf::default();
            let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
            r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
            for k in 0..20 {
                let t = ms(T, 10, 0) + k * 5_000;
                r.step(t, &mut |s: &str| if s == "OLD" { Ok((t - 60_000, px, px)) } else { quotes(t)(s) });
            }
            assert_eq!((ordered(&b), notes(&buf)), (want.clone(), usize::from(want.is_empty())), "{px}");
        }
    }

    #[test]
    fn a_buy_after_a_refused_sell_counts_the_unsold_name_at_its_full_value() {
        // Invented: capital 20,000 USD; 150 OLD (not in the file) bought at 100, so the own cash is 5,000 USD. AAA is a buy of 1,000 USD.
        // OLD has a fresh quote with a mid of 130 and a spread of 20%: its sell is refused for the day. 19,500 + 1,000 is over 20,000.
        for (mid, want) in [(130.0, vec![]), (120.0, vec!["AAA".to_string()])] {
            let b = broker();
            hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "150", "150", "filled", "100");
            b.borrow_mut().positions.push(("OLD".into(), "150".into()));
            let buf = Buf::default();
            let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
            r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
            for k in 0..20 {
                let t = ms(T, 10, 0) + k * 5_000;
                r.step(t, &mut |s: &str| if s == "OLD" { Ok((t - 500, mid * 0.9, mid * 1.1)) } else { quotes(t)(s) });
            }
            assert!(refusals(&buf).iter().any(|x| x.contains("spread")), "{:?}", refusals(&buf));
            assert_eq!(ordered(&b), want, "{mid}");
        }
    }

    #[test]
    fn an_old_quote_of_a_name_to_sell_does_not_hold_the_other_orders() {
        let b = broker();
        hist(&b, "fa-2027-03-19-dcf-stocks-targets-OLD-0001", "OLD", "buy", "3", "3", "filled", "100");
        b.borrow_mut().positions.push(("OLD".into(), "3".into()));
        let mut r = run(&b, vec![target("AAA", 0.05)], &Buf::default());
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..10 {
            let t = ms(T, 10, 0) + k * 5_000;
            r.step(t, &mut |s: &str| Ok((if s == "OLD" { t - 60_000 } else { t - 500 }, 99.95, 100.05)));
        }
        assert_eq!(ordered(&b), ["AAA"]);
    }

    #[test]
    fn a_one_sided_quote_on_an_extra_day_does_not_hold_the_other_remaining_names() {
        let b = broker();
        for (k, n) in ["AAA", "BBB"].iter().enumerate() {
            hist(&b, &format!("fa-2027-03-22-dcf-stocks-targets-{n}-000{k}"), n, "buy", "5", "0", "canceled", "100");
        }
        let mut r = run(&b, vec![target("AAA", 0.05), target("BBB", 0.05)], &Buf::default());
        r.start(ms("2027-03-23", 10, 0), &[], &BTreeSet::new()).unwrap();
        for k in 0..10 {
            let t = ms("2027-03-23", 10, 0) + k * 5_000;
            r.step(t, &mut quotes_but(t, &["AAA"]));
        }
        assert_eq!(ordered(&b), ["BBB"]);
    }

    #[test]
    fn a_full_request_budget_delays_a_buy_and_never_refuses_it() {
        let b = broker();
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        let t0 = ms(T, 10, 2);
        r.budget = Budget::new(60);
        // One name is asked for first, then 59 requests fill the minute: room for none or for one, never for the account and the order.
        r.asked.insert("AAA".into());
        r.quotes.insert("AAA".into(), (t0, 99.95, 100.05));
        (0..59).for_each(|_| r.budget.force(t0));
        r.step(t0, &mut quotes(t0));
        assert!(posts(&b).is_empty() && refusals(&buf).is_empty(), "{:?}", refusals(&buf));
        loop_for(&mut r, t0 + 61_000, 2);
        assert_eq!(ordered(&b), ["AAA"]);
        assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
    }

    #[test]
    fn quote_reads_that_fill_the_budget_leave_room_for_the_account_and_the_order() {
        // 10 requests a minute and 12 quote reads a minute asked for, and 12 names (more than the minute holds): the account first, then the quotes.
        let b = broker();
        let names: Vec<String> = (0..12).map(|k| format!("N{k:02}")).collect();
        for n in &names {
            b.borrow_mut().fractionable.insert(n.clone(), true);
        }
        let buf = Buf::default();
        let mut r = run(&b, names.iter().map(|n| target(n, 0.05)).collect(), &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        r.budget = Budget::new(10);
        loop_for(&mut r, ms(T, 10, 2), 600);
        assert_eq!(ordered(&b), names);
        assert!(refusals(&buf).is_empty(), "{:?}", refusals(&buf));
        assert!(r.failed.is_none(), "{:?}", r.failed);
    }

    #[test]
    fn the_alert_of_no_order_on_the_order_day_waits_for_the_end_of_the_day() {
        // Two chunks of one order day; the spread of BBB is 20%.
        let wide = |t: i64| move |s: &str| Ok(if s == "BBB" { (t - 500, 90.0, 110.0) } else { (t - 500, 99.95, 100.05) });
        let b = broker();
        let targets = || vec![target("AAA", 0.05), target("BBB", 0.05)];
        let chunk = |from: i64, end: i64| {
            let buf = Buf::default();
            let mut r = run(&b, targets(), &buf);
            r.start(from, &[], &BTreeSet::new()).unwrap();
            for k in 0..20 {
                let t = from + k * 5_000;
                r.step(t, &mut wide(t));
            }
            r.finish(end);
            alerts_of(&buf).into_iter().filter(|a| a.contains("no order of the rule on the order day")).collect::<Vec<_>>()
        };
        assert_eq!(chunk(ms(T, 10, 0), ms(T, 10, 9)), Vec::<String>::new());
        let last = chunk(ms(T, 15, 46), ms(T, 15, 55));
        assert_eq!(last.len(), 1, "{last:?}");
        assert!(last[0].starts_with("ALERT: BBB: no order of the rule on the order day 2027-03-22"), "{last:?}");
        // An extra day writes it at the end of each run.
        let extra = chunk(ms("2027-03-23", 10, 0), ms("2027-03-23", 10, 9));
        assert!(extra.len() == 1 && extra[0].contains("day 1 of 3"), "{extra:?}");
    }

    #[test]
    fn a_stop_on_the_order_day_ends_the_day_and_writes_the_alert_at_once() {
        let b = broker();
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        r.stop_scope = Some(paper::SLEEVE_DCF.into());
        r.stop("the daily loss stop of sleeve dcf-stocks (a test)");
        r.finish(ms(T, 10, 5));
        assert!(alerts_of(&buf).iter().any(|a| a.starts_with("ALERT: AAA: no order of the rule")), "{:?}", alerts_of(&buf));
    }

    #[test]
    fn an_error_that_ends_the_run_early_on_the_order_day_writes_the_alert() {
        // Quality and Risk, gate of pull request 679: an error is no stop of control 4 (no scope), and the run ends before the end of the day.
        let b = broker();
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        r.failed = Some("an error of the run (a test)".into());
        r.stop("an error of the run (a test)");
        assert!(r.stop_scope.is_none());
        r.finish(ms(T, 10, 5));
        assert!(alerts_of(&buf).iter().any(|a| a.starts_with("ALERT: AAA: no order of the rule")), "{:?}", alerts_of(&buf));
    }
}
