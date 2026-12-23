use super::*;

/// All reads of the start of a sleeve after the account check (GET only): the positions, the whole order history (the ledger of every known sleeve
/// and the reconcile with the broker total), this sleeve's position and orders, the open orders, and for an option run the exercise notices.
/// `underlying` is the symbol of the run; an option run holds options of it, found by the option symbol.
pub fn read_sleeve_state(get: &mut dyn FnMut(&str) -> Result<Value, String>, sleeve: &str, underlying: &str, strategy: &str, option_run: bool, now_secs: i64, adjustments: &[Adjustment]) -> Result<(BrokerState, OptExtra), String> {
    let date = crate::market::alpaca::ny_day(now_secs).0;
    let (history, history_points) = history_peak(get)?;
    let pos_reply = get("/v2/positions").map_err(|e| format!("positions: {e}"))?;
    let (_, gross) = parse_positions(&pos_reply, "").map_err(|e| format!("positions: {e}"))?;
    let acct_pos = parse_all_positions(&pos_reply).map_err(|e| format!("positions: {e}"))?;
    let all = follow_replace_chains(read_order_history(get, LEDGER_FROM)?)?;
    let replaced: HashSet<&str> = all.iter().filter_map(|o| o["replaces"].as_str().filter(|p| !p.is_empty())).collect();
    let chain_orders: Vec<Value> = all.iter().filter(|o| o["replaces"].as_str().is_some_and(|p| !p.is_empty()) || o["id"].as_str().is_some_and(|id| replaced.contains(id))).cloned().collect();
    // The ledger: the orders of the known sleeves, the option events of the broker (expiry, exercise, assignment) and the adjustments of the file.
    let events = read_option_events(get)?;
    let ledger = build_ledger(&ledger_orders(&all)?, &events, adjustments)?;
    reconcile(&acct_pos.iter().map(|p| (p.symbol.clone(), p.units)).collect::<Vec<_>>(), &ledger)?;
    let led = ledger_positions(&ledger);
    let (tag, mult) = if option_run { (option_tag(underlying), option::MULTIPLIER) } else { (underlying.to_string(), 1) };
    let ok = |s: &str| if option_run { option::is_option_of(s, underlying) } else { s == underlying };
    // This sleeve's position: by the symbol (step A), or by the option symbol (step B: at most one).
    let own_rest: Vec<(String, i64)> = led.iter().filter(|(sym, _)| !ok(sym)).filter_map(|(sym, m)| m.get(sleeve).filter(|q| **q != 0).map(|q| (sym.clone(), *q))).collect();
    let own_all: Vec<(String, i64)> = led.iter().filter_map(|(sym, m)| m.get(sleeve).map(|q| (sym.clone(), *q))).collect();
    let own_gross = sleeve_gross(&pos_reply, &own_all).map_err(|e| format!("the gross exposure of sleeve {sleeve}: {e}"))?;
    // This run trades whole shares (or contracts): its own entries are converted from units; a fraction is an error (fail closed).
    let mine: Vec<(String, i64)> = led.iter().filter(|(sym, _)| ok(sym)).filter_map(|(sym, m)| m.get(sleeve).filter(|q| **q != 0).map(|q| whole_shares(*q, &format!("the ledger of sleeve {sleeve} in {sym}")).map(|w| (sym.clone(), w)))).collect::<Result<_, _>>()?;
    if mine.len() > 1 {
        return Err(format!("the ledger of sleeve {sleeve} holds {} option positions: position not ours: tell the Head of Staff (control 6 a allows one)", mine.len()));
    }
    let (held_symbol, qty) = mine.first().cloned().unwrap_or((underlying.to_string(), 0));
    let ap = acct_pos.iter().find(|p| p.symbol == held_symbol);
    let held = HeldPosition { qty, avg_entry: ap.and_then(|p| p.avg_entry), last_day_price: ap.and_then(|p| p.last_day_price) };
    let mark_price = ap.and_then(|p| p.current_price.or(p.last_day_price).or(p.avg_entry));
    // The orders of the sleeve: of its instrument, and (the option sleeve) a person's close of the shares that an exercise left (`fa algo close`).
    let own = parse_order_list(&all, sleeve, strategy, &tag, &|s: &str| sleeve_symbol_ok(option_run, underlying, s), mult, None).map_err(|e| format!("our orders: {e}"))?;
    let today: Vec<DayOrder> = own.iter().filter(|o| o.client_order_id.starts_with(&format!("fa-{date}-"))).cloned().collect();
    // The entries of this sleeve that are not orders: the broker events (`ev-`) and the adjustments (`aj-`).
    let synthetic: Vec<&LedgerOrder> = ledger.iter().filter(|o| o.sleeve == sleeve && !o.cid.starts_with("fa-")).collect();
    let synth_whole = |o: &LedgerOrder| whole_shares(o.side.sign() * o.filled_units, &format!("the ledger entry {}", o.cid));
    let ours_net = net_filled(&own.iter().filter(|o| o.symbol == held_symbol).cloned().collect::<Vec<_>>()) + synthetic.iter().filter(|o| o.symbol == held_symbol).map(|o| synth_whole(o)).sum::<Result<i64, String>>()?;
    let other_today_qty = synthetic.iter().filter(|o| ok(&o.symbol) && o.cid.get(3..13) == Some(date.as_str())).map(|o| synth_whole(o)).sum::<Result<i64, String>>()?;
    let all_ids = own.iter().map(|o| o.client_order_id.clone()).collect();
    let own_cash_all = own.iter().map(DayOrder::cash_flow).sum();
    let mut steps: Vec<PnlStep> = own
        .iter()
        .filter(|o| o.filled_qty > 0)
        .map(|o| PnlStep { date: o.client_order_id.get(3..13).unwrap_or("").to_string(), t: o.submitted_ms.unwrap_or(0) / 1000, symbol: o.symbol.clone(), qty: o.side.sign() * o.filled_qty * UNITS_PER_SHARE, mult: o.mult, cash: Some(o.cash_flow()), price: Some(o.filled_avg), kind: "fill" })
        .collect();
    for o in &synthetic {
        let d = o.cid.get(3..13).unwrap_or("").to_string();
        let shares = synth_whole(o)?;
        let qty = shares * UNITS_PER_SHARE;
        let step = if o.cid.starts_with("aj-") {
            PnlStep { date: d, t: i64::MAX, symbol: o.symbol.clone(), qty, mult: order_mult(&o.symbol), cash: None, price: None, kind: "adjustment" }
        } else if o.cid.ends_with("-shares") {
            // An exercise: the shares are bought at the strike.
            let strike = ledger.iter().filter(|x| x.cid == o.cid.trim_end_matches("-shares")).find_map(|x| option::parse_occ(&x.symbol)).map_or(0.0, |x| x.strike);
            PnlStep { date: d, t: i64::MAX, symbol: o.symbol.clone(), qty, mult: 1, cash: Some(-(shares as f64) * strike), price: Some(strike), kind: "event" }
        } else {
            // The contract leaves the sleeve with no cash (an expiry; an exercise pays the strike in its share step).
            PnlStep { date: d, t: i64::MAX, symbol: o.symbol.clone(), qty, mult: order_mult(&o.symbol), cash: Some(0.0), price: None, kind: "event" }
        };
        steps.push(step);
    }
    // The open orders: this sleeve's own refuse the start (an earlier firing's order); another known sleeve's are expected; no known prefix stops.
    let open = get(&format!("/v2/orders?status=open&limit={MAX_ORDER_LIST}")).map_err(|e| format!("open orders: {e}"))?;
    let open_list = open.as_array().ok_or("open orders: the reply is not a list")?;
    if open_list.len() >= MAX_ORDER_LIST {
        return Err("open orders: the list is full, so it may be cut".into());
    }
    let mut open_orders = 0;
    let mut foreign_open = 0;
    for o in open_list.iter().filter(|o| o["symbol"].as_str().is_some_and(|s| s == underlying || option::is_option_of(s, underlying))) {
        match o["client_order_id"].as_str().and_then(known_sleeve_of) {
            Some(sl) if sl == sleeve => open_orders += 1,
            Some(_) => {}
            None => foreign_open += 1,
        }
    }
    // The notices of the last 7 days (control 6 e): an expiry, an exercise or an assignment (the option events from 7 days before today).
    let week = ny_midnight(now_secs - 7 * 86_400);
    let recent: Vec<String> = events.iter().filter(|e| e.date.as_str() >= week.get(..10).unwrap_or("")).map(|e| format!("{} {} {} x{}", e.kind, e.date, e.symbol, e.qty)).collect();
    let notices = if option_run { recent.len() } else { 0 };
    let notice_list = if option_run { recent } else { vec![] };
    // The shares of the underlying in this sleeve's ledger (an exercise of a call gives them to the option sleeve).
    let underlying_held = if option_run { whole_shares(led.get(underlying).and_then(|m| m.get(sleeve)).copied().unwrap_or(0), &format!("the ledger of sleeve {sleeve} in {underlying}"))? } else { 0 };
    let underlying_value = underlying_held as f64 * acct_pos.iter().find(|p| p.symbol == underlying).and_then(|p| p.current_price.or(p.last_day_price).or(p.avg_entry)).unwrap_or(0.0);
    let positions = if option_run && qty != 0 { vec![OptPos { symbol: held_symbol.clone(), qty, avg_entry: held.avg_entry, last_day_price: held.last_day_price }] } else { vec![] };
    Ok((BrokerState { held, gross, own_gross, own_rest, today, ours_net_all: Some(ours_net), all_ids, history_peak: history, history_points, open_orders, foreign_open, own_cash_all, mark_price, steps, other_today_qty, chain_orders }, OptExtra { positions, notices, notice_list, underlying_held, underlying_value }))
}

/// The start state of the stock sleeve spy-a (step A).
/// The symbols of the orders of a sleeve: the stock of the stock sleeve; the options of the underlying for the option sleeve, and the underlying
/// itself (only `fa algo close` sells it there: the shares that an exercise left).
pub fn sleeve_symbol_ok(option_run: bool, underlying: &str, s: &str) -> bool {
    s == underlying || (option_run && option::is_option_of(s, underlying))
}

pub fn read_broker_state(get: &mut dyn FnMut(&str) -> Result<Value, String>, symbol: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<BrokerState, String> {
    read_sleeve_state(get, SLEEVE_STOCK, symbol, strategy, false, now_secs, adjustments).map(|(s, _)| s)
}

// ---------------------------------------------------------------- step B: the option state at the broker (read only)

/// The symbol part of our client ids for option orders: `fa-<date>-demo-SPYOPT-0001`. It differs from the stock id, so that a stock order of
/// step A and an option order of step B never look alike.
pub fn option_tag(underlying: &str) -> String {
    format!("{underlying}OPT")
}

/// One option position in `GET /v2/positions`.
#[derive(Debug, Clone, PartialEq)]
pub struct OptPos {
    pub symbol: String,
    pub qty: i64,
    pub avg_entry: Option<f64>,
    pub last_day_price: Option<f64>,
}

/// The option positions of the account (asset class `us_option`, or a symbol in the OCC form). A position that is not a whole number is an error.
pub fn parse_option_positions(v: &Value) -> Result<Vec<OptPos>, String> {
    let list = v.as_array().ok_or("the positions reply is not a list")?;
    let mut out = vec![];
    for p in list {
        let Some(sym) = p["symbol"].as_str() else { continue };
        if p["asset_class"].as_str() != Some("us_option") && option::parse_occ(sym).is_none() {
            continue;
        }
        let q = num(&p["qty"]).ok_or("an option position has no readable quantity")?;
        if q.fract() != 0.0 {
            return Err("a fractional option position is not handled".into());
        }
        if q != 0.0 {
            out.push(OptPos { symbol: sym.to_string(), qty: q as i64, avg_entry: num(&p["avg_entry_price"]).filter(|x| *x > 0.0), last_day_price: num(&p["lastday_price"]).filter(|x| *x > 0.0) });
        }
    }
    Ok(out)
}

/// What the start of a step B run reads besides `BrokerState`.
#[derive(Debug, Clone)]
pub struct OptExtra {
    /// The notices of the last 7 days, named (`OPEXC 2026-10-12 SPY261012C00700000 x1`).
    pub notice_list: Vec<String>,
    /// The option sleeve's shares of the underlying in its ledger (from an exercise): a person may close them with `fa algo close`.
    pub underlying_held: i64,
    /// Their value at the broker mark (part of the sleeve P&L).
    pub underlying_value: f64,
    /// The option position of this sleeve's ledger (at most one).
    pub positions: Vec<OptPos>,
    /// Exercise and assignment notices of the last 7 days (control 6 e): any one is a stop.
    pub notices: usize,
}

/// The account equity history (the period of the report, so that the equity of the first fill of a sleeve is in it): its peak and its points.
fn history_peak(get: &mut dyn FnMut(&str) -> Result<Value, String>) -> Result<(f64, Vec<(String, f64)>), String> {
    let v = get(&format!("/v2/account/portfolio/history?period={REPORT_HISTORY_PERIOD}&timeframe=1D")).map_err(|e| format!("sleeve peak (portfolio history): {e}"))?;
    Ok((parse_history_peak(&v).map_err(|e| format!("sleeve peak (portfolio history): {e}"))?, parse_history_points(&v)))
}

/// The start state of the option sleeve spy-opt-b (step B).
pub fn read_option_state(get: &mut dyn FnMut(&str) -> Result<Value, String>, underlying: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<(BrokerState, OptExtra), String> {
    read_sleeve_state(get, SLEEVE_OPTION, underlying, strategy, true, now_secs, adjustments)
}

/// The lines of a dry run for a cloud order task: the state at the broker, read with GET only, in summary form (no account number).
/// Nothing is written and no order request is possible: the transport is wrapped so that it sends GET only.
pub fn dry_state_report(t: &mut dyn Transport, symbol: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<Vec<String>, String> {
    let mut get = |path: &str| -> Result<Value, String> {
        let url = paper_url(path)?;
        let r = t.send(Method::Get, &url, None)?;
        if !(200..300).contains(&r.status) {
            return Err(format!("HTTP {}", r.status));
        }
        serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
    };
    let acct = get("/v2/account").and_then(|v| parse_paper_account(&v)).map_err(|e| format!("account check failed (paper: no): {e}"))?;
    let s = match read_broker_state(&mut get, symbol, strategy, now_secs, adjustments) {
        Ok(s) => s,
        Err(e) if e.contains("position not ours") => {
            return Ok(vec!["state at the broker (read only, GET requests on the paper host):".to_string(), format!("  account: paper: yes, equity {:.2} USD, cash {:.2} USD (no account number is printed)", acct.equity, acct.cash), format!("  {symbol} position: NOT OURS: a --send run would refuse: {e}")]);
        }
        Err(e) => return Err(e),
    };
    let net_today = net_filled(&s.today);
    let ours = match (s.held.qty, s.ours_net_all) {
        (0, _) => "flat".to_string(),
        (q, Some(n)) => match check_position_is_ours(q, n, symbol) {
            Ok(()) => format!("{q} share(s), ours (equal to the net fills of our orders)"),
            Err(_) => format!("{q} share(s), NOT OURS (our orders net {n}): a --send run would refuse: position not ours: tell the Head of Staff"),
        },
        (q, None) => format!("{q} share(s)"),
    };
    let peak = s.history_peak.max(acct.equity);
    let stop = if acct.equity <= peak * (1.0 - LIMITS.sleeve_stop_pct / 100.0) { "BELOW the sleeve stop: a --send run would refuse" } else { "above the sleeve stop" };
    Ok(vec![
        "state at the broker (read only, GET requests on the paper host):".to_string(),
        format!("  account: paper: yes, equity {:.2} USD, cash {:.2} USD (no account number is printed)", acct.equity, acct.cash),
        format!("  {symbol} position: {ours}; gross exposure {:.2} USD", s.gross),
        format!("  our orders of today at the broker: {} (net filled {net_today}, largest counter {}), open orders of this sleeve: {}, with no known sleeve: {}", s.today.len(), s.today.iter().filter_map(|o| o.counter).max().unwrap_or(0), s.open_orders, s.foreign_open),
        format!("  sleeve peak {peak:.2} USD (largest equity of the 1-month daily history {:.2} USD), equity is {stop}", s.history_peak),
    ])
}

/// The same for a step B run: the option positions, our option orders of today, the notices (GET only).
pub fn dry_option_state_report(t: &mut dyn Transport, underlying: &str, strategy: &str, now_secs: i64, adjustments: &[Adjustment]) -> Result<Vec<String>, String> {
    let mut get = |path: &str| -> Result<Value, String> {
        let url = paper_url(path)?;
        let r = t.send(Method::Get, &url, None)?;
        if !(200..300).contains(&r.status) {
            return Err(format!("HTTP {}", r.status));
        }
        serde_json::from_str(&r.body).map_err(|_| "the reply is not JSON".to_string())
    };
    let acct = get("/v2/account").and_then(|v| parse_paper_account(&v)).map_err(|e| format!("account check failed (paper: no): {e}"))?;
    let (s, x) = match read_option_state(&mut get, underlying, strategy, now_secs, adjustments) {
        Ok(v) => v,
        Err(e) if e.contains("position not ours") => {
            return Ok(vec!["state at the broker (read only, GET requests on the paper host), step B:".to_string(), format!("  option position: NOT OURS: a --send run would refuse: {e}")]);
        }
        Err(e) => return Err(e),
    };
    let held = match x.positions.first() {
        None => "no option position".to_string(),
        Some(p) => match check_position_is_ours(p.qty, s.ours_net_all.unwrap_or(0), &p.symbol) {
            Ok(()) => format!("{} x {}, ours (equal to the net fills of our orders)", p.qty, p.symbol),
            Err(_) => format!("{} x {}, NOT OURS: a --send run would refuse", p.qty, p.symbol),
        },
    };
    Ok(vec![
        "state at the broker (read only, GET requests on the paper host), step B:".to_string(),
        format!("  account: paper: yes, equity {:.2} USD, cash {:.2} USD (no account number is printed)", acct.equity, acct.cash),
        format!("  option position: {held}; gross exposure {:.2} USD", s.gross),
        format!("  our option orders of today: {}, open orders of this sleeve: {}, open orders with no known sleeve: {}, expiry, exercise or assignment notices of 7 days: {}", s.today.len(), s.open_orders, s.foreign_open, x.notices),
    ])
}
