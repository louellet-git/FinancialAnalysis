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
/// The requests of the minute budget that one buy needs (the account read and the order). The quote reads leave them free (the account first, then
/// the quotes), and an order action waits while the budget has less.
const ORDER_REQUESTS: usize = 2;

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
        if let Some(why) = paper::account_loss_stop(&acct).filter(|_| self.person.is_none()) {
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
                if let Some(why) = paper::account_loss_stop(&a).filter(|_| self.person.is_none()) {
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
            match self.get("/v2/account").and_then(|v| paper::parse_paper_account(&v)) {
                Ok(a) if value <= a.cash => {}
                Ok(a) => return refuse(self, format!("no margin: {value:.2} USD is over the cash of the account {:.2} USD", a.cash), true),
                Err(e) => return refuse(self, format!("the cash of the account is not known ({e})"), false),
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
#[path = "targets_run_tests.rs"]
mod tests;
