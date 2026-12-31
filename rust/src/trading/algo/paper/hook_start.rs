use super::*;

impl PaperHook {
    pub(super) fn call_with(&mut self, method: Method, path: &str, body: Option<&str>, use_budget: bool, count_errors: bool) -> Result<Value, String> {
        if use_budget && !self.budget.take(self.now_ms) {
            return Err("the request budget of the minute is used".into());
        }
        if !use_budget && self.tr.is_some() {
            // A call at a stop does not wait for the budget, but it counts in it (the sleeve's 100 a minute).
            self.budget.force(self.now_ms);
        }
        let url = paper_url(path)?;
        let result = match self.tr.as_mut() {
            Some(t) => t.send(method, &url, body),
            None => return Err("dry run: no request is made".into()),
        };
        let out = match result {
            Err(e) => Err(format!("transport: {}", self.clean(&e))),
            Ok(r) if (200..300).contains(&r.status) => {
                if r.body.trim().is_empty() {
                    Ok(Value::Null)
                } else {
                    serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
                }
            }
            Ok(r) => Err(format!("HTTP {}: {}", r.status, self.clean(&r.body))),
        };
        // A refusal of a possible wash trade (HTTP 403, "wash trade") is a refusal of the order, not an API error: it does not count.
        let wash = matches!(&out, Err(e) if is_wash_refusal(e));
        if !count_errors || wash {
            // no change of the error count
        } else if out.is_err() {
            self.api_errors += 1;
            if self.api_errors >= MAX_API_ERRORS {
                self.failed.get_or_insert(format!("{MAX_API_ERRORS} API errors in a row"));
            }
        } else {
            self.api_errors = 0;
        }
        out
    }

    /// Dry run: nothing to read. Returns the lines for the run log.
    pub fn start_dry(&mut self) -> Vec<String> {
        self.paper_check = "not checked (dry run)".into();
        vec![
            "DRY RUN: no order request and no request to the trading host is made. Use --send to send orders to the paper account.".into(),
            "  the limits that need the account (capital, cash, gross, liquidity) are not evaluated in a dry run".into(),
        ]
    }

    /// Real run: the account check, then the state from the broker (the sleeve peak, the position, our orders of today with their fills, the open
    /// orders). Any failure refuses the run, and a refusal is written to the journal. The local journal and the peak file are a second record:
    /// the cap, the next client id and the day P&L take the larger of the two counts (the less favourable P&L).
    pub fn start(&mut self, now_ms: i64, adv: Result<f64, String>, peak_file: &Path) -> Result<Vec<String>, String> {
        match self.start_inner(now_ms, adv, peak_file) {
            Ok(lines) => Ok(lines),
            Err(e) => {
                self.log_soft(json!({"kind": "paper_start_refused", "reason": e}));
                Err(e)
            }
        }
    }

    fn start_inner(&mut self, now_ms: i64, adv: Result<f64, String>, peak_file: &Path) -> Result<Vec<String>, String> {
        self.now_ms = now_ms;
        let closing = self.close.is_some();
        if self.close_only && (!self.is_option() || closing) {
            return Err("--close-only is a run of the option sleeve (--instrument option), and it is not a close by a person".into());
        }
        let acct = match self.call(Method::Get, "/v2/account", None).and_then(|v| parse_paper_account(&v)) {
            Ok(a) => a,
            Err(e) => {
                self.paper_check = "no".into();
                return Err(format!("account check failed (paper: no): {e}. No order was sent"));
            }
        };
        self.paper_check = "yes".into();
        let (symbol, strategy) = (self.symbol.clone(), self.strategy.clone());
        let now_secs = now_ms.div_euclid(1000);
        // `fa algo close`: a kill file refuses it unless --after-kill. The journal records the flag.
        if let Some((after_kill, dry)) = self.close.as_ref().map(|c| (c.after_kill, c.dry)) {
            let kill = self.kill_present();
            if kill && !after_kill {
                return Err("a kill file exists (the STOP file of this machine or trading/algo/KILL): a close by a person after a kill needs --after-kill".into());
            }
            self.log(json!({"kind": "paper_close_start", "sleeve": self.sleeve_name(), "after_kill": after_kill, "kill_file_present": kill, "dry_run": dry, "host_machine": host_name()}))?;
        }
        // The stops that refuse a run do not refuse a close by a person (that is when a person closes): they are notes then.
        let mut notes: Vec<String> = vec![];
        // Control 4 (item 2): a stop of this sleeve, or an account stop, earlier today (in any container) holds the sleeve for the day: no order that
        // opens or adds. A close by a person and the close-only run of 6 e may run. The markers not readable: no start.
        let today_ny = crate::market::alpaca::ny_day(now_secs).0;
        let marks = self.call(Method::Get, "/v2/watchlists", None).and_then(|v| parse_stop_markers(&v)).map_err(|e| format!("the stop markers are not readable ({e}): no start (control 4)"))?;
        if let Some(why) = stop_mark_refusal(&marks, &self.sleeve_name(), &today_ny) {
            if !closing && !self.close_only {
                return Err(why);
            }
            notes.push(format!("{why}: a close may run"));
        }
        // The account daily loss stop (on the sum of the sleeves): its base must be known.
        if acct.last_equity.is_none() {
            let why = "the account has no readable equity of the day before (last_equity): the account daily loss stop cannot be checked".to_string();
            if !closing {
                return Err(format!("{why}, so no start"));
            }
            notes.push(why);
        }
        if self.running_pct.is_none() {
            if !closing && !self.close_only {
                return Err(RUNNING_NOT_KNOWN.into());
            }
            notes.push("the sleeves that run were not read, so the account daily loss stop is not calculated: a close may run".into());
        }
        if let Some(why) = self.running_pct.and_then(|pct| account_loss_stop(&acct, pct)) {
            if !closing {
                self.record_stop(ACCOUNT_SCOPE);
                return Err(why);
            }
            notes.push(format!("{why}: a close by a person may run after the account stop"));
        }
        let (sleeve, option_run) = (self.sleeve_name(), self.is_option());
        let adjustments = self.adjustments.clone();
        let (st, extra) = {
            let (s, e) = read_sleeve_state(&mut |path: &str| self.call(Method::Get, path, None), &sleeve, &symbol, &strategy, option_run, now_secs, &adjustments)?;
            (s, if option_run { Some(e) } else { None })
        };
        // The account stop: a fall of 10% from the peak of the account equity (the sum of the sleeves).
        let peak = match sleeve_peak(peak_file, acct.equity, st.history_peak) {
            Ok(p) => p,
            Err(e) if closing => {
                notes.push(format!("{e}: a close by a person may run after the account stop"));
                st.history_peak.max(acct.equity)
            }
            Err(e) => return Err(e),
        };
        // The trading window moves with the close of an early-close day, so each run reads the calendar and refuses to start when it cannot.
        // Step B (control 6 e) reads the next 45 days (the last trading days before an expiry); step A reads today.
        let today = crate::market::alpaca::ny_day(now_secs).0;
        let cal = if self.is_option() {
            let end = crate::trading::calendar::parse_iso(&today).map(|d| crate::trading::calendar::iso(d + option::MAX_DAYS)).ok_or("the date is not valid")?;
            self.read_calendar(&today, &end)
        } else {
            self.call(Method::Get, &format!("/v2/calendar?start={today}&end={today}"), None).map_err(|e| format!("the market calendar is not readable: {e}")).and_then(|v| option::MarketCalendar::parse(&v))
        }
        .map_err(|e| format!("{e}: the run does not start without the calendar (trading window, control 6 e)"))?;
        self.day_close = Some(cal.close_of(&today).ok_or_else(|| format!("today {today} is not a trading day in the market calendar: the run does not start"))?);
        let qty = st.held.qty;
        let held_symbol = extra.as_ref().and_then(|e| e.positions.first()).map(|p| p.symbol.clone());
        check_position_is_ours(qty, st.ours_net_all.unwrap_or(0), held_symbol.as_deref().unwrap_or(&symbol))?;
        if let Some(e) = extra.as_ref().filter(|e| e.notices > 0) {
            // A notice refuses the start of a run. It does not refuse a close by a person: after a notice a person closes what the event left.
            if !closing {
                return Err(format!("{} expiry, exercise or assignment notice(s) of the last 7 days: a stop of control 4 (control 6 e); the run sends no order and a person reads the account", e.notices));
            }
            notes.push(format!("the broker notice(s) of the last 7 days {}: a close by a person may run after a notice", e.notice_list.join(", ")));
        }
        if let (Some(c), Some(e)) = (self.close.as_mut(), extra.as_ref()) {
            c.notices = e.notice_list.clone();
            c.shares = e.underlying_held;
        }
        if st.foreign_open != 0 {
            return Err(format!("the account has open orders for {symbol} with no known sleeve prefix ({}): not ours, so no sleeve starts; tell the Head of Staff", st.foreign_open));
        }
        // A close-only run may start while an order of its sleeve is open: it is the close of the main loop (another process), which the run follows.
        if st.open_orders != 0 && self.close_only {
            notes.push(format!("sleeve {sleeve} has {} open order(s) for {symbol}: the close-only run follows a sell of the held call and sends no second close while one is open", st.open_orders));
        } else if st.open_orders != 0 {
            return Err(format!("sleeve {sleeve} has open orders for {symbol} from an earlier firing ({}): no start while one is open (a restart reads the open orders before it sends)", st.open_orders));
        }
        let mult = self.mult();
        // The P&L of the sleeve at each daily close of its history (M1): its fills, its broker events and its adjustments, marked at the daily closes.
        let (path, cash_all, other_today_cash, prices_before) = match self.sleeve_path(&st.steps, &today) {
            Ok(x) => x,
            Err(e) if closing => {
                notes.push(e);
                sleeve_pnl_path(&st.steps, &Default::default(), &[], &today)
            }
            Err(e) => return Err(e),
        };
        // The day P&L from the fills at the broker. A position from an earlier day is valued from the close of the day before.
        let today_net = net_filled(&st.today) + st.other_today_qty;
        let carried = qty - today_net;
        // The base of a carried position: the broker's close of the day before; when the position is gone today (sold, or removed by an event or an
        // adjustment), the last price before today from the sleeve's history (its last daily close or fill).
        let today_symbols: Vec<&str> = st.today.iter().map(|o| o.symbol.as_str()).chain(st.steps.iter().filter(|x| x.date == today && x.kind != "fill").map(|x| x.symbol.as_str())).collect();
        let base = st.held.last_day_price.or(st.held.avg_entry).filter(|_| qty != 0).or_else(|| today_symbols.iter().find_map(|sym| prices_before.get(*sym).copied()));
        let mut carried_adjust = 0.0;
        if carried != 0 {
            let Some(b) = base else {
                return Err(format!("our orders of today net {today_net} and the account holds {qty} {symbol}: the day P&L cannot be set: position not ours: tell the Head of Staff"));
            };
            carried_adjust = -(carried as f64) * b * mult as f64;
        }
        let entry = if qty != 0 { Some(st.held.avg_entry.or(st.held.last_day_price).ok_or("the position has no readable entry price")?) } else { None };
        let adv = if closing { adv.ok() } else { Some(adv.map_err(|e| format!("the 20-day dollar volume is not known ({e}): the liquidity limit cannot be checked"))?) };
        // Merge with the local journal (a second record). The events and adjustments of today are in neither, so both get them.
        let broker_cf: f64 = st.today.iter().map(DayOrder::cash_flow).sum::<f64>() + other_today_cash;
        let opt = self.is_option();
        // The journal knows only the orders of its own container: compare it with the broker's fills of the same client ids (2026-12-08), and only
        // the ids of no other sleeve (the client id prefix decides the sleeve; an id of no known sleeve stays in: fail closed).
        let sleeve = self.sleeve_name();
        let mine: std::collections::BTreeMap<&str, (f64, f64, f64)> = self.prior_cash.iter().filter(|(cid, x)| x.0 == opt && known_sleeve_of(cid).is_none_or(|k| k == sleeve.as_str())).map(|(cid, x)| (cid.as_str(), (x.1, x.2, x.3))).collect();
        let journal_has_fills = !mine.is_empty();
        let (ids, journal_cf) = journal_cash_by_chain(&st.chain_orders, &mine)?;
        let broker_cf_ids: f64 = st.today.iter().filter(|o| ids.contains(&o.client_order_id)).map(DayOrder::cash_flow).sum();
        if (broker_cf_ids - journal_cf).abs() > 0.005 && journal_has_fills {
            self.log_soft(json!({"kind": "paper_note", "note": "the fills of the local journal and of the broker differ for the same orders: the lower cash flow is used", "journal_cash_flow": journal_cf, "broker_cash_flow_same_orders": broker_cf_ids, "broker_cash_flow": broker_cf}));
        }
        self.cash_flow = start_day_cash_flow(broker_cf, broker_cf_ids, journal_cf, journal_has_fills) + carried_adjust;
        self.broker_pos = qty;
        self.start_position = entry.map(|e| (qty, e));
        self.orders_today = self.orders_today.max(counted_orders(&st.today));
        if let (Some(o), Some(p)) = (self.opt.as_mut(), extra.as_ref().and_then(|e| e.positions.first())) {
            o.contract = option::parse_occ(&p.symbol).map(|occ| (p.symbol.clone(), occ.expiry));
        }
        self.counter = self.counter.max(st.today.iter().filter_map(|o| o.counter).max().unwrap_or(0));
        self.seen_ids.extend(st.all_ids.iter().cloned());
        self.known_ids = st.today.iter().map(|o| o.client_order_id.clone()).collect();
        if let Some(c) = self.close.as_mut() {
            c.cap_used = st.today.iter().any(|o| is_close_cap_id(&o.client_order_id, &sleeve));
        }
        let recent: Vec<i64> = st.today.iter().filter_map(|o| o.submitted_ms).filter(|m| *m > now_ms - 60_000).collect();
        self.sent_ms.retain(|m| *m > now_ms - 60_000);
        if recent.len() > self.sent_ms.len() {
            self.sent_ms = recent.into();
        }
        let capital = self.sleeve_capital(acct.equity);
        // The mark of the position: the broker mark of a stock; the bid of a held call (the same mark as in the run: control 6 e).
        let mark_price = match held_symbol.clone().filter(|_| option_run && qty != 0) {
            Some(sym) => {
                let bid = self.option_bid(&sym).map_err(|e| format!("the bid of the held contract {sym} is not readable ({e}): the sleeve stop cannot be checked, so no start"))?;
                if let Some(o) = self.opt.as_mut() {
                    o.mark = bid;
                }
                Some(bid)
            }
            None => st.mark_price,
        };
        // The sleeve stop (G5): a fall of 10% of the sleeve capital from the peak of the sleeve P&L (its own fills, events and marks, the whole history).
        let sleeve_pnl = cash_all + qty as f64 * mark_price.unwrap_or(0.0) * mult as f64 + extra.as_ref().map_or(0.0, |e| e.underlying_value);
        if qty != 0 && mark_price.is_none() {
            return Err(format!("the position of sleeve {sleeve} has no broker mark: the sleeve stop cannot be checked, so no start"));
        }
        // The peak: the largest of 0, the local file, the P&L at each daily close of the history (rebuilt from the broker at each start, so a new
        // container has it too) and the P&L now. The file is written back.
        let path_peak = path.iter().map(|(_, x)| *x).fold(sleeve_pnl, f64::max);
        let peak_path = sleeve_peak_path(peak_file, &sleeve);
        let pnl_peak = match sleeve_pnl_peak(&peak_path, path_peak) {
            Ok(p) => p,
            Err(e) if closing => {
                notes.push(e);
                path_peak.max(0.0)
            }
            Err(e) => return Err(e),
        };
        self.sleeve_peak_file = Some(peak_path);
        self.peak_written = pnl_peak;
        // ONE basis with the report (`sleeve_stop_numbers`): the start capital of the first-fill day, the value at the previous close, the own peak.
        let first_fill = st.steps.iter().map(|x| x.date.as_str()).min();
        let start_capital = match sleeve_start_capital(&st.history_points, first_fill, self.sleeve_share(), acct.last_equity) {
            Some(c) => c,
            None if closing => capital,
            None => return Err(format!("the account equity of the first fill of sleeve {sleeve} ({}) is not in the broker history: its start capital is not known, so no start", first_fill.unwrap_or(""))),
        };
        let numbers = sleeve_stop_numbers(start_capital, &path, sleeve_pnl, &today, pnl_peak);
        self.start_capital = start_capital;
        self.prev_close_value = numbers.prev_value;
        self.stop_numbers = Some(numbers.clone());
        self.sleeve_stop_usd = numbers.drawdown_limit;
        if numbers.drawdown_stop() {
            let why = format!("the sleeve stop of {sleeve}: its value {:.2} USD is {:.2} USD below its peak {:.2} USD, at least {}% of the peak (its start capital {start_capital:.2} USD; only this sleeve stops)", numbers.value, numbers.peak_value - numbers.value, numbers.peak_value, LIMITS.sleeve_stop_pct);
            if !closing {
                self.record_stop(&sleeve);
                return Err(why);
            }
            notes.push(format!("{why}: a close by a person may run after the sleeve stop"));
        }
        self.sleeve_pnl_peak = pnl_peak;
        // The shares of an exercise that the option sleeve holds are kept at their mark of the start (the run trades the call only).
        self.sleeve_pnl_offset = cash_all - broker_cf - carried_adjust + extra.as_ref().map_or(0.0, |e| e.underlying_value);
        self.own_rest = Some(st.own_rest.clone());
        self.facts = Facts { capital: Some(capital), cash: Some(acct.cash), gross: Some(st.own_gross), account_gross: Some(st.gross), account_equity: Some(acct.equity), running_pct: self.running_pct, position_qty: Some(qty), adv, ..Facts::default() };
        self.day_loss_limit = numbers.day_limit;
        for n in &notes {
            self.log_soft(json!({"kind": "paper_note", "note": n}));
        }
        self.log(json!({"kind": "paper_start", "instrument": if self.is_option() { "option" } else { "stock" }, "option_symbol": held_symbol, "host_machine": host_name(), "paper": "yes", "capital": capital, "account_equity": acct.equity, "running_sleeves_pct": self.running_pct, "cash": acct.cash, "peak_equity": peak, "history_peak_equity": st.history_peak, "day_loss_limit": self.day_loss_limit, "adv_20d_dollars": adv,
                        "position_qty": qty, "position_entry": entry, "orders_today_at_broker": st.today.len(), "orders_today_counted": self.orders_today, "next_counter": self.counter + 1, "day_cash_flow": self.cash_flow, "sleeve_pnl": sleeve_pnl, "sleeve_pnl_peak": pnl_peak, "close_by_person": closing}))?;
        self.started = true;
        let mut lines = vec![
            "account check: paper: yes (host constant, status ACTIVE or PAPER_ONLY, no block; the account number is never printed or saved)".to_string(),
            format!("  sleeve capital {capital:.2} USD ({}% of the account equity {:.2} USD), cash {:.2} USD, sleeve peak {peak:.2} USD (of the account equity: largest of the 1-month broker history {:.2}, the equity and the local file), daily loss limit {:.2} USD ({}% of the sleeve capital)", capital / acct.equity * 100.0, acct.equity, acct.cash, st.history_peak, self.day_loss_limit, LIMITS.day_loss_pct),
            format!("  sleeve P&L {sleeve_pnl:.2} USD, its peak {pnl_peak:.2} USD (rebuilt from the broker history at {} daily close(s), the local file and 0)", path.len()),
            format!("  20-day dollar volume {} (IEX volume only, so the liquidity check is stricter than the real market)", adv.map_or("not read (a close only sells)".to_string(), |a| format!("{a:.0} USD"))),
            format!("  state from the broker: our orders of today {} (counted for the cap of {}: {}), next client id counter {}, day cash flow {:.2} USD", st.today.len(), LIMITS.orders_per_day, self.orders_today, self.counter + 1, self.cash_flow),
        ];
        lines.extend(notes.iter().map(|n| format!("  NOTE: {n}")));
        match entry {
            Some(e) => lines.push(format!("  the account holds {qty} {} (average entry {e:.2}): it equals the net fills of our orders, so this run continues it (the rule may sell it; long only stays)", held_symbol.as_deref().unwrap_or(&symbol))),
            None => lines.push("  the account holds no position and no open order for the symbol".to_string()),
        }
        Ok(lines)
    }

    /// The bid of an option contract from the feed (inside the request budget), zero with no bid (control 6 e).
    fn option_bid(&mut self, sym: &str) -> Result<f64, String> {
        if !self.budget.take(self.now_ms) {
            return Err("the request budget of the minute is used".into());
        }
        let o = self.opt.as_mut().ok_or("no option feed")?;
        let v = o.feed.quotes(&[sym.to_string()])?;
        Ok(option::mark_bid(v.iter().find(|q| q.symbol == sym)))
    }

    /// The P&L path of the sleeve (`sleeve_pnl_path`) with the daily closes of its symbols from its first step to today. With steps and no source of
    /// the closes, or a failed read, it is an error (fail closed: the peak cannot be rebuilt).
    fn sleeve_path(&mut self, steps: &[PnlStep], today: &str) -> Result<PnlPath, String> {
        if steps.is_empty() {
            return Ok(sleeve_pnl_path(steps, &Default::default(), &[], today));
        }
        let mut symbols: Vec<String> = steps.iter().map(|s| s.symbol.clone()).collect();
        symbols.sort();
        symbols.dedup();
        let from = steps.iter().map(|s| s.date.clone()).min().unwrap_or_else(|| today.to_string());
        if !self.budget.take(self.now_ms) {
            return Err("the request budget of the minute is used: the daily closes are not read, so the peak of the sleeve P&L cannot be rebuilt (fail closed)".into());
        }
        let read = match self.closes.as_mut() {
            Some(c) => c(&symbols, &from, today),
            None => Err("no source of the daily closes".into()),
        };
        let list = read.map_err(|e| format!("the daily closes are not readable ({}): the peak of the sleeve P&L cannot be rebuilt (fail closed)", self.clean(&e)))?;
        let mut closes: std::collections::BTreeMap<(String, String), f64> = Default::default();
        let mut days: Vec<String> = steps.iter().map(|s| s.date.clone()).collect();
        for (sym, d, c) in list {
            if c.is_finite() && c > 0.0 {
                days.push(d.clone());
                closes.insert((sym, d), c);
            }
        }
        days.retain(|d| d.as_str() < today);
        days.sort();
        days.dedup();
        Ok(sleeve_pnl_path(steps, &closes, &days, today))
    }

    /// The sleeve's own gross exposure now, from a positions reply: its ledger of the start, and the position of the run (`broker_pos`).
    pub(super) fn own_gross(&self, v: &Value) -> Result<f64, String> {
        let mut own = self.own_rest.clone().ok_or("the ledger of the sleeve is not known")?;
        if self.broker_pos != 0 {
            let symbol = match self.opt.as_ref().filter(|_| self.is_option()) {
                Some(o) => o.contract.as_ref().map(|c| c.0.clone()).ok_or("the held contract is not known")?,
                None => self.symbol.clone(),
            };
            own.push((symbol, self.broker_pos * UNITS_PER_SHARE));
        }
        sleeve_gross(v, &own)
    }

    /// One read of the positions for the checks of an order.
    fn read_positions(&mut self) -> Result<PositionsRead, String> {
        let v = self.call(Method::Get, "/v2/positions", None)?;
        if self.is_option() {
            let (_, gross) = parse_positions(&v, "")?;
            let opts = parse_option_positions(&v)?;
            let want = self.opt.as_ref().and_then(|o| o.contract.as_ref()).map(|c| c.0.clone()).unwrap_or_default();
            let qty = opts.iter().filter(|p| p.symbol == want).map(|p| p.qty).sum();
            return Ok((qty, gross, Some(opts.len()), self.own_gross(&v)));
        }
        let (q, g) = parse_positions(&v, &self.symbol)?;
        Ok((q, g, None, self.own_gross(&v)))
    }

    /// Fresh account facts for one order. A failed read leaves the fact `None`, so the order is refused.
    pub(super) fn refresh(&mut self) {
        self.facts.capital = None;
        self.facts.cash = None;
        self.facts.gross = None;
        self.facts.account_gross = None;
        self.facts.account_equity = None;
        self.facts.position_qty = None;
        self.facts.option_positions = None;
        self.facts.sleeve_cash = None;
        if !self.day_loss_limit.is_finite() {
            return; // not started: nothing is read
        }
        if let Ok(a) = self.call(Method::Get, "/v2/account", None).and_then(|v| parse_paper_account(&v)) {
            self.facts.capital = Some(self.sleeve_capital(a.equity));
            self.facts.cash = Some(a.cash);
            self.facts.account_equity = Some(a.equity);
            self.facts.sleeve_cash = a.last_equity.and_then(|l| self.sleeve_own_cash(l));
            if self.close.is_none() {
                self.account_stop_check(&a);
            }
        }
        // The position of the checks is this sleeve's own (its ledger: the start position and the fills of this run), never the broker total: a sell
        // of this sleeve never sells another sleeve's shares (long only by sleeve). The broker total must hold it; else the position is not known.
        if let Ok((total, all, _, own_gross)) = self.read_positions() {
            self.facts.account_gross = Some(all);
            match own_gross {
                Ok(g) => self.facts.gross = Some(g),
                Err(e) => self.log_soft(json!({"kind": "paper_note", "note": format!("the gross exposure of the sleeve is not known, so a buy is refused: {e}")})),
            }
            let own = self.broker_pos;
            if total >= own {
                self.facts.position_qty = Some(own);
                self.facts.option_positions = self.is_option().then_some(usize::from(own != 0));
            } else {
                self.log_soft(json!({"kind": "paper_note", "note": "the broker total is below the position of this sleeve: the position is not known, so the order is refused", "broker_total": total, "sleeve_position": own}));
            }
        }
    }

    /// S3: the sleeve's own cash: its capital share of `last_equity`, less its own position at the mark (the bid of a call, the last mid of a
    /// stock), less its open buy orders at their limit. `None` when a held position has no mark (the buy is then refused: fail closed).
    pub(super) fn sleeve_own_cash(&self, last_equity: f64) -> Option<f64> {
        let mark = match self.opt.as_ref().filter(|_| self.is_option()) {
            Some(o) => o.mark,
            None => self.last_mid,
        };
        if self.broker_pos != 0 && !(mark > 0.0) {
            return None;
        }
        let own = self.broker_pos as f64 * mark * self.mult() as f64;
        let open_buys: f64 = self.tracked.iter().filter(|t| t.open() && t.side == Side::Buy).map(|t| (t.qty - t.filled_qty) as f64 * t.limit * t.mult as f64).sum();
        Some(self.sleeve_capital(last_equity) - own - open_buys)
    }

    /// Control 4 (item 2): write the marker of a stop that holds for the day, so that a later start in any container reads it. Not confirmed after
    /// `STOP_MARKER_TRIES`: the run stays stopped and writes the ALERT line. A dry run writes nothing.
    pub(super) fn record_stop(&mut self, scope: &str) {
        if self.tr.is_none() {
            return;
        }
        let today = crate::market::alpaca::ny_day(self.now_ms.div_euclid(1000)).0;
        let r = write_stop_marker(&mut |m: Method, p: &str, b: Option<&str>| self.call_critical(m, p, b), scope, &today);
        match r {
            Ok(()) => self.log_soft(json!({"kind": "paper_stop_marker", "marker": stop_marker_name(scope, &today)})),
            Err(e) => {
                let line = stop_marker_alert(scope, self.now_ms.div_euclid(1000), &e);
                println!("  {line}");
                self.log_soft(json!({"kind": "paper_alert", "alert": line}));
            }
        }
    }

    /// The account daily loss stop: it stops this run (each sleeve's run reads it, so all sleeves stop).
    fn account_stop_check(&mut self, a: &Account) {
        if let Some(why) = self.running_pct.and_then(|pct| account_loss_stop(a, pct)) {
            if self.failed.is_none() {
                self.log_soft(json!({"kind": "paper_error", "stage": "account daily loss stop", "error": why}));
                self.stop_scope = Some(ACCOUNT_SCOPE.into());
            }
            self.failed.get_or_insert(why);
        }
    }

    /// The stops in each loop of a real run after the start: the account daily loss (a read of the account every 30 s, inside the budget), the daily
    /// loss of the sleeve and the sleeve stop. Each sets `failed`, so the engine stops this run.
    pub(super) fn stop_checks(&mut self) {
        if self.tr.is_none() || !self.started || self.failed.is_some() || self.close.is_some() {
            return;
        }
        if self.now_ms - self.last_account_read_ms >= ACCOUNT_READ_EVERY_MS && self.budget.left(self.now_ms) > 0 {
            self.last_account_read_ms = self.now_ms;
            if let Ok(a) = self.call(Method::Get, "/v2/account", None).and_then(|v| parse_paper_account(&v)) {
                self.account_stop_check(&a);
            }
        }
        // ONE basis with the report: the value now against the value at the previous close, and against the own peak.
        let pnl = self.sleeve_pnl();
        let value = self.start_capital + pnl;
        if self.failed.is_none() && self.prev_close_value - value > self.day_loss_limit {
            self.stop_scope = Some(self.sleeve_name());
            self.failed = Some(format!("paper daily loss stop of sleeve {}: its value {value:.2} USD is {:.2} USD below its value at the previous close {:.2} USD, more than {}% of it (only this sleeve stops)", self.sleeve_name(), self.prev_close_value - value, self.prev_close_value, LIMITS.day_loss_pct));
        }
        self.sleeve_pnl_peak = self.sleeve_pnl_peak.max(pnl);
        self.sleeve_stop_usd = (self.start_capital + self.sleeve_pnl_peak) * LIMITS.sleeve_stop_pct / 100.0;
        // The local file follows a new peak (M1: a restart on this machine keeps it; a new container rebuilds it from the broker history).
        if self.sleeve_pnl_peak > self.peak_written + 0.005 {
            self.write_peak();
        }
        if self.failed.is_none() && self.sleeve_pnl_peak - pnl >= self.sleeve_stop_usd {
            self.stop_scope = Some(self.sleeve_name());
            self.failed = Some(format!("the sleeve stop of {}: its value {value:.2} USD is {:.2} USD below its peak {:.2} USD ({}% of the peak; only this sleeve stops)", self.sleeve_name(), self.sleeve_pnl_peak - pnl, self.start_capital + self.sleeve_pnl_peak, LIMITS.sleeve_stop_pct));
        }
    }

    /// Write the peak of the sleeve P&L to the local file (the larger of the file and the peak of this run). A failure is a journal note.
    pub(super) fn write_peak(&mut self) {
        let Some(path) = self.sleeve_peak_file.clone() else { return };
        match sleeve_pnl_peak(&path, self.sleeve_pnl_peak) {
            Ok(p) => self.peak_written = p,
            Err(e) => self.log_soft(json!({"kind": "paper_note", "note": format!("the peak file of the sleeve P&L was not written: {e}")})),
        }
    }
}
