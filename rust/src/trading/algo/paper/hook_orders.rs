use super::*;

impl PaperHook {
    pub(super) fn open_qty(&self, side: Side) -> i64 {
        self.tracked.iter().filter(|t| t.open() && t.side == side).map(|t| t.qty - t.filled_qty).sum()
    }

    fn next_id(&mut self, date: &str) -> Result<String, String> {
        self.counter += 1;
        let id = format!("{}{:04}", self.id_prefix(date), self.counter);
        if id.len() > 128 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') {
            return Err(format!("client_order_id '{id}' is not valid (at most 128 characters)"));
        }
        if self.seen_ids.contains(&id) {
            return Err(format!("client_order_id {id} is in the journal already: not sent again"));
        }
        Ok(id)
    }

    /// Everything after the decision: checks, the journal, and the request (only in a real run).
    pub(super) fn submit(&mut self, mut t: Tracked) {
        let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        // The instrument of the order (the option sleeve's close of the shares of an exercise is a stock order).
        let shares_close = self.is_option() && self.close.is_some() && t.side == Side::Sell && option::parse_occ(&t.symbol).is_none();
        let req = OrderReq { instrument: if shares_close { Instrument::Stock } else { self.instrument }, symbol: t.symbol.clone(), side: t.side, qty: t.qty, limit: t.limit };
        if self.stopped {
            t.refused.push("the run is stopped: no new order".into());
            self.finish_refused(t);
            return;
        }
        // `--close-only`: only a sell of an option contract goes (a sell to close). An order that opens or adds is refused here, at the one place
        // that every order passes, so no path can send it.
        if self.close_only && (t.side != Side::Sell || option::parse_occ(&t.symbol).is_none() || self.close.is_some()) {
            t.refused.push(format!("close-only run: only a sell to close of an option contract goes; {} {} is refused (no order that opens or adds, ever)", t.side_text(), if t.symbol.is_empty() { "(no symbol)" } else { t.symbol.as_str() }));
            self.finish_refused(t);
            return;
        }
        // The trading window (section 8): by the clock of the decision, with the close of today from the calendar.
        let tod = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).1;
        if let Some(why) = window_refusal(&self.window(), tod, t.side) {
            t.refused.push(why);
            self.finish_refused(t);
            return;
        }
        // `fa algo close` at the cap of the day: ONE closing order may go above the cap (a close reduces the risk); it has its own id
        // (`-closecap-`), so the report shows it as a note and a second one is refused.
        let orders_today = self.orders_today;
        if let Some(c) = self.close.as_mut() {
            c.cap = orders_today + 2 > LIMITS.orders_per_day;
            if c.cap && c.cap_used {
                t.refused.push(format!("{orders_today} orders today: the cap is {} ({CAP_REACHED_TEXT}); the one closing order above the cap of today was sent already, so a second one is refused", LIMITS.orders_per_day));
                self.finish_refused(t);
                return;
            }
        }
        // The first program close of the day for a contract has the deterministic client id of `fixed_close_id`; it is used once (a process that
        // knows the id already, from the journal or the broker, takes the next counter).
        let fixed = t.fixed_id.take().filter(|f| !self.seen_ids.contains(f) && !self.known_ids.contains(f) && f.len() <= 128);
        let is_fixed = fixed.is_some();
        let id = match fixed.map_or_else(|| self.next_id(&date), Ok) {
            Ok(id) => id,
            Err(e) => {
                t.refused.push(e);
                self.finish_refused(t);
                return;
            }
        };
        self.seen_ids.insert(id.clone());
        t.client_order_id = id.clone();
        t.request = json!({"symbol": t.symbol, "qty": t.qty.to_string(), "side": format!("{:?}", t.side).to_lowercase(), "type": "limit", "time_in_force": "day", "limit_price": format!("{:.2}", t.limit), "client_order_id": id});
        if self.kill_present() {
            let which = if super::marker_present(&self.stop_file) { &self.stop_file } else { self.kill_file.as_ref().unwrap_or(&self.stop_file) };
            if self.close.as_ref().is_some_and(|c| c.after_kill) {
                self.log_soft(json!({"kind": "paper_note", "client_order_id": id, "note": format!("the kill file {} exists; --after-kill: a close by a person (a sell of the sleeve's own position only)", which.display())}));
            } else {
                t.refused.push(format!("the kill file {} exists", which.display()));
            }
        }
        let strict = self.tr.is_some();
        if strict {
            self.refresh();
            if shares_close {
                // The position of the check is the sleeve's own shares (its ledger; the broker total was read in `close_send`).
                self.facts.position_qty = self.close.as_ref().map(|c| c.shares);
            }
        } else {
            // A dry run keeps the position that the simulator holds, and checks what it can.
            self.facts.position_qty = Some(self.broker_pos);
            self.facts.option_positions = Some(usize::from(self.broker_pos != 0));
        }
        self.sent_ms.retain(|m| *m > self.now_ms - 60_000);
        self.facts.orders_last_min = self.sent_ms.len();
        self.facts.orders_today = self.orders_today;
        self.facts.budget_left = if strict { self.budget.left(self.now_ms) } else { 1 };
        self.facts.open_buy_qty = self.open_qty(Side::Buy);
        self.facts.open_sell_qty = self.open_qty(Side::Sell);
        let (mut refusals, skipped) = check_order(&req, &self.facts, strict);
        if self.close.as_ref().is_some_and(|c| c.cap) {
            refusals.retain(|r| !r.contains(CAP_REACHED_TEXT));
        }
        if shares_close && t.qty <= self.close.as_ref().map_or(0, |c| c.shares) {
            // The size cap of a new position does not limit the sale of the shares that an exercise left (at most the sleeve's own shares).
            refusals.retain(|r| !r.starts_with("quantity "));
        }
        // The cap of orders a day is a planned stop: the refusal ends the run (no BREACH; the report shows "cap reached").
        if refusals.iter().any(|r| r.contains(CAP_REACHED_TEXT)) {
            self.failed.get_or_insert("cap reached: the cap of orders a day is used, the run stops (a planned stop, not a breach)".into());
        }
        t.refused.append(&mut refusals);
        if !t.refused.is_empty() {
            self.finish_refused(t);
            return;
        }
        if strict {
            // Two processes with the same account: the broker is the only common truth. Before each send, the open orders and our orders of today
            // must be the ones that this process knows. Any other order stops the run (control 4: cancel ours, keep the position).
            let sym = t.symbol.clone();
            if let Err(e) = self.same_view_as_broker(t.side, &sym) {
                t.refused.push(e.clone());
                if e.starts_with("another process") {
                    self.failed.get_or_insert(e);
                } else if e.starts_with("wait:") {
                    self.log_soft(json!({"kind": "paper_wait", "client_order_id": id, "reason": e}));
                }
                self.finish_refused(t);
                return;
            }
            self.known_ids.insert(id.clone());
        }
        let close_dry = self.close.as_ref().is_some_and(|c| c.dry);
        let intent = json!({"kind": "paper_intent", "dry_run": !strict || close_dry, "client_order_id": id, "decision_id": t.decision_id, "request": t.request, "bid": t.bid, "ask": t.ask, "host": PAPER_HOST, "not_evaluated": skipped, "close_by_person": self.close.is_some(), "above_the_cap": self.close.as_ref().is_some_and(|c| c.cap), "after_notices": self.close.as_ref().map(|c| c.notices.clone()).unwrap_or_default()});
        if let Err(e) = self.log(intent) {
            t.refused.push(e);
            self.finish_refused(t);
            return;
        }
        if !strict || close_dry {
            t.dry = true;
            println!("  DRY RUN would send: {} {} {} limit {:.2} day (client_order_id {id}); not sent", t.side_text(), t.qty, t.symbol, t.limit);
            self.log_soft(json!({"kind": "paper_would_send", "client_order_id": id, "request": t.request}));
            if !strict {
                // The simulated fill is at the limit price: the cash flow moves with the position, so the day P&L is the price move only.
                self.broker_pos += t.side.sign() * t.qty;
                self.cash_flow -= t.side.sign() as f64 * t.qty as f64 * t.limit * t.mult as f64;
            }
            self.tracked.push(t);
            return;
        }
        if let Some(c) = self.close.as_mut().filter(|c| c.cap) {
            c.cap_used = true;
        }
        self.orders_today += 1;
        self.sent_ms.push_back(self.now_ms);
        t.sent_ms = self.now_ms;
        let body = t.request.to_string();
        // The send of a deterministic id does not count its refusal as an API error at once: a duplicate means that another process sent the close.
        let sent = if is_fixed { self.call_with(Method::Post, "/v2/orders", Some(&body), true, false) } else { self.call(Method::Post, "/v2/orders", Some(&body)) };
        if is_fixed {
            match &sent {
                Ok(_) => self.api_errors = 0,
                Err(e) if is_duplicate_refusal(e) => {}
                Err(_) => self.count_api_error(),
            }
        }
        match sent {
            Ok(v) => self.accept_reply(&mut t, &v),
            // Two processes (the main loop and a close-only firing) made the same close: the broker keeps the first and refuses the second id. The
            // order is read by its client id; when it is a sell of the same contract, this is "another process sent the close", not an error.
            Err(e) if is_fixed && is_duplicate_refusal(&e) && self.other_process_sent(&id, &t) => {
                self.orders_today = self.orders_today.saturating_sub(1);
                self.sent_ms.pop_back();
                self.known_ids.insert(id.clone());
                self.log_soft(json!({"kind": "paper_note", "client_order_id": id, "note": "another process sent the close of the day (the same deterministic client id; the broker refused the duplicate): this process follows that order, it is not an API error", "error": e}));
                t.refused.push(format!("another process sent the close of the day (client id {id}): this process follows that order and sends no second close"));
            }
            Err(e) => {
                self.log_soft(json!({"kind": "paper_error", "client_order_id": id, "stage": "send", "error": e}));
                // A refusal of a possible wash trade: a refusal of this order (no order exists), not an error and not a stop.
                if is_wash_refusal(&e) {
                    t.refused.push(format!("the broker refused a possible wash trade ({}): a refusal of this order, not an API error; it waits for the next signal", e.chars().take(120).collect::<String>()));
                } else
                // A refusal of the client id (HTTP 422 or 409) means that another process sent this id: stop, never adopt that order.
                if e.starts_with("HTTP 422") || e.starts_with("HTTP 409") {
                    let why = format!("another process may have sent the client id {id} (the broker refused it): stopped, the order is not adopted");
                    t.refused.push(why.clone());
                    self.failed.get_or_insert(why);
                } else {
                // The order may exist (a timeout): read it by its client id, and never send it again with a new id.
                match self.call_lookup(Method::Get, &format!("/v2/orders:by_client_order_id?client_order_id={id}"), None) {
                    Ok(v) if v["client_order_id"].as_str() == Some(id.as_str()) => {
                        self.log_soft(json!({"kind": "paper_note", "client_order_id": id, "note": "the order exists at the broker although the send call failed"}));
                        self.accept_reply(&mut t, &v);
                    }
                    Err(e2) if e2.starts_with("HTTP 404") => t.refused.push(format!("the send failed and the broker has no such order: {e}")),
                    _ => {
                        t.refused.push(format!("the send failed and the state of the order is not known: {e}"));
                        self.failed.get_or_insert("the state of an order is not known".into());
                    }
                }
                }
            }
        }
        if !t.refused.is_empty() {
            self.finish_refused(t);
            return;
        }
        println!("  PAPER ORDER sent: {} {} {} limit {:.2} day, status {} (client_order_id {id})", t.side_text(), t.qty, t.symbol, t.limit, t.status);
        self.tracked.push(t);
    }

    /// The check before each send. It reads the open orders of all sleeves and our orders of today.
    /// - `Err("another process ...")` is a stop: an open order for the symbol with no known sleeve prefix, an open order of this sleeve that this
    ///   process did not send, or an order of this sleeve today that this process does not know (two processes of one sleeve).
    /// - `Err("wait: ...")` is a refusal of this order only: another sleeve has an open order in the same symbol on the other side (the broker would
    ///   refuse a possible wash trade). The order waits for the next signal; the run goes on.
    /// - Another error: the reads failed, the order is refused.
    ///
    /// An open order of another known sleeve is expected (the sleeves run at the same time).
    fn same_view_as_broker(&mut self, side: Side, symbol: &str) -> Result<(), String> {
        let opt = self.is_option();
        let sleeve = self.sleeve_name();
        let open_path = if opt { format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}") } else { format!("/v2/orders?status=open&symbols={}&limit={MAX_ORDER_LIST}", self.symbol) };
        let open = self.call(Method::Get, &open_path, None).map_err(|e| format!("cannot check the open orders before the send: {e}"))?;
        let list = open.as_array().ok_or("cannot check the open orders before the send: the reply is not a list")?;
        if list.len() >= MAX_ORDER_LIST {
            return Err("cannot check the open orders before the send: the list is full, so it may be cut".into());
        }
        let mut wait = None;
        for o in list {
            let osym = o["symbol"].as_str().unwrap_or("");
            if !(osym == self.symbol || option::is_option_of(osym, &self.symbol)) {
                continue; // an order for another symbol: not ours to judge
            }
            let cid = o["client_order_id"].as_str().unwrap_or("");
            match known_sleeve_of(cid) {
                Some(sl) if sl == sleeve => {
                    let id = o["id"].as_str().unwrap_or("");
                    // The program close of 6 e: an open sell of the same contract that another process sent is a wait (it is the other close), not a stop.
                    if self.closing_by_program && side == Side::Sell && o["side"].as_str() == Some("sell") && osym == symbol && !id.is_empty() && !self.tracked.iter().any(|t| t.open() && t.broker_id.as_deref() == Some(id)) {
                        return Err(format!("wait: sleeve {sleeve} has an open sell of {symbol} that another process sent (client id {cid}); no second close while it is open"));
                    }
                    if id.is_empty() || !self.tracked.iter().any(|t| t.open() && t.broker_id.as_deref() == Some(id)) {
                        return Err(format!("another process may be running: an open order of sleeve {sleeve} for {} that this process did not send (client id {cid})", self.symbol));
                    }
                }
                Some(other) => {
                    let oside = match o["side"].as_str() {
                        Some("buy") => Some(Side::Buy),
                        Some("sell") => Some(Side::Sell),
                        _ => None,
                    };
                    if osym == symbol && oside.is_none_or(|x| x != side) {
                        wait = Some(format!("wait: sleeve {other} has an open {} order for {symbol} (client id {cid}); an opposite order now could be refused by the broker as a possible wash trade, so this order waits for the next signal", o["side"].as_str().unwrap_or("?")));
                    }
                }
                None => return Err(format!("another process may be running: an open order for {osym} with no known sleeve prefix (client id {}): not ours, every sleeve stops", if cid.is_empty() { "none" } else { cid })),
            }
        }
        let now = self.now_ms.div_euclid(1000);
        let day = crate::market::alpaca::ny_day(now).0;
        let scope = if opt { String::new() } else { format!("&symbols={}", self.symbol) };
        let all = self.call(Method::Get, &format!("/v2/orders?status=all{scope}&after={}&direction=asc&limit={MAX_ORDER_LIST}", ny_midnight(now)), None).map_err(|e| format!("cannot check the orders of today before the send: {e}"))?;
        let under = self.symbol.clone();
        let (tag, mult) = (self.tag(), self.mult());
        let mine = parse_orders_with(&all, &sleeve, &self.strategy, &tag, &|s| sleeve_symbol_ok(opt, &under, s), mult, Some(&day)).map_err(|e| format!("cannot check the orders of today before the send: {e}"))?;
        // The program close of 6 e: an earlier sell of the same contract that another process sent (a closed one) is not a stop; the next close takes a new id.
        let program_sell_of_other = |o: &DayOrder| self.closing_by_program && o.side == Side::Sell && o.symbol == symbol;
        if let Some(o) = mine.iter().find(|o| !self.known_ids.contains(&o.client_order_id) && !program_sell_of_other(o)) {
            return Err(format!("another process may be running: an order of sleeve {sleeve} today that this process did not send (client id {})", o.client_order_id));
        }
        match wait {
            Some(w) => Err(w),
            None => Ok(()),
        }
    }

    /// Accept the reply to a send (or the read by client id) only when it matches the request. A reply with no id is read again by the
    /// client id, so that an open order is never left untracked. Any mismatch marks the order failed and stops the run.
    fn accept_reply(&mut self, t: &mut Tracked, v: &Value) {
        let mut v = v.clone();
        if v["id"].as_str().is_none_or(str::is_empty) {
            let path = format!("/v2/orders:by_client_order_id?client_order_id={}", t.client_order_id);
            match self.call_lookup(Method::Get, &path, None) {
                Ok(r) => v = r,
                Err(e) => {
                    self.mark_failed(t, format!("the reply has no order id and the read by client id failed: {e}"));
                    return;
                }
            }
        }
        if let Err(m) = verify_order(t, &v) {
            self.mark_failed(t, m);
            return;
        }
        let view = order_view(&v);
        t.broker_id = v["id"].as_str().map(String::from);
        t.status = v["status"].as_str().unwrap_or("unknown").to_string();
        if let Err(m) = self.apply_fill(t, &v) {
            self.mark_failed(t, m);
            return;
        }
        self.log_soft(json!({"kind": "paper_order", "client_order_id": t.client_order_id, "broker": view}));
        t.broker = Some(view);
    }

    fn mark_failed(&mut self, t: &mut Tracked, why: String) {
        t.refused.push(why.clone());
        t.status = "failed".into();
        self.failed.get_or_insert(why.clone());
        self.log_soft(json!({"kind": "paper_error", "client_order_id": t.client_order_id, "stage": "reply check", "error": why}));
    }

    /// Update the fills of an order from a reply: the cash flow and the broker position follow the filled quantity.
    /// The filled quantity must be a whole number from 0 to the order quantity, and it must not fall.
    fn apply_fill(&mut self, t: &mut Tracked, v: &Value) -> Result<(), String> {
        let raw = &v["filled_qty"];
        let fq = if raw.is_null() { 0.0 } else { num(raw).ok_or("the filled quantity is not a number")? };
        if fq < 0.0 || fq.fract() != 0.0 {
            return Err(format!("the filled quantity {fq} is negative or not a whole number"));
        }
        if fq > t.qty as f64 {
            return Err(format!("the filled quantity {fq} is above the order quantity {}", t.qty));
        }
        let fq = fq as i64;
        if fq < t.filled_qty {
            return Err(format!("the filled quantity fell from {} to {fq}", t.filled_qty));
        }
        if fq > t.filled_qty {
            let avg = num(&v["filled_avg_price"]).filter(|a| *a > 0.0).ok_or("the order has fills and no valid filled average price")?;
            let sign = t.side.sign() as f64;
            self.cash_flow -= sign * (fq as f64 * avg - t.filled_qty as f64 * t.filled_avg) * t.mult as f64;
            match self.close.as_mut().filter(|_| self.instrument == Instrument::Option && option::parse_occ(&t.symbol).is_none()) {
                // The option sleeve's close of the shares of an exercise: its shares, not its call position.
                Some(c) => c.shares += t.side.sign() * (fq - t.filled_qty),
                None => self.broker_pos += t.side.sign() * (fq - t.filled_qty),
            }
            t.filled_qty = fq;
            t.filled_avg = avg;
        }
        Ok(())
    }

    pub(super) fn finish_refused(&mut self, mut t: Tracked) {
        let id = t.client_order_id.clone();
        println!("  PAPER ORDER REFUSED ({} {} {}): {}", t.side_text(), t.qty, if t.symbol.is_empty() { &self.symbol } else { &t.symbol }, t.refused.join("; "));
        self.log_soft(json!({"kind": "paper_refused", "client_order_id": id, "decision_id": t.decision_id, "request": t.request, "reasons": t.refused}));
        t.status = "refused".into();
        self.tracked.push(t);
    }

    pub(super) fn write_pairs(&mut self, all: bool) {
        for i in 0..self.tracked.len() {
            let t = &self.tracked[i];
            if t.written || !(t.done() || all) || (t.sim.is_none() && !all) {
                continue;
            }
            let pair = json!({
                "kind": "paper_pair", "client_order_id": t.client_order_id, "decision_id": t.decision_id, "dry_run": t.dry,
                "decision": {"side": t.side_text(), "qty": t.qty, "decision_ms": t.decision_ms, "bid": t.bid, "ask": t.ask, "limit": t.limit},
                "request": t.request, "refused": t.refused,
                "broker": t.broker, "broker_status": t.status, "broker_filled_qty": t.filled_qty, "broker_filled_avg_price": if t.filled_qty > 0 { json!(t.filled_avg) } else { Value::Null },
                "simulator": t.sim,
            });
            self.tracked[i].written = true;
            self.log_soft(pair);
        }
    }

    pub(super) fn poll_orders(&mut self) {
        if self.tr.is_none() || self.failed.is_some() {
            return;
        }
        let open: Vec<usize> = (0..self.tracked.len()).filter(|&i| self.tracked[i].open()).collect();
        if open.is_empty() || self.now_ms - self.last_poll_ms < POLL_EVERY_MS {
            return;
        }
        self.last_poll_ms = self.now_ms;
        for i in open {
            let Some(bid) = self.tracked[i].broker_id.clone() else { continue };
            if self.budget.left(self.now_ms) == 0 {
                return;
            }
            let Ok(v) = self.call(Method::Get, &format!("/v2/orders/{bid}"), None) else { continue };
            self.update_from(i, &v);
            let t = &self.tracked[i];
            if t.open() && t.working {
                // The working order of the program close of 6 e: no cancel; its limit follows the bid at most every 5 minutes.
                if self.now_ms - t.sent_ms.max(t.last_reprice_ms) >= REPRICE_EVERY_MS {
                    self.reprice(i);
                }
                continue;
            }
            if t.open() && !t.cancel_sent && self.now_ms - t.sent_ms >= ORDER_TTL_MS {
                self.tracked[i].cancel_sent = true;
                let cid = self.tracked[i].client_order_id.clone();
                let r = self.call(Method::Delete, &format!("/v2/orders/{bid}"), None);
                self.count_cancel();
                self.log_soft(json!({"kind": "paper_cancel", "client_order_id": cid, "reason": "not filled within the time limit", "ok": r.is_ok()}));
            }
        }
        self.write_pairs(false);
    }

    /// The new limit of the working order `i` (6 e): the bid of a fresh quote (at least the bid, `cents_up`), by a replacement of the order
    /// (`PATCH`, a new client id of the same prefix). A replacement counts as an order, so it goes only when it fits the cap of the day; else the
    /// order keeps working at its limit. Never after a stop, a failure or a kill.
    fn reprice(&mut self, i: usize) {
        self.tracked[i].last_reprice_ms = self.now_ms;
        if self.stopped || self.failed.is_some() || self.kill_present() {
            return;
        }
        if self.orders_today + 2 > LIMITS.orders_per_day {
            self.log_soft(json!({"kind": "paper_note", "client_order_id": self.tracked[i].client_order_id, "note": "the working close is not repriced: a replacement counts as an order and the cap of the day has no room; it keeps working at its limit"}));
            return;
        }
        let c = match self.option_exit() {
            Ok(c) => c,
            Err(r) => {
                self.log_soft(json!({"kind": "paper_note", "client_order_id": self.tracked[i].client_order_id, "note": "the working close is not repriced: no valid quote", "reasons": r}));
                return;
            }
        };
        if (c.limit - self.tracked[i].limit).abs() < 0.005 {
            return;
        }
        let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        let new_id = match self.next_id(&date) {
            Ok(id) => id,
            Err(e) => {
                self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "error": e}));
                return;
            }
        };
        self.seen_ids.insert(new_id.clone());
        self.known_ids.insert(new_id.clone());
        let (Some(bid), old_id, old_limit) = (self.tracked[i].broker_id.clone(), self.tracked[i].client_order_id.clone(), self.tracked[i].limit) else { return };
        let body = json!({"limit_price": format!("{:.2}", c.limit), "client_order_id": new_id}).to_string();
        self.orders_today += 1;
        self.sent_ms.push_back(self.now_ms);
        let reply = match self.call(Method::Patch, &format!("/v2/orders/{bid}"), Some(&body)) {
            Ok(v) => Some(v),
            // A failed or unclear PATCH (for example a timeout): the replacement may exist. Read it by its new client id, as after a failed POST; adopt
            // it if it exists, and never send the same id again.
            Err(e) => match self.call_lookup(Method::Get, &format!("/v2/orders:by_client_order_id?client_order_id={new_id}"), None) {
                Ok(v) if v["client_order_id"].as_str() == Some(new_id.as_str()) => {
                    self.log_soft(json!({"kind": "paper_note", "client_order_id": new_id, "note": "the replacement exists at the broker although the PATCH failed: it is adopted", "error": e}));
                    Some(v)
                }
                Err(e2) if e2.starts_with("HTTP 404") => {
                    self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "client_order_id": old_id, "error": e, "note": "the failed reprice: the broker has no replacement; the order keeps working at its old limit"}));
                    None
                }
                other => {
                    let why = format!("the PATCH of a reprice failed ({e}) and the state of the replacement {new_id} is not known ({other:?})");
                    self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "client_order_id": new_id, "error": why}));
                    self.failed.get_or_insert("the state of an order is not known".into());
                    None
                }
            },
        };
        if let Some(v) = reply {
            self.adopt_replacement(i, &new_id, &c, &v, &old_id, old_limit);
        }
    }

    /// The tracked order `i` follows its replacement `v` (the reply of the PATCH, or the read by the new client id): the reply must match the
    /// request (the new id, the new limit, the same symbol, side and quantity); else the run stops.
    fn adopt_replacement(&mut self, i: usize, new_id: &str, c: &Chosen, v: &Value, old_id: &str, old_limit: f64) {
        let mut t = std::mem::replace(&mut self.tracked[i], Tracked::blank());
        let (keep_id, keep_limit, keep_fill, keep_avg) = (t.client_order_id.clone(), t.limit, t.filled_qty, t.filled_avg);
        t.client_order_id = new_id.to_string();
        t.limit = c.limit;
        t.filled_qty = 0;
        t.filled_avg = 0.0;
        match verify_order(&t, v) {
            Ok(()) => {
                t.broker_id = v["id"].as_str().map(String::from);
                t.status = v["status"].as_str().unwrap_or("unknown").to_string();
                t.bid = c.bid;
                t.ask = c.ask;
                t.request["limit_price"] = json!(format!("{:.2}", c.limit));
                t.request["client_order_id"] = json!(new_id);
                if let Err(m) = self.apply_fill(&mut t, v) {
                    self.failed.get_or_insert(m);
                }
                self.log_soft(json!({"kind": "paper_replace", "client_order_id": new_id, "replaces": old_id, "old_limit": old_limit, "limit": c.limit, "bid": c.bid, "broker": order_view(v), "note": "6 e: the working close follows the bid (a replacement counts as an order)"}));
            }
            Err(m) => {
                (t.client_order_id, t.limit, t.filled_qty, t.filled_avg) = (keep_id, keep_limit, keep_fill, keep_avg);
                self.failed.get_or_insert(m.clone());
                self.log_soft(json!({"kind": "paper_error", "stage": "reprice", "client_order_id": new_id, "error": m}));
            }
        }
        self.tracked[i] = t;
    }

    /// The engine follows the broker: when an order of a decision has ended (filled, cancelled, expired, rejected, or refused by the checks) and its
    /// simulator result is known, a different filled quantity is a `paper_sync` line and a difference for the engine. Never an order. Not in a dry run.
    pub(super) fn check_syncs(&mut self) {
        if self.tr.is_none() {
            return;
        }
        for i in 0..self.tracked.len() {
            let t = &self.tracked[i];
            if t.synced || t.dry || !t.done() || (t.decision_id.is_none() && t.client_order_id.is_empty()) {
                continue;
            }
            // A close that the program made by itself (no decision, so no simulator fill): the engine follows its fill.
            let sim = match (t.decision_id, t.sim.clone()) {
                (None, _) => json!({"kind": "none"}),
                (Some(_), Some(x)) => x,
                (Some(_), None) => continue,
            };
            let sim_qty = if sim["kind"] == "fill" { sim["qty"].as_i64().unwrap_or(0) } else { 0 };
            let (broker_qty, side, id) = (t.filled_qty, t.side, t.decision_id);
            self.tracked[i].synced = true;
            if broker_qty == sim_qty {
                continue;
            }
            // The price of the difference: the broker fill price for a stock fill that the simulator did not make; else the simulator price that is
            // undone. An option fill is in premium, not in the stock price of the simulator, so it uses the simulator price or the mid.
            let sim_price = sim["fill_price"].as_f64();
            let price = if broker_qty > sim_qty && !self.is_option() { Some(self.tracked[i].filled_avg) } else if sim_qty > 0 { sim_price } else { None };
            let cid = self.tracked[i].client_order_id.clone();
            let status = self.tracked[i].status.clone();
            self.log_soft(json!({"kind": "paper_sync", "client_order_id": cid, "decision_id": id, "broker_status": status, "broker_filled_qty": broker_qty, "simulator_filled_qty": sim_qty, "broker_pos": self.broker_pos, "note": "the engine position follows the broker; no order is sent for this"}));
            self.syncs.push(super::engine::BrokerSync { decision_id: id, side, broker_qty, sim_qty, price });
        }
    }

    /// A cancel counts as an order for the cap of 10 a day and for the cap of 6 a minute (control 6): count it when the request is made.
    fn count_cancel(&mut self) {
        self.orders_today += 1;
        self.sent_ms.push_back(self.now_ms);
    }

    pub(super) fn update_from(&mut self, i: usize, v: &Value) {
        let (want_id, want_cid) = (self.tracked[i].broker_id.clone(), self.tracked[i].client_order_id.clone());
        if v["id"].as_str() != want_id.as_deref() || v["client_order_id"].as_str() != Some(want_cid.as_str()) {
            let why = "the reply to a read of an order is for another order".to_string();
            self.failed.get_or_insert(why.clone());
            self.log_soft(json!({"kind": "paper_error", "client_order_id": want_cid, "stage": "status check", "error": why}));
            return;
        }
        let mut t = std::mem::replace(&mut self.tracked[i], Tracked::blank());
        let (old_status, old_fq) = (t.status.clone(), t.filled_qty);
        if let Err(why) = self.apply_fill(&mut t, v) {
            self.failed.get_or_insert(why.clone());
            self.log_soft(json!({"kind": "paper_error", "client_order_id": t.client_order_id, "stage": "status check", "error": why}));
            self.tracked[i] = t;
            return;
        }
        t.status = v["status"].as_str().unwrap_or(&t.status).to_string();
        if t.status != old_status || t.filled_qty != old_fq {
            let view = order_view(v);
            self.log_soft(json!({"kind": "paper_status", "client_order_id": t.client_order_id, "broker": view}));
            t.broker = Some(view);
        }
        self.tracked[i] = t;
    }

    /// Cancel every open order of the symbol at the broker. It skips the request budget and the error count.
    pub(super) fn cancel_all(&mut self, why: &str) -> usize {
        if !self.started {
            return 0; // `start` did not complete: an open order may be the person's own
        }
        let mut cancelled = 0;
        let path = if self.is_option() { format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}") } else { format!("/v2/orders?status=open&symbols={}&limit=50", self.symbol) };
        match self.call_critical(Method::Get, &path, None) {
            Ok(Value::Array(list)) => {
                for o in list {
                    let cid = o["client_order_id"].as_str().unwrap_or("");
                    if !self.is_ours(cid) {
                        self.log_soft(json!({"kind": "paper_note", "note": "an open order that this program did not send is left open", "broker_order_id": o["id"]}));
                        continue;
                    }
                    if let Some(id) = o["id"].as_str() {
                        let r = self.call_critical(Method::Delete, &format!("/v2/orders/{id}"), None);
                        self.count_cancel();
                        cancelled += usize::from(r.is_ok());
                        self.log_soft(json!({"kind": "paper_cancel", "reason": why, "broker_order_id": id, "ok": r.is_ok()}));
                    }
                }
            }
            other => self.log_soft(json!({"kind": "paper_error", "stage": "list open orders at the stop", "error": format!("{other:?}").chars().take(200).collect::<String>()})),
        }
        cancelled
    }
}
