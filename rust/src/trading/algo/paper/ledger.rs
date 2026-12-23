use super::*;

// ---------------------------------------------------------------- the quantity unit of the ledger (S3: fractional shares, no float)

/// The ledger counts quantities in units of 1/10,000 of a share (or of a contract): 1 share = 10,000 units, 4 decimals as control 6 g says.
/// The sleeves of whole shares (spy-a, the option sleeve) hold multiples of it.
pub const UNITS_PER_SHARE: i64 = 10_000;

/// A quantity of the broker (a decimal text such as "1", "0.25", "-3.4567" or "1.250000000") to units, exactly. More than 4 decimals are accepted
/// only when the extra digits are zeros; else it is an error (fail closed): the ledger never rounds.
pub fn parse_units(text: &str) -> Result<i64, String> {
    let t = text.trim();
    let (neg, body) = match t.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if int.is_empty() && frac.is_empty() || !int.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("the quantity '{text}' is not a decimal number"));
    }
    if frac.len() > 4 && frac[4..].chars().any(|c| c != '0') {
        return Err(format!("the quantity '{text}' has more than 4 decimals that are not zero: the ledger counts 1/10,000 of a share (fail closed)"));
    }
    let whole: i64 = if int.is_empty() { 0 } else { int.parse().map_err(|_| format!("the quantity '{text}' is too large"))? };
    let mut f4: String = frac.chars().take(4).collect();
    while f4.len() < 4 {
        f4.push('0');
    }
    let u = whole.checked_mul(UNITS_PER_SHARE).and_then(|w| w.checked_add(f4.parse::<i64>().unwrap_or(0))).ok_or_else(|| format!("the quantity '{text}' is too large"))?;
    Ok(if neg { -u } else { u })
}

/// A quantity field of a broker object (a text, or a JSON number by its text) to units. `null` is 0.
pub fn units_of(v: &Value) -> Result<i64, String> {
    match v {
        Value::Null => Ok(0),
        Value::String(s) => parse_units(s),
        Value::Number(n) => parse_units(&n.to_string()),
        _ => Err("the quantity is not a number".into()),
    }
}

/// Units as a decimal text (4 decimals when not whole).
pub fn fmt_units(u: i64) -> String {
    let (sign, a) = if u < 0 { ("-", -u) } else { ("", u) };
    if a % UNITS_PER_SHARE == 0 {
        format!("{sign}{}", a / UNITS_PER_SHARE)
    } else {
        format!("{sign}{}.{:04}", a / UNITS_PER_SHARE, a % UNITS_PER_SHARE)
    }
}

/// Units as whole shares for a sleeve of whole shares; a fraction is an error (fail closed).
pub fn whole_shares(u: i64, what: &str) -> Result<i64, String> {
    if u % UNITS_PER_SHARE != 0 {
        return Err(format!("{what}: {} is not a whole number of shares, and this run trades whole shares (fail closed)", fmt_units(u)));
    }
    Ok(u / UNITS_PER_SHARE)
}

/// One filled order of a known sleeve, as the ledger reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct LedgerOrder {
    pub cid: String,
    pub sleeve: &'static str,
    pub symbol: String,
    pub side: Side,
    /// The filled quantity in units (`UNITS_PER_SHARE` a share).
    pub filled_units: i64,
}

/// The orders of the known sleeves in the history (by the client id prefix). An order of a known sleeve whose side or filled quantity cannot be
/// read is an error.
pub fn ledger_orders(list: &[Value]) -> Result<Vec<LedgerOrder>, String> {
    let mut out = vec![];
    for o in list {
        let Some(cid) = o["client_order_id"].as_str() else { continue };
        let Some(sleeve) = known_sleeve_of(cid) else { continue };
        let bad = |what: &str| format!("the ledger: order {cid}: {what}");
        let side = match o["side"].as_str() {
            Some("buy") => Side::Buy,
            Some("sell") => Side::Sell,
            _ => return Err(bad("no readable side")),
        };
        let fu = units_of(&o["filled_qty"]).map_err(|e| bad(&e))?;
        if fu < 0 {
            return Err(bad("the filled quantity is negative"));
        }
        let symbol = o["symbol"].as_str().ok_or_else(|| bad("no symbol"))?.to_string();
        out.push(LedgerOrder { cid: cid.to_string(), sleeve, symbol, side, filled_units: fu });
    }
    Ok(out)
}

/// The ledger: for each symbol, the net filled quantity of each sleeve, in units.
pub fn ledger_positions(orders: &[LedgerOrder]) -> std::collections::BTreeMap<String, std::collections::BTreeMap<&'static str, i64>> {
    let mut m: std::collections::BTreeMap<String, std::collections::BTreeMap<&'static str, i64>> = Default::default();
    for o in orders {
        *m.entry(o.symbol.clone()).or_default().entry(o.sleeve).or_insert(0) += o.side.sign() * o.filled_units;
    }
    m
}

/// The reconcile: for each symbol, the broker total equals the sum of the ledgers of all known sleeves, and no sleeve is short. `positions` are
/// in units. Any difference
/// (for example a position that a person made, with no prefix) is "position not ours": no sleeve starts, and the report has a BREACH.
pub fn reconcile(positions: &[(String, i64)], orders: &[LedgerOrder]) -> Result<(), String> {
    let led = ledger_positions(orders);
    let mut bad = vec![];
    let mut symbols: Vec<&str> = positions.iter().map(|(s, _)| s.as_str()).chain(led.keys().map(String::as_str)).collect();
    symbols.sort_unstable();
    symbols.dedup();
    for sym in symbols {
        let broker: i64 = positions.iter().filter(|(s, _)| s == sym).map(|(_, q)| q).sum();
        let sleeves = led.get(sym).cloned().unwrap_or_default();
        let sum: i64 = sleeves.values().sum();
        if broker != sum || sleeves.values().any(|q| *q < 0) {
            let parts: Vec<String> = sleeves.iter().filter(|(_, q)| **q != 0).map(|(k, q)| format!("{k} {}", fmt_units(*q))).collect();
            bad.push(format!("{sym}: the broker holds {}, the sleeve ledgers sum to {} ({})", fmt_units(broker), fmt_units(sum), if parts.is_empty() { "none".into() } else { parts.join(", ") }));
        }
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("the sleeve ledgers and the broker differ: {}: position not ours: tell the Head of Staff (no sleeve starts until a person checks the account; the report has a BREACH until CLEARED-<date> is on main)", bad.join("; ")))
    }
}

// ---------------------------------------------------------------- the adjustments (a manual close outside the program) and the broker events

/// The committed file of the adjustments: one `[[adjustment]]` for each manual close that a person made outside the program. The rows are
/// append-only (no row changes or goes away), and only the Head of Quality and Risk merges a change to it. The code reads it from origin/main (git
/// fetch, like `KILL` and `CLEARED-<date>`; any error stops: fail closed), never from the checkout.
pub const ADJUSTMENTS_FILE: &str = "trading/algo/adjustments.toml";

/// One manual close outside the program: from `date` on, `qty` (shares, or contracts for an option) of `symbol` are no longer in the ledger of
/// `sleeve`. A row has no price and no broker id (decision of Quality and Risk, 2026-11-30): its P&L is the removed quantity at the close of its date.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adjustment {
    /// The New York date of the manual close (`YYYY-MM-DD`).
    pub date: String,
    pub sleeve: String,
    /// The stock symbol, or the OCC symbol of the option contract.
    pub symbol: String,
    /// Positive: the quantity that the close removed from the sleeve. An adjustment never adds a position.
    pub qty: i64,
    pub reason: String,
    pub by_whom: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AdjustmentFile {
    #[serde(default)]
    adjustment: Vec<Adjustment>,
}

/// The adjustments of the file. An unknown field, a date that is not a date, a sleeve that the code does not know, a quantity that is not positive,
/// or an empty symbol, reason or name is an error (fail closed: no run starts and the report has a BREACH).
pub fn parse_adjustments(text: &str) -> Result<Vec<Adjustment>, String> {
    let list = toml::from_str::<AdjustmentFile>(text).map_err(|e| format!("{ADJUSTMENTS_FILE}: {e}"))?.adjustment;
    for a in &list {
        let bad = |what: String| format!("{ADJUSTMENTS_FILE}: the adjustment of {} for {} {}: {what} (fail closed)", a.date, a.sleeve, a.symbol);
        if crate::trading::calendar::parse_iso(&a.date).is_none() {
            return Err(bad("the date is not YYYY-MM-DD".into()));
        }
        if !KNOWN_SLEEVES.contains(&a.sleeve.as_str()) {
            return Err(bad(format!("the sleeve is not one of {KNOWN_SLEEVES:?}")));
        }
        if a.qty <= 0 {
            return Err(bad(format!("the quantity {} is not positive: an adjustment only removes a position, it never adds one", a.qty)));
        }
        if a.symbol.trim().is_empty() || a.reason.trim().is_empty() || a.by_whom.trim().is_empty() {
            return Err(bad("the symbol, the reason and by_whom must not be empty".into()));
        }
    }
    Ok(list)
}

/// An option event of the broker (a non-trade activity): `OPEXP` (the contract expired), `OPEXC` (it was exercised) or `OPASN` (it was assigned).
/// No file row is needed for these: the ledger gives each to the sleeve that holds the contract.
#[derive(Debug, Clone, PartialEq)]
pub struct OptEvent {
    pub kind: String,
    /// The New York date of the event.
    pub date: String,
    /// The OCC symbol of the contract.
    pub symbol: String,
    /// The number of contracts (the size of the activity quantity).
    pub qty: i64,
}

/// The activity types of the option events (`GET /v2/account/activities`).
pub const OPTION_EVENT_TYPES: &str = "OPEXP,OPEXC,OPASN";

/// One page of the option events; a full page is an error (fail closed: more events than this program can have).
pub const MAX_EVENT_PAGE: usize = 100;

/// The option events of a reply. An event with no option symbol, no date or no whole quantity is an error: the ledger is then not known.
pub fn parse_option_events(v: &Value) -> Result<Vec<OptEvent>, String> {
    let list = v.as_array().ok_or("the option events: the reply is not a list")?;
    if list.len() >= MAX_EVENT_PAGE {
        return Err(format!("the option events: {} on one page (the page limit): they may be cut, so the ledger is not known", list.len()));
    }
    let mut out = vec![];
    for a in list {
        let kind = a["activity_type"].as_str().unwrap_or("").to_string();
        if !OPTION_EVENT_TYPES.split(',').any(|k| k == kind) {
            continue;
        }
        let bad = |what: &str| format!("the option event {kind}: {what} (the ledger is not known)");
        let symbol = a["symbol"].as_str().filter(|s| option::parse_occ(s).is_some()).ok_or_else(|| bad("no OCC symbol"))?.to_string();
        let date: String = a["date"].as_str().or(a["transaction_time"].as_str()).unwrap_or("").chars().take(10).collect();
        if crate::trading::calendar::parse_iso(&date).is_none() {
            return Err(bad("no date"));
        }
        let q = num(&a["qty"]).filter(|q| q.fract() == 0.0 && *q != 0.0).ok_or_else(|| bad("no whole quantity"))?;
        out.push(OptEvent { kind, date, symbol, qty: q.abs() as i64 });
    }
    Ok(out)
}

/// The option events of the whole history of the ledger (GET only).
pub fn read_option_events(get: &mut dyn FnMut(&str) -> Result<Value, String>) -> Result<Vec<OptEvent>, String> {
    let v = get(&format!("/v2/account/activities?activity_types={OPTION_EVENT_TYPES}&after={LEDGER_FROM}&direction=asc&page_size={MAX_EVENT_PAGE}")).map_err(|e| format!("the option events: {e}"))?;
    parse_option_events(&v)
}

/// The quantity of `symbol` that `sleeve` holds in `ledger` at the end of `date` (the date is in the id at 3..13: `fa-`, `ev-`, `aj-`).
fn held_at(ledger: &[LedgerOrder], sleeve: &str, symbol: &str, date: &str) -> i64 {
    ledger.iter().filter(|o| o.sleeve == sleeve && o.symbol == symbol && o.cid.get(3..13).is_some_and(|d| d <= date)).map(|o| o.side.sign() * o.filled_units).sum()
}

/// The ledger with the broker events and the adjustments, in date order (on one date the events first). An event goes to the one sleeve that holds
/// the contract at the end of its date: the contract leaves it, and an exercise of a call gives it 100 shares of the underlying for each contract.
/// An event of a contract that no sleeve holds is not ours (the reconcile then compares the broker total). Two sleeves that hold it is an error.
/// An adjustment must be at most the position of its sleeve at the end of its date: a larger one (it would make the sleeve short) or a negative one
/// is an error. Every error is fail closed.
pub fn build_ledger(orders: &[LedgerOrder], events: &[OptEvent], adjustments: &[Adjustment]) -> Result<Vec<LedgerOrder>, String> {
    enum Item<'a> {
        Ev(&'a OptEvent),
        Adj(&'a Adjustment),
    }
    let mut items: Vec<(&str, u8, Item)> = events.iter().map(|e| (e.date.as_str(), 0u8, Item::Ev(e))).chain(adjustments.iter().map(|a| (a.date.as_str(), 1u8, Item::Adj(a)))).collect();
    items.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let mut out = orders.to_vec();
    for (n, (_, _, item)) in items.into_iter().enumerate() {
        match item {
            Item::Ev(e) => {
                let holders: Vec<&'static str> = KNOWN_SLEEVES.iter().copied().filter(|sl| held_at(&out, sl, &e.symbol, &e.date) > 0).collect();
                let sleeve = match holders.as_slice() {
                    [] => continue,
                    [one] => *one,
                    _ => return Err(format!("the option event {} of {} {}: the sleeves {holders:?} all hold the contract, so its sleeve is not known (fail closed)", e.kind, e.date, e.symbol)),
                };
                let held = held_at(&out, sleeve, &e.symbol, &e.date);
                let qty = e.qty * UNITS_PER_SHARE;
                if qty > held {
                    return Err(format!("the option event {} of {} removes {} {} from sleeve {sleeve}, which holds {} (fail closed)", e.kind, e.date, e.qty, e.symbol, fmt_units(held)));
                }
                out.push(LedgerOrder { cid: format!("ev-{}-{}-{n}", e.date, e.kind), sleeve, symbol: e.symbol.clone(), side: Side::Sell, filled_units: qty });
                if e.kind == "OPEXC" {
                    if let Some(occ) = option::parse_occ(&e.symbol).filter(|o| o.call) {
                        out.push(LedgerOrder { cid: format!("ev-{}-{}-{n}-shares", e.date, e.kind), sleeve, symbol: occ.underlying, side: Side::Buy, filled_units: qty * option::MULTIPLIER });
                    }
                }
            }
            Item::Adj(a) => {
                let Some(sleeve) = KNOWN_SLEEVES.iter().copied().find(|s| *s == a.sleeve) else {
                    return Err(format!("{ADJUSTMENTS_FILE}: the sleeve {} of the adjustment of {} is not known (fail closed)", a.sleeve, a.date));
                };
                let held = held_at(&out, sleeve, &a.symbol, &a.date);
                let qty = a.qty * UNITS_PER_SHARE;
                if a.qty <= 0 || qty > held {
                    return Err(format!("{ADJUSTMENTS_FILE}: the adjustment of {} removes {} {} from sleeve {sleeve}, which holds {} at the end of that date: an adjustment only removes what the sleeve holds, it never makes a sleeve short (fail closed)", a.date, a.qty, a.symbol, fmt_units(held)));
                }
                out.push(LedgerOrder { cid: format!("aj-{}-{n}", a.date), sleeve, symbol: a.symbol.clone(), side: Side::Sell, filled_units: qty });
            }
        }
    }
    Ok(out)
}

/// One step of the P&L of a sleeve: a fill (with its cash), or a change of the position with no cash known (an adjustment: the close of its date
/// values it), or with a known cash (an expiry: 0; an exercise: the strike).
#[derive(Debug, Clone, PartialEq)]
pub struct PnlStep {
    pub date: String,
    /// UTC seconds (the order of the steps of one date); 0 when not known.
    pub t: i64,
    pub symbol: String,
    /// Signed quantity in units (`UNITS_PER_SHARE` a share): a buy is positive.
    pub qty: i64,
    /// Shares for each unit.
    pub mult: i64,
    /// The cash of the step, USD (a buy is negative). `None`: the quantity is valued at the last known price of the symbol.
    pub cash: Option<f64>,
    /// The price of a fill (it is the last known price of the symbol after the step).
    pub price: Option<f64>,
    /// `fill`, `event` or `adjustment`.
    pub kind: &'static str,
}

/// The P&L of a sleeve at the close of each date of `days` (sorted), from its steps and the daily closes `(symbol, date) -> close`. A held symbol
/// with no close on a date keeps its last known price (the last close or the last fill). Returns `(date, P&L)` for each date of `days` from the first
/// step, the cash of all the steps, the cash of the steps of `today` that are not fills, and the last known price of each symbol before `today`.
pub fn sleeve_pnl_path(steps: &[PnlStep], closes: &std::collections::BTreeMap<(String, String), f64>, days: &[String], today: &str) -> PnlPath {
    let mut steps: Vec<&PnlStep> = steps.iter().collect();
    steps.sort_by(|a, b| (a.date.as_str(), a.t).cmp(&(b.date.as_str(), b.t)));
    let (mut cash, mut other_today) = (0.0, 0.0);
    let (mut held, mut last) = (std::collections::BTreeMap::<String, (i64, i64)>::new(), std::collections::BTreeMap::<String, f64>::new());
    let mut i = 0;
    let mut out = vec![];
    let first = steps.first().map(|s| s.date.clone()).unwrap_or_else(|| "9999".into());
    let mut apply = |s: &PnlStep, cash: &mut f64, held: &mut std::collections::BTreeMap<String, (i64, i64)>, last: &mut std::collections::BTreeMap<String, f64>| {
        let c = s.cash.unwrap_or_else(|| {
            let p = closes.get(&(s.symbol.clone(), s.date.clone())).or(last.get(&s.symbol)).copied().unwrap_or(0.0);
            -(s.qty as f64 / UNITS_PER_SHARE as f64) * p * s.mult as f64
        });
        *cash += c;
        if s.kind != "fill" && s.date == today {
            other_today += c;
        }
        if let Some(p) = s.price {
            last.insert(s.symbol.clone(), p);
        }
        held.entry(s.symbol.clone()).or_insert((0, s.mult)).0 += s.qty;
    };
    for day in days.iter().filter(|d| d.as_str() >= first.as_str()) {
        while i < steps.len() && steps[i].date.as_str() <= day.as_str() {
            apply(steps[i], &mut cash, &mut held, &mut last);
            i += 1;
        }
        for sym in held.keys() {
            if let Some(c) = closes.get(&(sym.clone(), day.clone())) {
                last.insert(sym.clone(), *c);
            }
        }
        let value: f64 = held.iter().map(|(sym, (q, m))| *q as f64 / UNITS_PER_SHARE as f64 * last.get(sym).copied().unwrap_or(0.0) * *m as f64).sum();
        out.push((day.clone(), cash + value));
    }
    // The prices before today (the steps of earlier dates that no day of `days` took are taken first).
    while i < steps.len() && steps[i].date.as_str() < today {
        apply(steps[i], &mut cash, &mut held, &mut last);
        i += 1;
    }
    let before = last.clone();
    while i < steps.len() {
        apply(steps[i], &mut cash, &mut held, &mut last);
        i += 1;
    }
    (out, cash, other_today, before)
}

/// `(P&L at each daily close, cash of all steps, cash of today's steps that are not fills, last price of each symbol before today)`.
pub type PnlPath = (Vec<(String, f64)>, f64, f64, std::collections::BTreeMap<String, f64>);

/// The daily closes of symbols: `(symbols, first date, last date)` in, `(symbol, date, close)` out. The real one reads the data host (stock and
/// option daily bars); a test gives its own.
pub type DailyCloses = Box<dyn FnMut(&[String], &str, &str) -> Result<Vec<(String, String, f64)>, String>>;

/// One position of the account, with the prices that the start needs.
#[derive(Debug, Clone, PartialEq)]
pub struct AcctPos {
    pub symbol: String,
    /// The quantity in units (`UNITS_PER_SHARE` a share).
    pub units: i64,
    pub avg_entry: Option<f64>,
    pub last_day_price: Option<f64>,
    pub current_price: Option<f64>,
}

/// Every position of `GET /v2/positions`. A position that is not a whole number is an error.
pub fn parse_all_positions(v: &Value) -> Result<Vec<AcctPos>, String> {
    let list = v.as_array().ok_or("the positions reply is not a list")?;
    let mut out = vec![];
    for p in list {
        let sym = p["symbol"].as_str().ok_or("a position has no symbol")?;
        let units = units_of(&p["qty"]).map_err(|e| format!("the position of {sym}: {e}"))?;
        let price = |k: &str| num(&p[k]).filter(|x| *x > 0.0);
        out.push(AcctPos { symbol: sym.to_string(), units, avg_entry: price("avg_entry_price"), last_day_price: price("lastday_price"), current_price: price("current_price") });
    }
    Ok(out)
}
