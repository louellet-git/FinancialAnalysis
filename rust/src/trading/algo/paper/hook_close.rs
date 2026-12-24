use super::*;

impl PaperHook {
    /// The deterministic client id of the FIRST program close of a day for the sleeve (control 6 e): `fa-<date>-<sleeve>-<strategy>-<tag>-0000`. It has
    /// the sleeve prefix, so the ledger and the cap count it. The counter 0000 is never made by `next_id` (it starts at 0001). The main loop and a
    /// close-only firing make the same id, so the broker keeps one of two simultaneous closes and refuses the other as a duplicate.
    pub(super) fn fixed_close_id(&self, date: &str) -> String {
        format!("{}0000", self.id_prefix(date))
    }

    pub(super) fn count_api_error(&mut self) {
        self.api_errors += 1;
        if self.api_errors >= MAX_API_ERRORS {
            self.failed.get_or_insert(format!("{MAX_API_ERRORS} API errors in a row"));
        }
    }

    /// After a refusal of a client id: is there an order of that id at the broker that is a sell of the same contract? (Read by client id; it does not
    /// count as an API error.)
    pub(super) fn other_process_sent(&mut self, id: &str, t: &Tracked) -> bool {
        match self.call_lookup(Method::Get, &format!("/v2/orders:by_client_order_id?client_order_id={id}"), None) {
            Ok(v) => v["client_order_id"].as_str() == Some(id) && v["side"].as_str() == Some("sell") && v["symbol"].as_str() == Some(t.symbol.as_str()),
            Err(_) => false,
        }
    }

    /// Before a program close is sent (control 6 e, two processes): read the open orders of the sleeve and the orders of the sleeve today at the broker.
    /// `Err(why)`: no close now (an order of the sleeve that this process did not send is open, or the reads failed): the caller tries again in 30 s.
    /// `Ok(())`: no such order; the closes of the other process that ended are in `known_ids` (so they are not a stop at the send), and the counter and
    /// the count of the day are not below the broker's. A close-only run takes over an open sell of the held call (`adopt_foreign_close`): it follows
    /// and reprices it. The main loop only waits.
    /// The client id of a filled sell of `sym` of today with the sleeve's prefix whose filled quantity covers our position (the close of another
    /// process of the sleeve), or `None` (also when the orders cannot be read: the caller then stops as control 4).
    pub(super) fn own_sell_today(&mut self, sym: &str) -> Option<String> {
        let (sleeve, opt, under) = (self.sleeve_name(), self.is_option(), self.symbol.clone());
        let now = self.now_ms.div_euclid(1000);
        let day = crate::market::alpaca::ny_day(now).0;
        let all = self.call(Method::Get, &format!("/v2/orders?status=all&after={}&direction=asc&limit={MAX_ORDER_LIST}", ny_midnight(now)), None).ok()?;
        let (tag, mult, strategy) = (self.tag(), self.mult(), self.strategy.clone());
        let mine = parse_orders_with(&all, &sleeve, &strategy, &tag, &|s| sleeve_symbol_ok(opt, &under, s), mult, Some(&day)).ok()?;
        let held = self.broker_pos.abs();
        mine.iter().find(|o| o.side == Side::Sell && o.symbol == sym && o.filled_qty >= held && !self.tracked.iter().any(|t| t.client_order_id == o.client_order_id)).map(|o| o.client_order_id.clone())
    }

    pub(super) fn close_precheck(&mut self) -> Result<(), String> {
        let (sleeve, opt, under) = (self.sleeve_name(), self.is_option(), self.symbol.clone());
        let open = self.call(Method::Get, &format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}"), None).map_err(|e| format!("cannot read the open orders: {e}"))?;
        let list = open.as_array().ok_or("cannot read the open orders: the reply is not a list")?;
        if list.len() >= MAX_ORDER_LIST {
            return Err("cannot read the open orders: the list is full, so it may be cut".into());
        }
        let mut wait = None;
        for o in list {
            let osym = o["symbol"].as_str().unwrap_or("");
            let cid = o["client_order_id"].as_str().unwrap_or("");
            if !(osym == under || option::is_option_of(osym, &under)) || known_sleeve_of(cid) != Some(sleeve.as_str()) {
                continue; // not an order of this sleeve: the check before the send judges it
            }
            let id = o["id"].as_str().unwrap_or("");
            if !id.is_empty() && self.tracked.iter().any(|t| t.open() && t.broker_id.as_deref() == Some(id)) {
                continue; // ours
            }
            if self.close_only && self.adopt_foreign_close(o) {
                continue;
            }
            wait = Some(format!("an open order of sleeve {sleeve} that this process does not track (client id {cid}): no new close while it is open"));
        }
        let now = self.now_ms.div_euclid(1000);
        let day = crate::market::alpaca::ny_day(now).0;
        let all = self.call(Method::Get, &format!("/v2/orders?status=all&after={}&direction=asc&limit={MAX_ORDER_LIST}", ny_midnight(now)), None).map_err(|e| format!("cannot read the orders of today: {e}"))?;
        let (tag, mult, strategy) = (self.tag(), self.mult(), self.strategy.clone());
        let mine = parse_orders_with(&all, &sleeve, &strategy, &tag, &|s| sleeve_symbol_ok(opt, &under, s), mult, Some(&day)).map_err(|e| format!("cannot read the orders of today: {e}"))?;
        for o in mine.iter().filter(|o| o.side == Side::Sell && option::parse_occ(&o.symbol).is_some()) {
            self.known_ids.insert(o.client_order_id.clone());
            self.counter = self.counter.max(o.counter.unwrap_or(0));
        }
        self.orders_today = self.orders_today.max(counted_orders(&mine));
        wait.map_or(Ok(()), Err)
    }

    /// A close-only run takes over an open order of its sleeve (the working close of the main loop) when it is a limit day sell of the held call for
    /// the whole position with no fill: it is then tracked as a working order (polled, repriced every 5 minutes at most). `false`: not takeable; the run waits.
    fn adopt_foreign_close(&mut self, o: &Value) -> bool {
        let held = self.opt.as_ref().and_then(|x| x.contract.as_ref()).map(|c| c.0.clone());
        let (cid, id) = (o["client_order_id"].as_str().unwrap_or(""), o["id"].as_str().unwrap_or(""));
        let ok = held.as_deref() == o["symbol"].as_str()
            && !id.is_empty()
            && !cid.is_empty()
            && o["side"].as_str() == Some("sell")
            && o["type"].as_str() == Some("limit")
            && o["time_in_force"].as_str() == Some("day")
            && num(&o["qty"]).is_some_and(|q| q >= 1.0 && q.fract() == 0.0 && q as i64 <= self.broker_pos)
            && num(&o["filled_qty"]).unwrap_or(0.0) == 0.0
            && matches!(o["status"].as_str(), Some("new" | "accepted" | "pending_new" | "partially_filled" | "pending_replace" | "accepted_for_bidding"))
            && num(&o["limit_price"]).is_some_and(|p| p > 0.0);
        if !ok {
            return false;
        }
        let qty = num(&o["qty"]).unwrap_or(1.0) as i64;
        let t = Tracked {
            client_order_id: cid.to_string(),
            symbol: o["symbol"].as_str().unwrap_or("").to_string(),
            mult: option::MULTIPLIER,
            side: Side::Sell,
            qty,
            limit: num(&o["limit_price"]).unwrap_or(0.0),
            decision_ms: self.now_ms,
            broker_id: Some(id.to_string()),
            broker: Some(order_view(o)),
            status: o["status"].as_str().unwrap_or("accepted").to_string(),
            sent_ms: o["submitted_at"].as_str().and_then(crate::market::alpaca::parse_rfc3339).map_or(self.now_ms, |s| s * 1000),
            working: true,
            synced: true,
            ..Tracked::blank()
        };
        self.known_ids.insert(cid.to_string());
        self.seen_ids.insert(cid.to_string());
        self.log_soft(json!({"kind": "paper_note", "client_order_id": cid, "note": "close-only: an open close of the sleeve (another process) is taken over: this run follows it and reprices it (at most every 5 minutes)", "limit": t.limit}));
        println!("  close-only: following the open close {cid} of the sleeve (limit {:.2})", t.limit);
        self.tracked.push(t);
        true
    }

    // ------------------------------------------------------------ `fa algo run --close-only`

    /// The call that the sleeve holds (symbol, expiry), from the start.
    pub fn close_only_held(&self) -> Option<(String, String)> {
        self.opt.as_ref().and_then(|o| o.contract.clone()).filter(|_| self.broker_pos > 0)
    }

    /// Is the close window of 6 e open for the held call at `now_ms`? `Ok(None)`: open. `Ok(Some(text))`: not yet (the text says when it opens).
    /// `Err`: the calendar is not known (the start reads it; fail closed).
    pub fn close_only_window(&self, now_ms: i64) -> Result<Option<String>, String> {
        let (sym, expiry) = self.close_only_held().ok_or("the sleeve holds no call")?;
        let cal = self.opt.as_ref().and_then(|o| o.calendar.as_ref()).ok_or("the market calendar is not known")?;
        if option::program_close_due(&expiry, now_ms.div_euclid(1000), cal) {
            return Ok(None);
        }
        let (from, secs) = option::close_window_from(&expiry, cal);
        Ok(Some(format!("close-only: the sleeve {} holds {sym} (expiry {expiry}); its close window opens {from} {:02}:{:02} New York: nothing to do now", self.sleeve_name(), secs / 3600, secs % 3600 / 60)))
    }

    /// The start of the close window of the held call (`option::close_window_from`), or `None` (no call, or no calendar).
    fn close_only_window_start(&self) -> Option<(String, i64)> {
        let (_, expiry) = self.close_only_held()?;
        let cal = self.opt.as_ref().and_then(|o| o.calendar.as_ref())?;
        Some(option::close_window_from(&expiry, cal))
    }

    /// One loop of a close-only run: follow the orders, learn the position, and send the program close when none is open. `Some(end)`: the run is over.
    pub fn close_only_tick(&mut self, now_ms: i64) -> Option<CloseOnlyEnd> {
        self.now_ms = now_ms;
        if let Some(why) = self.failed.clone() {
            return Some(CloseOnlyEnd::Refused(why));
        }
        if self.stopped {
            return Some(CloseOnlyEnd::Refused("the run is stopped".into()));
        }
        if self.kill_present() {
            return Some(CloseOnlyEnd::Refused("a kill file exists: no order".into()));
        }
        self.poll_orders();
        if let Some(why) = self.failed.clone() {
            return Some(CloseOnlyEnd::Refused(why));
        }
        if self.broker_pos <= 0 {
            return Some(CloseOnlyEnd::Filled(self.close_only_fill_text()));
        }
        if let Some(end) = self.close_only_position_check() {
            return Some(end);
        }
        let input = Input { quote_ms: now_ms, read_ms: now_ms, symbol: self.symbol.clone(), bid: 0.0, ask: 0.0, kind: "close-only".into() };
        self.program_close_step(&input, "6 e: close-only run: the program sells the call to close with one working order", true);
        if let Some(why) = self.failed.clone() {
            return Some(CloseOnlyEnd::Refused(why));
        }
        if self.broker_pos <= 0 {
            return Some(CloseOnlyEnd::Filled(self.close_only_fill_text()));
        }
        None
    }

    fn close_only_fill_text(&self) -> String {
        match self.tracked.iter().rfind(|t| t.filled_qty > 0) {
            Some(t) => format!("the close {} filled {} of {} at {:.4} (model of the broker: paper)", t.client_order_id, t.filled_qty, t.qty, t.filled_avg),
            None => "the call is no longer held (another process closed it)".into(),
        }
    }

    /// Every `OPTION_POSITION_EVERY_MS`: is the held call still in the account? Gone: another process closed it (or a notice): read the notices.
    fn close_only_position_check(&mut self) -> Option<CloseOnlyEnd> {
        let due = self.opt.as_ref().is_some_and(|o| self.now_ms - o.last_position_read_ms >= OPTION_POSITION_EVERY_MS);
        if !due {
            return None;
        }
        if let Some(o) = self.opt.as_mut() {
            o.last_position_read_ms = self.now_ms;
        }
        let ours = self.opt.as_ref().and_then(|o| o.contract.as_ref()).map(|c| c.0.clone())?;
        let v = self.call(Method::Get, "/v2/positions", None).ok()?;
        let ps = parse_option_positions(&v).ok()?;
        if ps.iter().any(|p| p.symbol == ours) {
            return None;
        }
        // The call is gone from the account. A notice (exercise, assignment, expiry) is not a close: a person reads the account.
        let after = ny_midnight(self.now_ms.div_euclid(1000) - 86_400);
        let notices = match self.call(Method::Get, &format!("/v2/account/activities?activity_types={OPTION_EVENT_TYPES}&after={after}"), None) {
            Ok(Value::Array(n)) => n.len(),
            _ => return None, // not readable: try again at the next read
        };
        self.broker_pos = 0;
        Some(if notices > 0 {
            CloseOnlyEnd::NotFilled(format!("the call {ours} is gone from the account and {notices} expiry, exercise or assignment notice(s) exist: a stop of control 4; a person reads the account"))
        } else {
            CloseOnlyEnd::Filled(format!("the call {ours} is no longer held and no notice exists: another process closed it"))
        })
    }

    /// The end of a close-only run: the journal lines. A failed or refused run cancels its open orders (control 4); a run that reached `--until` leaves
    /// the working close at the broker (a day order: it ends itself at the close of the day).
    pub fn close_only_finish(&mut self, end: &CloseOnlyEnd) {
        self.write_pairs(true);
        let refused = matches!(end, CloseOnlyEnd::Refused(_));
        let open: Vec<String> = self.tracked.iter().filter(|t| t.open()).map(|t| t.client_order_id.clone()).collect();
        if refused && self.tr.is_some() {
            let n = self.cancel_all("close-only run refused or stopped");
            self.log_soft(json!({"kind": "paper_stop", "reason": "close-only run refused or stopped", "dry_run": false, "cancelled": n}));
        }
        self.log_soft(json!({"kind": "paper_close_only_end", "result": end.line(), "sleeve_position": self.broker_pos, "open_orders_left": if refused { Vec::new() } else { open }, "orders_today": self.orders_today}));
        self.stopped = true;
    }

    /// The whole close-only run after the start: the checks of the position and of the window, then the loop until the call is closed or `until_secs`
    /// (seconds after New York midnight). `now_ms` is the clock and `sleep_ms` the wait between two loops (a test gives its own).
    pub fn close_only_run(&mut self, now_ms: &mut dyn FnMut() -> i64, sleep_ms: &mut dyn FnMut(u64), poll_ms: u64, until_secs: i64) -> CloseOnlyEnd {
        let end = self.close_only_run_inner(now_ms, sleep_ms, poll_ms, until_secs);
        self.close_only_finish(&end);
        end
    }

    fn close_only_run_inner(&mut self, now_ms: &mut dyn FnMut() -> i64, sleep_ms: &mut dyn FnMut(u64), poll_ms: u64, until_secs: i64) -> CloseOnlyEnd {
        if self.close_only_held().is_none() {
            return CloseOnlyEnd::NoOption(format!("close-only: the sleeve {} holds no option", self.sleeve_name()));
        }
        // The window may open later today (14:30 of T-1, or 11:30 on an early close): the run waits for it with no request, so one firing in the
        // late morning covers T-1 and T. A window that opens on a later day (or after the end time) ends the run at once.
        loop {
            match self.close_only_window(now_ms()) {
                Err(e) => return CloseOnlyEnd::Refused(e),
                Ok(None) => break,
                Ok(Some(text)) => {
                    let (day, tod) = crate::market::alpaca::ny_day(now_ms().div_euclid(1000));
                    let opens_today = self.close_only_window_start().is_some_and(|(from, secs)| from == day && secs < until_secs && tod < secs);
                    if !opens_today {
                        return CloseOnlyEnd::NotDue(text);
                    }
                    if self.kill_present() {
                        return CloseOnlyEnd::Refused("a kill file exists: no order".into());
                    }
                    sleep_ms(poll_ms);
                }
            }
        }
        loop {
            let now = now_ms();
            if let Some(end) = self.close_only_tick(now) {
                return end;
            }
            if crate::market::alpaca::ny_day(now.div_euclid(1000)).1 >= until_secs {
                let last = self.tracked.iter().rev().find(|t| !t.refused.is_empty()).map(|t| t.refused.join("; "));
                return CloseOnlyEnd::NotFilled(format!("the end time of the run came and the call is still held (position {}){}", self.broker_pos, last.map(|l| format!("; the last refusal: {l}")).unwrap_or_default()));
            }
            sleep_ms(poll_ms);
        }
    }

    // ------------------------------------------------------------ `fa algo close`: a close by a person

    /// One sell of this sleeve's own position (its ledger), never a buy and never more than the ledger position: the stock with a limit of at least
    /// the bid of a fresh, uncrossed quote (`stock_quote`: quote time ms, bid, ask), or the held call with a limit of at least its bid (the quote
    /// tests of 6 c for a close). A day order with the sleeve's client id prefix (`-close-`, or `-closecap-` above the cap), so the ledger balances.
    /// `Ok(text)`: sent (or, in a dry run, what it would send). `Err(reason)`: refused, nothing was sent.
    pub fn close_send(&mut self, now_ms: i64, stock_quote: Result<(i64, f64, f64), String>) -> Result<String, String> {
        if self.close.is_none() || !self.started {
            return Err("not a started close (fa algo close)".into());
        }
        self.now_ms = now_ms;
        let sleeve = self.sleeve_name();
        let shares = self.close.as_ref().map_or(0, |c| c.shares);
        // The option sleeve with no call and shares of the underlying in its ledger (an exercise): the close sells those shares.
        let sell_shares = self.is_option() && self.broker_pos <= 0 && shares > 0;
        if self.broker_pos <= 0 && !sell_shares {
            return Err(format!("sleeve {sleeve} holds nothing in its ledger: nothing to close (a close never buys)"));
        }
        let qty = if sell_shares { shares } else { self.broker_pos.min(LIMITS.max_qty) };
        let mut t = Tracked { decision_id: None, side: Side::Sell, qty, decision_ms: now_ms, written: false, ..Tracked::blank() };
        if sell_shares {
            // The broker must hold them (the ledger reconciled at the start; this read is the second check before the sell).
            let total = self.call(Method::Get, "/v2/positions", None).and_then(|v| parse_positions(&v, &self.symbol).map(|x| x.0)).map_err(|e| format!("the positions are not readable: {e}"))?;
            if total < shares {
                return Err(format!("the account holds {total} {}, below the {shares} of sleeve {sleeve}: nothing is sold", self.symbol));
            }
            match check_close_quote(stock_quote, now_ms) {
                Ok((bid, ask)) => {
                    t.symbol = self.symbol.clone();
                    t.limit = option::cents_up(bid);
                    t.bid = bid;
                    t.ask = ask;
                }
                Err(r) => {
                    let why = r.join("; ");
                    t.refused = r;
                    self.finish_refused(t);
                    return Err(why);
                }
            }
        } else if self.is_option() {
            t.mult = option::MULTIPLIER;
            match self.option_exit() {
                Ok(c) => {
                    t.symbol = c.symbol;
                    t.limit = c.limit;
                    t.bid = c.bid;
                    t.ask = c.ask;
                }
                Err(r) => {
                    let why = r.join("; ");
                    t.refused = r;
                    self.finish_refused(t);
                    return Err(why);
                }
            }
        } else {
            match check_close_quote(stock_quote, now_ms) {
                Ok((bid, ask)) => {
                    t.symbol = self.symbol.clone();
                    t.limit = option::cents_up(bid);
                    t.bid = bid;
                    t.ask = ask;
                }
                Err(r) => {
                    let why = r.join("; ");
                    t.refused = r;
                    self.finish_refused(t);
                    return Err(why);
                }
            }
        }
        self.log_soft(json!({"kind": "paper_note", "note": "a close by a person (fa algo close): a sell of the sleeve's own position", "sleeve": sleeve, "qty": qty, "symbol": t.symbol}));
        self.submit(t);
        let last = self.tracked.last().ok_or("no order")?;
        if !last.refused.is_empty() {
            return Err(last.refused.join("; "));
        }
        let what = format!("sell {} {} limit {:.2} day (client_order_id {})", last.qty, last.symbol, last.limit, last.client_order_id);
        Ok(if last.dry { format!("DRY RUN: would send {what}") } else { format!("sent {what}, status {}", last.status) })
    }

    /// The close order after a send: it is read every `POLL_EVERY_MS` and cancelled after `ORDER_TTL_MS` (the cancel counts as an order).
    /// `Some((status, filled, qty, average price))` when it is final (or a dry run).
    pub fn close_poll(&mut self, now_ms: i64) -> Option<(String, i64, i64, f64)> {
        self.now_ms = now_ms;
        self.poll_orders();
        let t = self.tracked.last()?;
        t.done().then(|| (if t.dry { "dry run".to_string() } else { t.status.clone() }, t.filled_qty, t.qty, t.filled_avg))
    }

    /// The end of a close: the journal lines, and no open order is left (an open one is cancelled when the hook is dropped).
    pub fn close_finish(&mut self) -> Option<String> {
        self.write_pairs(true);
        let open = self.tracked.iter().any(Tracked::open);
        let last = self.tracked.last().map(|t| (t.client_order_id.clone(), t.status.clone(), t.filled_qty));
        self.log_soft(json!({"kind": "paper_close_end", "order": last.as_ref().map(|l| &l.0), "status": last.as_ref().map(|l| &l.1), "filled_qty": last.as_ref().map(|l| l.2), "sleeve_position": self.broker_pos, "open_order_left": open}));
        if !open {
            self.stopped = true;
        }
        self.failed.clone()
    }

    /// An order is ours when its client id has our prefix of the day AND is in the journal (this run or an earlier run of the day).
    pub(super) fn is_ours(&self, client_order_id: &str) -> bool {
        let date = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        is_sleeve_or_close_id(client_order_id, &self.sleeve_name(), &self.strategy, &self.tag()) && client_order_id.starts_with(&format!("fa-{date}-")) && self.seen_ids.contains(client_order_id)
    }

    /// The broker day P&L: cash flow of the fills plus the position at the mid.
    pub fn day_pnl(&self) -> f64 {
        match self.opt.as_ref().filter(|_| self.is_option()) {
            // Control 6 e: a long option is marked at its bid (zero with no bid), 100 shares for each contract.
            Some(o) => self.cash_flow + self.broker_pos as f64 * o.mark * option::MULTIPLIER as f64,
            None => self.cash_flow + self.broker_pos as f64 * self.last_mid,
        }
    }
}
