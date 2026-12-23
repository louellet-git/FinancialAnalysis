use super::*;

/// The history of one sleeve in the report (S3; ticket T-20261130-scorecard-sleeve-history): its own P&L at each daily close from its own fills,
/// broker events and adjustments (the ledger in units since `LEDGER_FROM`), marked at the daily closes of `ReportData::prices` with
/// `sleeve_pnl_path` (the path of the stops of the run), and its start capital: its capital share of the account equity on the day of its first
/// fill (the broker history; never today's equity). `None` when the sleeve has no fill up to `date`.
#[derive(Debug, Clone, PartialEq)]
pub struct SleeveHistory {
    pub start: String,
    pub start_capital: Option<f64>,
    /// `(date, P&L in USD)` at each daily close up to `date`.
    pub path: Vec<(String, f64)>,
    /// The names that the sleeve holds at the end of `date` with no price for `date` (the stop cannot be checked).
    pub unpriced: Vec<String>,
    /// The stock names with no trade on `date`, valued at their last price (`last_price_of`): `(name, the price in words)`.
    pub last_price: Vec<(String, String)>,
    /// The names that the sleeve holds at the end of `date`, valued at the daily bar of `date`.
    pub marked: Vec<String>,
}

/// The last-close rule: the price of a held STOCK that has no daily bar on `date`. It holds only when SPY has its bar of `date` (the source has the
/// date, so no bar means no trade; before 10:00 New York a thin name often has no IEX trade) and no price read failed. The price is the last fill of
/// the sleeve on `date`, else the close of the session just before `date`; an older close is not used. An option has no such rule: its value can
/// change much in one day with no trade. `sleeve_pnl_path` uses the same price. `None`: the name has no price for the date.
fn last_price_of(d: &ReportData, steps: &[PnlStep], closes: &std::collections::BTreeMap<(String, String), f64>, sym: &str, date: &str) -> Option<String> {
    if option::parse_occ(sym).is_some() || !d.price_errors.is_empty() || !d.prices.spy_raw.iter().any(|(x, _)| x == date) {
        return None;
    }
    if let Some(p) = steps.iter().filter(|s| s.symbol == sym && s.date == date && s.price.is_some()).max_by_key(|s| s.t).and_then(|s| s.price) {
        return Some(format!("fill price of {date}, {p:.2} USD"));
    }
    let day = crate::trading::calendar::parse_iso(date)?;
    let prev = crate::trading::calendar::iso(crate::trading::calendar::session_offset(day, -1, false));
    closes.get(&(sym.to_string(), prev.clone())).map(|c| format!("close of {prev}, {c:.2} USD"))
}

pub fn sleeve_history(d: &ReportData, e: &Envelope, name: &str, date: &str) -> Option<SleeveHistory> {
    let mine: Vec<&ReportOrder> = d.orders.iter().filter(|o| o.filled_units > 0 && o.date.as_str() <= date && sleeve_of_cid(&o.cid, e).as_deref() == Some(name)).collect();
    let start = mine.iter().map(|o| o.date.clone()).min()?;
    let mut steps: Vec<PnlStep> = mine
        .iter()
        .map(|o| {
            let units = o.side.sign() * o.filled_units;
            PnlStep { date: o.date.clone(), t: o.submitted_secs.unwrap_or(0), symbol: o.symbol.clone(), qty: units, mult: order_mult(&o.symbol), cash: Some(-(units as f64) / UNITS_PER_SHARE as f64 * o.filled_avg * order_mult(&o.symbol) as f64), price: Some(o.filled_avg), kind: "fill" }
        })
        .collect();
    let as_ledger: Vec<LedgerOrder> = d.orders.iter().filter_map(|o| Some(LedgerOrder { cid: o.cid.clone(), sleeve: known_sleeve_of(&o.cid)?, symbol: o.symbol.clone(), side: o.side, filled_units: o.filled_units })).collect();
    if let Ok(led) = build_ledger(&as_ledger, &d.events, &d.adjustments) {
        for x in led.iter().filter(|x| x.sleeve == name && !x.cid.starts_with("fa-") && x.cid.get(3..13).is_some_and(|t| t <= date)) {
            let adj = x.cid.starts_with("aj-");
            steps.push(PnlStep { date: x.cid[3..13].to_string(), t: i64::MAX, symbol: x.symbol.clone(), qty: x.side.sign() * x.filled_units, mult: order_mult(&x.symbol), cash: if adj { None } else { Some(0.0) }, price: None, kind: if adj { "adjustment" } else { "event" } });
        }
    }
    let mut closes: std::collections::BTreeMap<(String, String), f64> = Default::default();
    for (dd, c) in &d.prices.spy_raw {
        closes.insert(("SPY".into(), dd.clone()), *c);
    }
    for (sym, dd, c) in d.prices.option_close.iter().chain(d.prices.stock_close.iter()) {
        closes.insert((sym.clone(), dd.clone()), *c);
    }
    let mut days: Vec<String> = closes.keys().map(|(_, dd)| dd.clone()).chain(steps.iter().map(|s| s.date.clone())).filter(|dd| dd.as_str() >= start.as_str() && dd.as_str() <= date).collect();
    days.sort();
    days.dedup();
    let after = format!("{date}~");
    let (path, _, _, _) = sleeve_pnl_path(&steps, &closes, &days, &after);
    let share = e.sleeve.iter().find(|x| x.name == name).map(|x| x.capital_share_pct)?;
    let start_capital = sleeve_start_capital(&d.history, Some(&start), share, None);
    let mut held: std::collections::BTreeMap<&str, i64> = Default::default();
    for x in &steps {
        *held.entry(x.symbol.as_str()).or_insert(0) += x.qty;
    }
    let (mut unpriced, mut last_price) = (vec![], vec![]);
    for (sym, _) in held.iter().filter(|(sym, u)| **u != 0 && !closes.contains_key(&(sym.to_string(), date.to_string()))) {
        match last_price_of(d, &steps, &closes, sym, date) {
            Some(from) => last_price.push((sym.to_string(), from)),
            None => unpriced.push(sym.to_string()),
        }
    }
    let marked = held.iter().filter(|(sym, u)| **u != 0 && closes.contains_key(&(sym.to_string(), date.to_string()))).map(|(sym, _)| sym.to_string()).collect();
    Some(SleeveHistory { start, start_capital, path, unpriced, last_price, marked })
}

/// (Gate cycle 2, NEW-1) Is `date` a date on which a held name must have a close? Only a TRADING date (an NYSE session of the calendar: not a
/// Saturday, a Sunday or a holiday), and today only after its daily bar exists (the SPY raw bar of today is in the prices). A failed price read
/// (`price_errors`) keeps every trading date checkable, today included: the stop is then NOT CHECKABLE (fail closed).
pub fn stop_checkable_on(d: &ReportData, date: &str) -> bool {
    let Some(day) = crate::trading::calendar::parse_iso(date) else { return true };
    if !crate::trading::calendar::is_session(day) {
        return false;
    }
    let today = crate::market::alpaca::ny_day(d.now_secs).0;
    date != today || !d.price_errors.is_empty() || d.prices.spy_raw.iter().any(|(x, _)| x == date)
}

/// The market days (NYSE sessions) from the sleeve start (its first fill) up to `date`, each with `true` when the broker has an order of the sleeve
/// on that day (any status; a fill is an order), and the count of the days with neither an order nor a fill. The broker cannot tell a firing
/// that ran and sent nothing from a firing that never ran (the platform refused it): both are "no run or no signal". `None` before the start.
pub fn run_evidence(d: &ReportData, e: &Envelope, name: &str, date: &str) -> Option<(Vec<(String, bool)>, usize)> {
    let mine: Vec<&ReportOrder> = d.orders.iter().filter(|o| o.date.as_str() <= date && sleeve_of_cid(&o.cid, e).as_deref() == Some(name)).collect();
    let start = mine.iter().filter(|o| o.filled_units > 0).map(|o| o.date.as_str()).min()?;
    let (a, b) = (crate::trading::calendar::parse_iso(start)?, crate::trading::calendar::parse_iso(date)?);
    let days: Vec<(String, bool)> = (a..=b).filter(|x| crate::trading::calendar::is_session(*x)).map(crate::trading::calendar::iso).map(|dd| {
        let run = mine.iter().any(|o| o.date == dd);
        (dd, run)
    }).collect();
    let none = days.iter().filter(|(_, r)| !r).count();
    Some((days, none))
}

/// The sleeve of a client order id of the envelope: `fa-<date>-<sleeve>-...`. The old id of step A (`fa-<date>-demo-...`) is the sleeve spy-a.
pub fn sleeve_of_cid(cid: &str, e: &Envelope) -> Option<String> {
    let rest = cid.strip_prefix("fa-")?.get(11..)?;
    if let Some(sl) = e.sleeve.iter().find(|x| rest.starts_with(&format!("{}-", x.name))) {
        return Some(sl.name.clone());
    }
    rest.starts_with("demo-").then(|| SLEEVE_STOCK.to_string())
}

/// The dates (New York) that a start looks at: every date from the first order of ours in the data (the start of the sleeves) up to today, or today
/// alone when there is no order. A breach does not age: it stays until its `CLEARED-<date>` file is on main.
pub fn scan_dates(d: &ReportData) -> Vec<String> {
    let today = crate::market::alpaca::ny_day(d.now_secs).0;
    let (Some(now), Some(first)) = (crate::trading::calendar::parse_iso(&today), d.orders.iter().filter_map(|o| crate::trading::calendar::parse_iso(&o.date)).min()) else { return vec![today] };
    (first.min(now)..=now).map(crate::trading::calendar::iso).collect()
}

/// A breach of any date of `dates` blocks the start until `trading/algo/CLEARED-<date>` is on main. `exists` reads that file from origin/main and fails
/// closed (an `Err`). `Ok` when no date breaches or each breach is cleared. The file is asked for only on a date with a breach. A date on which the
/// stop of `sleeve` (the sleeve that starts) is NOT CHECKABLE blocks it in the same way; the same state of another sleeve does not.
pub fn breach_gate(d: &ReportData, e: &Envelope, sleeve: &str, dates: &[String], exists: &mut dyn FnMut(&str) -> Result<bool, String>) -> Result<(), String> {
    for date in dates {
        let r = evaluate_report(d, date, e, None);
        let own = r.not_checkable.contains(&sleeve);
        if r.breaches.is_empty() && !own {
            continue;
        }
        let file = format!("trading/algo/CLEARED-{date}");
        if !exists(&file)? {
            if r.breaches.is_empty() {
                let why = r.stops.iter().find(|x| x.starts_with(&format!("sleeve {sleeve}: STOP NOT CHECKABLE"))).cloned().unwrap_or_default();
                return Err(format!("{why}: no run of sleeve {sleeve} starts until the price is there or the file {file} is on origin/main (only Quality and Risk writes it); the other sleeves start"));
            }
            return Err(format!("{}: no run starts until the file {file} is on origin/main (only Quality and Risk writes it)", r.verdict()));
        }
    }
    Ok(())
}

/// One date of `fa algo gate`: what a start sees for it. `verdict` is `PASS`, `BREACH` or `NOT CHECKABLE <sleeves>`; `why` is the text of the breach
/// or of the stop; `cleared` says that the CLEARED file of the date is on main.
#[derive(Debug, Clone, PartialEq)]
pub struct GateDay {
    pub date: String,
    pub verdict: String,
    pub why: String,
    pub cleared: bool,
}

impl GateDay {
    /// The date stops a start (of all sleeves, or of the sleeves of the verdict).
    pub fn blocks(&self) -> bool {
        self.verdict != "PASS" && !self.cleared
    }
}

/// The verdict of each date that a start looks at (`scan_dates`), with the same report and the same CLEARED files as `breach_gate`. The gate stops at
/// the first bad date; this list shows them all.
pub fn gate_days(d: &ReportData, e: &Envelope, exists: &mut dyn FnMut(&str) -> Result<bool, String>) -> Result<Vec<GateDay>, String> {
    let mut out = vec![];
    for date in scan_dates(d) {
        let r = evaluate_report(d, &date, e, None);
        let (verdict, why) = if !r.breaches.is_empty() {
            ("BREACH".to_string(), r.breaches.join("; "))
        } else if !r.not_checkable.is_empty() {
            (format!("NOT CHECKABLE {}", r.not_checkable.join(" ")), r.stops.iter().filter(|x| x.contains("NOT CHECKABLE")).cloned().collect::<Vec<_>>().join("; "))
        } else {
            ("PASS".to_string(), String::new())
        };
        let cleared = verdict != "PASS" && exists(&format!("trading/algo/CLEARED-{date}"))?;
        out.push(GateDay { date, verdict, why, cleared });
    }
    Ok(out)
}

/// The record of the known correct verdicts (`date,verdict`): our own words only, no broker value.
pub const GATE_RECORD_FILE: &str = "trading/algo/gate-record.csv";

pub const GATE_RECORD_HEADER: &str = "date,verdict";

/// The replay test: each date of the record against the verdict of today's code. One line for each difference; a date after the last date of the record
/// is new, not a difference. A record that cannot be read as such is an error.
pub fn gate_differences(days: &[GateDay], record: &str) -> Result<Vec<String>, String> {
    let mut rows = record.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    if rows.next() != Some(GATE_RECORD_HEADER) {
        return Err(format!("{GATE_RECORD_FILE}: the header is not '{GATE_RECORD_HEADER}'"));
    }
    let mut known = std::collections::BTreeMap::<&str, &str>::new();
    for l in rows {
        let (date, v) = l.split_once(',').filter(|(d, _)| crate::trading::calendar::parse_iso(d).is_some()).ok_or_else(|| format!("{GATE_RECORD_FILE}: the row '{l}' is not '{GATE_RECORD_HEADER}'"))?;
        if known.insert(date, v).is_some() {
            return Err(format!("{GATE_RECORD_FILE}: {date} is in the file twice"));
        }
    }
    let last = *known.keys().last().ok_or_else(|| format!("{GATE_RECORD_FILE}: no row"))?;
    let mut out = vec![];
    for (date, want) in &known {
        match days.iter().find(|x| x.date == *date) {
            None => out.push(format!("{date}: the record says {want}, the gate does not look at this date")),
            Some(x) if x.verdict != *want => out.push(format!("{date}: the record says {want}, the gate says {}", x.verdict)),
            Some(_) => {}
        }
    }
    out.extend(days.iter().filter(|x| x.date.as_str() < last && !known.contains_key(x.date.as_str())).map(|x| format!("{}: the gate says {}, the record has no row", x.date, x.verdict)));
    Ok(out)
}
