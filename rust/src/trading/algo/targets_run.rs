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
    pub orders_today: usize,
    pub cap: usize,
    pub order_day: Option<i32>,
    capital: f64,
    open: Vec<TOrd>,
    counter: usize,
    quotes: BTreeMap<String, (i64, f64, f64)>,
    turn: usize,
    now_ms: i64,
    window: Window,
    pub failed: Option<String>,
    api_errors: usize,
    kill: Vec<PathBuf>,
    /// The 6 g close of a fractional position after a rejected fractional limit sell: the steps still to send.
    pending_close: Vec<(String, CloseStep)>,
    sent_ms: VecDeque<i64>,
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
            orders_today: 0,
            cap: 0,
            order_day: None,
            capital: 0.0,
            open: vec![],
            counter: 0,
            quotes: BTreeMap::new(),
            turn: 0,
            now_ms: 0,
            window: paper::window_for(16 * 3600),
            failed: None,
            api_errors: 0,
            kill,
            pending_close: vec![],
            sent_ms: VecDeque::new(),
            person: None,
            done_today_close: BTreeSet::new(),
            closecap_used: false,
            whole_today: false,
            fallback_names: BTreeSet::new(),
            fill_prices: BTreeMap::new(),
            last_account_ms: 0,
            last_poll_ms: 0,
            stopped: false,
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
        let out = match self.tr.send(method, &paper::paper_url(path)?, body) {
            Err(e) => Err(format!("transport: {}", e.chars().take(200).collect::<String>())),
            Ok(r) if (200..300).contains(&r.status) => if r.body.trim().is_empty() { Ok(Value::Null) } else { serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string()) },
            Ok(r) => Err(format!("HTTP {}: {}", r.status, paper::strip_account_numbers(&r.body.chars().take(200).collect::<String>()))),
        };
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
        if let Some(why) = paper::account_loss_stop(&acct).filter(|_| self.person.is_none()) {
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
                if paper::is_close_cap_id(cid, paper::SLEEVE_DCF) {
                    self.closecap_used = true;
                }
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
            let f = self.get(&format!("/v2/assets/{n}")).and_then(|v| targets::parse_asset(&v));
            if let Err(e) = &f {
                self.log(json!({"kind": "targets_note", "ticker": n, "note": format!("the asset flags are not readable ({e}): whole shares (fail closed)")}));
            }
            self.facts.insert(n, f.ok());
        }
        self.order_day = targets::order_day(&self.tdate, &today);
        let mut all_names: BTreeSet<String> = self.targets.iter().map(|t| t.ticker.clone()).collect();
        all_names.extend(self.held.keys().cloned());
        self.cap = if self.order_day.is_some() { targets::order_day_cap(all_names.len()) } else { 0 };
        let line = match self.order_day {
            Some(k) => format!("an order day of the targets of {} (day {k} of {}): the cap is {} (2 x {} names + 4, at most {})", self.tdate, targets::EXTRA_ORDER_DAYS, self.cap, all_names.len(), targets::CAP_MAX),
            None => format!("not an order day of the targets of {}: no new order today (cancels, stop actions and fa algo close only)", self.tdate),
        };
        if let Some((names, after_kill)) = self.person.clone() {
            self.log(json!({"kind": "paper_close_start", "names": names, "after_kill": after_kill, "kill_file_present": self.kill_present(), "dry_run": !self.send}));
            if self.kill_present() && !after_kill {
                return Err("a kill file exists: a close by a person after a kill needs --after-kill".into());
            }
        }
        self.log(json!({"kind": "targets_start", "targets_date": self.tdate, "send": self.send, "order_day": self.order_day, "cap": self.cap, "orders_today": self.orders_today, "sleeve_capital": self.capital, "held": self.held.iter().map(|(s, u)| (s.clone(), paper::fmt_units(*u))).collect::<BTreeMap<_, _>>(), "whole_share_names": self.whole_names}));
        Ok(vec![line, format!("sleeve capital {:.2} USD (20% of last_equity), {} names held, {} names in the file; the names are read one a poll, in turn", self.capital, self.held.len(), self.targets.len())])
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
                    return;
                }
            }
        }
        self.poll_open();
        let mut names: Vec<String> = self.targets.iter().map(|t| t.ticker.clone()).collect();
        names.extend(self.held.keys().filter(|k| !names.contains(k)).cloned().collect::<Vec<_>>());
        if !names.is_empty() && self.budget.left(now_ms) > 0 {
            let n = names[self.turn % names.len()].clone();
            self.turn += 1;
            self.budget.take(now_ms);
            match quote(&n) {
                Ok(q) => {
                    self.quotes.insert(n, q);
                }
                Err(e) => self.log(json!({"kind": "targets_note", "ticker": n, "note": format!("the quote is not readable: {e}")})),
            }
        }
        if !self.open.is_empty() {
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

    fn next_person_close(&mut self) {
        let Some((names, _)) = self.person.clone() else { return };
        let Some(n) = names.into_iter().find(|n| self.held.get(n).copied().unwrap_or(0) > 0 && !self.done_today_close.contains(n) && self.mid(n).is_some()) else { return };
        let units = self.held.get(&n).copied().unwrap_or(0);
        // The cap of a close: the cap of the order day, else the 10 of a day (G5); at the cap one closing order above it.
        let cap = if self.order_day.is_some() { self.cap } else { paper::LIMITS.orders_per_day };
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

    /// The last known price of a name (its last quote mid, else its last fill price), for the sleeve's own cash.
    fn mark(&self, n: &str) -> Option<f64> {
        self.quotes.get(n).map(|q| (q.1 + q.2) / 2.0).or_else(|| self.fill_prices.get(n).copied())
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
        let held: Vec<(String, f64)> = self.held.iter().map(|(s, u)| (s.clone(), *u as f64 / UNITS_PER_SHARE as f64)).collect();
        // The size is set at the ask (the limit of a buy), so that a buy never passes its weight or the 5% of one order.
        let price = |n: &str| self.mid(n).and_then(|_| self.quotes.get(n).map(|q| super::option::cents_down(q.2)));
        let rule = |n: &str| self.rule_of(n);
        let facts_map = self.facts.clone();
        let facts = |n: &str| facts_map.get(n).copied().flatten();
        let (plan, notes) = targets::plan(&self.targets, &held, self.capital, &price, &rule, &facts);
        for n in notes.into_iter().filter(|n| n.starts_with("ALERT")) {
            let key = n.split(':').nth(1).unwrap_or("").trim().split(' ').next().unwrap_or("").to_string();
            if self.alerted.insert(key) {
                println!("  {n}");
                self.log(json!({"kind": "targets_alert", "alert": n}));
            }
        }
        let pending: Vec<targets::PlannedOrder> = plan.into_iter().filter(|o| !self.done_today.contains(&o.ticker)).collect();
        let sells_left = pending.iter().any(|o| o.sell);
        // Sells first: a sell of a name with no fresh quote holds the buys back; held names that are sold in full have a quote in turn too.
        let Some(o) = pending.into_iter().find(|o| o.sell || !sells_left) else { return };
        if self.mid(&o.ticker).is_none() {
            return;
        }
        let units = paper::parse_units(&format!("{:.4}", o.qty)).unwrap_or(0);
        if o.sell && self.held.get(&o.ticker).copied().unwrap_or(0) % UNITS_PER_SHARE != 0 {
            // A sell of the rule of a fractional position: a limit sell of all of it first (6 g close).
            self.send_order(&o.ticker, true, units, RULE_ID, "fractional close: a limit sell of the held quantity at least at the bid (6 g)");
        } else {
            let text = if o.rule == SizeRule::FractionalLimit { SizeRule::FractionalLimit.text() } else { SizeRule::WholeShares.text() };
            self.send_order(&o.ticker, o.sell, units, RULE_ID, text);
        }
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
        if !person && self.orders_today + 2 > self.cap {
            return refuse(self, format!("{} orders today: the cap of the order day is {} ({})", self.orders_today, self.cap, paper::CAP_REACHED_TEXT), false);
        }
        self.sent_ms.retain(|t| *t > self.now_ms - 60_000);
        if self.sent_ms.len() >= paper::LIMITS.orders_per_min {
            return;
        }
        let (bid, ask) = match self.quote_ok(n) {
            Ok(q) => q,
            Err(e) => return refuse(self, format!("{e}: the name is not traded today"), true),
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
            if let Some(s) = self.held.keys().find(|s| self.mark(s).is_none()) {
                return refuse(self, format!("{s} has no mark yet: the sleeve's own cash is not known"), false);
            }
            let own: f64 = self.held.iter().map(|(s, u)| *u as f64 / UNITS_PER_SHARE as f64 * self.mark(s).unwrap_or(0.0)).sum();
            if value > self.capital - own {
                return refuse(self, format!("the sleeve's own cash: {value:.2} USD is over {:.2} USD", self.capital - own), true);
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
        if !self.send {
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
                // A rejected fractional limit SELL of a fractional position: the 6 g close (whole shares with a limit, the part with one market order).
                let held = self.held.get(n).copied().unwrap_or(0);
                if sell && !market && held % UNITS_PER_SHARE != 0 {
                    for s in targets::close_steps(held as f64 / UNITS_PER_SHARE as f64, true) {
                        self.pending_close.push((n.to_string(), s));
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
        if let Some(p) = v["filled_avg_price"].as_str().and_then(|p| p.parse::<f64>().ok()).filter(|p| *p > 0.0) {
            self.fill_prices.insert(t.clone(), p);
        }
        if delta != 0 {
            *self.held.entry(t.clone()).or_insert(0) += if s { -delta } else { delta };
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
        self.log(json!({"kind": "targets_stop", "reason": why, "held": self.held.iter().map(|(s, u)| (s.clone(), paper::fmt_units(*u))).collect::<BTreeMap<_, _>>(), "note": "the positions are kept; a person closes a position"}));
    }

    /// The end of the run: a part below one share that did not close is an ALERT (a person closes it).
    pub fn finish(&mut self) {
        let left: Vec<(String, CloseStep)> = self.pending_close.drain(..).collect();
        for (n, s) in left {
            let line = format!("ALERT: {n}: {} did not happen: a person closes it", s.text());
            println!("  {line}");
            self.log(json!({"kind": "targets_alert", "alert": line}));
        }
        self.log(json!({"kind": "targets_end", "orders_today": self.orders_today, "held": self.held.iter().map(|(s, u)| (s.clone(), paper::fmt_units(*u))).collect::<BTreeMap<_, _>>()}));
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
    }

    struct Mock(Rc<RefCell<Broker>>);

    impl Transport for Mock {
        fn send(&mut self, method: Method, url: &str, body: Option<&str>) -> Result<paper::Reply, String> {
            let mut b = self.0.borrow_mut();
            b.log.push((method, url.to_string(), body.map(String::from)));
            let path = url.strip_prefix(paper::PAPER_HOST).unwrap_or("NOT-PAPER").to_string();
            let ok = |v: Value| Ok(paper::Reply { status: 200, body: v.to_string() });
            match (method, path.as_str()) {
                (Method::Get, "/v2/account") => ok(json!({"status": "ACTIVE", "trading_blocked": false, "account_blocked": false, "currency": "USD", "equity": b.equity.to_string(), "cash": b.cash.to_string(), "last_equity": b.last_equity.to_string()})),
                (Method::Get, "/v2/positions") => ok(Value::Array(b.positions.iter().map(|(s, q)| json!({"symbol": s, "qty": q})).collect())),
                (Method::Get, p) if p.starts_with("/v2/calendar") => ok(json!([{"date": p.split("start=").nth(1).unwrap().split('&').next().unwrap(), "open": "09:30", "close": "16:00"}])),
                (Method::Get, p) if p.starts_with("/v2/account/activities") => ok(json!([])),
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
                    let mut o = r.clone();
                    o["id"] = json!(format!("o{}", b.orders.len() + 1));
                    o["status"] = json!(if b.fill { "filled" } else { "accepted" });
                    o["filled_qty"] = json!(if b.fill { r["qty"].as_str().unwrap().to_string() } else { "0".into() });
                    o["filled_avg_price"] = json!("100");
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
        b.borrow().log.iter().filter(|x| x.0 == Method::Post).map(|x| serde_json::from_str(x.2.as_deref().unwrap()).unwrap()).collect()
    }

    fn loop_for(r: &mut TargetsRun, from: i64, steps: i64) {
        for k in 0..steps {
            let t = from + k * 5_000;
            r.step(t, &mut quotes(t));
        }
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
        assert!(lines[0].contains("an order day") && r.cap == 12, "2 x 4 names + 4: {lines:?}");
        loop_for(&mut r, ms(T, 10, 0), 40);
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
        assert_eq!((r.cap, r.orders_today), (6, 5));
        loop_for(&mut r, ms(T, 10, 0), 10);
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
        r.finish();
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
        // The sleeve's own cash: a sleeve that holds 19,500 USD of BBB (bought today, so no sell of BBB today: one order a name a day) has 500 USD
        // of its own: the buy of 1,000 USD of AAA is refused, although the account has the cash.
        let b = broker();
        b.borrow_mut().orders.push(json!({"id": "x1", "client_order_id": "fa-2027-03-22-dcf-stocks-targets-BBB-0001", "symbol": "BBB", "side": "buy", "status": "filled", "qty": "195", "filled_qty": "195", "filled_avg_price": "100", "submitted_at": "2027-03-22T13:40:00Z"}));
        b.borrow_mut().positions.push(("BBB".into(), "195".into()));
        let buf = Buf::default();
        let mut r = run(&b, vec![target("AAA", 0.05)], &buf);
        r.start(ms(T, 10, 0), &[], &BTreeSet::new()).unwrap();
        loop_for(&mut r, ms(T, 10, 0), 10);
        assert!(buf.lines().iter().any(|v| v["kind"] == "targets_refused" && v["ticker"] == "AAA" && v["reason"].as_str().unwrap().contains("the sleeve's own cash")), "{:?}", buf.lines());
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
}

