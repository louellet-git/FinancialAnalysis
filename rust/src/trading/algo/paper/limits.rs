use super::*;

/// The paper limits. Source: `chiefs/louellet-git/quality/proposal-sleeve-limits.md` (table "Proposed limits", the PAPER table, not the
/// live pilot), approved by the owner 2026-11-21; the order caps are `docs/QUALITY-STANDARDS.md` section 8 control 6 (5% and 10 orders
/// a day); the rate cap and the size cap of step A are set by the ticket `T-20261121-algo-paper-orders` (2026-11-25).
/// The capital of every percent limit is the SLEEVE capital: the capital share of the sleeve (`SLEEVE_STOCK_SHARE_PCT`, `SLEEVE_OPTION_SHARE_PCT`)
/// times the equity of the paper account, read before the run (decision of Quality and Risk, 2026-11-30, gate G3 of step B).
pub struct Limits {
    /// Gross exposure at most this percent (no leverage): the sleeve's own positions plus the order against the sleeve capital, and the positions
    /// of the whole account plus the order against the smaller of the account equity and the sum of the sleeve capitals (`account_gross_limit`).
    pub gross_pct: f64,
    /// One position at entry, percent of the capital.
    pub position_entry_pct: f64,
    /// One position at market, percent of the capital (the value that a held position can reach).
    pub position_market_pct: f64,
    /// One issuer in the whole book (one account: the account is the book).
    pub issuer_pct: f64,
    /// A position at most this percent of the 20-day average daily dollar volume.
    pub adv_pct: f64,
    /// The loss of one New York day, percent of the capital: the stop.
    pub day_loss_pct: f64,
    /// The fall from the peak of the sleeve, percent: no run starts below it.
    pub sleeve_stop_pct: f64,
    /// One order at most this percent of the capital.
    pub order_pct: f64,
    pub orders_per_day: usize,
    /// At most this many orders in 60 seconds. One order each 10 seconds is far above what a one-minute rule makes: a hit is a bug.
    pub orders_per_min: usize,
    /// Step A: at most this many shares in an order and in the position.
    pub max_qty: i64,
}

pub const LIMITS: Limits = Limits {
    gross_pct: 100.0,
    position_entry_pct: 10.0,
    position_market_pct: 15.0,
    issuer_pct: 15.0,
    adv_pct: 1.0,
    day_loss_pct: 2.0,
    sleeve_stop_pct: 10.0,
    order_pct: 5.0,
    orders_per_day: 10,
    orders_per_min: 6,
    max_qty: 1,
};

/// An order that is open this long (ms) is cancelled: a marketable limit fills at once; a stale order must not fill later.
pub const ORDER_TTL_MS: i64 = 30_000;

/// The pause between two reads of an open order (ms).
pub const POLL_EVERY_MS: i64 = 2_000;

/// API errors in a row that end the run (control 5).
pub const MAX_API_ERRORS: usize = 3;

// ---------------------------------------------------------------- limits and checks

pub struct OrderReq {
    pub instrument: Instrument,
    pub symbol: String,
    pub side: Side,
    pub qty: i64,
    pub limit: f64,
}

/// The facts that the checks need. `None` is "could not read": the order is refused (fail closed) in a real run.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub capital: Option<f64>,
    pub cash: Option<f64>,
    /// The market value of the sleeve's OWN positions (its ledger at the broker's values, `sleeve_gross`). `None`: not known.
    pub gross: Option<f64>,
    /// The market value of all the positions of the account, and the equity of the account (the account limit).
    pub account_gross: Option<f64>,
    pub account_equity: Option<f64>,
    /// The sum of the capital shares of the sleeves that run (`Running::pct`), percent of the account equity. `None`: not known.
    pub running_pct: Option<f64>,
    pub position_qty: Option<i64>,
    pub open_buy_qty: i64,
    pub open_sell_qty: i64,
    pub adv: Option<f64>,
    pub orders_today: usize,
    pub orders_last_min: usize,
    pub budget_left: usize,
    /// Step B: the number of option positions in the account (control 6 a: at most one). `None`: not known.
    pub option_positions: Option<usize>,
    /// S3: the sleeve's OWN cash: its capital share of `last_equity`, less its own positions at the mark, less its own open buy orders. A buy
    /// above it is refused (each sleeve, also when the account has cash; the account cash check stays as the second guard). `None`: not known.
    pub sleeve_cash: Option<f64>,
}

/// A stock symbol: capital letters and a dot only. An option symbol (the OCC form has digits) is not one.
pub fn is_stock_symbol(s: &str) -> bool {
    !s.is_empty() && s.len() <= 6 && s.chars().all(|c| c.is_ascii_uppercase() || c == '.')
}

/// The checks of one order. Returns `(refusals, not_evaluated)`. With `strict` (a real run) a missing fact is a refusal;
/// in a dry run it is listed as not evaluated.
pub fn check_order(req: &OrderReq, f: &Facts, strict: bool) -> (Vec<String>, Vec<String>) {
    let (mut no, mut skipped) = (vec![], vec![]);
    let mut need = |name: &str, missing: bool, no: &mut Vec<String>| {
        if missing {
            if strict {
                no.push(format!("cannot check: {name} is not known"));
            } else {
                skipped.push(name.to_string());
            }
        }
        missing
    };
    let is_option = req.instrument == Instrument::Option;
    if is_option {
        // Control 6 a: a long call of an allowed underlying, in the OCC form. No put, no index option.
        if !SYMBOLS.iter().any(|u| option::is_call_of(&req.symbol, u)) {
            no.push(format!("symbol '{}' is not a call of {} (control 6 a: a long SPY call only, no put, no index option)", req.symbol, SYMBOLS.join(", ")));
        }
    } else {
        if !is_stock_symbol(&req.symbol) {
            no.push(format!("symbol '{}' is not a stock symbol (no option in step A)", req.symbol));
        }
        if !SYMBOLS.contains(&req.symbol.as_str()) {
            no.push(format!("symbol '{}' is not allowed in step A (only {})", req.symbol, SYMBOLS.join(", ")));
        }
    }
    if req.qty < 1 || req.qty > LIMITS.max_qty {
        no.push(format!("quantity {} is outside 1..={} (the cap of step A and of control 6 a)", req.qty, LIMITS.max_qty));
    }
    if !(req.limit.is_finite() && req.limit > 0.0) {
        no.push(format!("limit price {} is not valid", req.limit));
    }
        // An order may need its own cancel later (the TTL cancel counts as an order too), so a new order goes only when both fit in the cap:
        // at 9 of 10 the next order could make 11.
        if f.orders_today + 2 > LIMITS.orders_per_day {
            no.push(format!("{} orders today: the cap is {} ({CAP_REACHED_TEXT})", f.orders_today, LIMITS.orders_per_day));
        }
        if f.orders_last_min >= LIMITS.orders_per_min {
            no.push(format!("{} orders in the last minute: the cap is {}", f.orders_last_min, LIMITS.orders_per_min));
        }
    if f.budget_left == 0 {
        no.push("the request budget of the minute is used".into());
    }
    // Control 6 b: the maximum loss of a long option is the debit times 100; it is the order value.
    let mult = if is_option { option::MULTIPLIER as f64 } else { 1.0 };
    let value = req.qty as f64 * req.limit * mult;
    match req.side {
        Side::Sell => {
            if !need("the position", f.position_qty.is_none(), &mut no) {
                let pos = f.position_qty.unwrap_or(0);
                if pos - f.open_sell_qty - req.qty < 0 {
                    no.push(format!("a sell of {} would make the position negative (position {pos}, open sells {}): long only in step A, no short", req.qty, f.open_sell_qty));
                }
            }
        }
        Side::Buy => {
            let pos = f.position_qty;
            if !need("the position", pos.is_none(), &mut no) {
                let after = pos.unwrap_or(0) + f.open_buy_qty + req.qty;
                if after > LIMITS.max_qty {
                    no.push(format!("the position would be {after} shares: the cap of step A is {}", LIMITS.max_qty));
                }
                let after_value = after as f64 * req.limit * mult;
                if is_option && !need("the number of option positions", f.option_positions.is_none(), &mut no) && f.option_positions.unwrap_or(0) > 0 {
                    no.push(format!("{} option position(s) are open: control 6 a allows at most one for the sleeve", f.option_positions.unwrap_or(0)));
                }
                if !need("the capital", f.capital.is_none(), &mut no) {
                    let cap = f.capital.unwrap_or(0.0);
                    let over = |name: &str, v: f64, pct: f64, no: &mut Vec<String>| {
                        if v > cap * pct / 100.0 {
                            no.push(format!("{name}: {v:.2} USD is over {pct}% of the capital {cap:.2} USD"));
                        }
                    };
                    over("one order", value, LIMITS.order_pct, &mut no);
                    over("one position at entry", after_value, LIMITS.position_entry_pct, &mut no);
                    over("one position at market", after_value * 1.0, LIMITS.position_market_pct, &mut no);
                    over("one issuer", after_value, LIMITS.issuer_pct, &mut no);
                    if !need("the gross exposure", f.gross.is_none(), &mut no) && f.gross.unwrap_or(0.0) + value > cap * LIMITS.gross_pct / 100.0 {
                        no.push(format!("gross exposure {:.2} USD plus {value:.2} USD is over {}% of the capital", f.gross.unwrap_or(0.0), LIMITS.gross_pct));
                    }
                }
                // The account limit: the positions of the whole account plus the order. It catches a position that is in no sleeve.
                if !need("the gross exposure of the account", f.account_gross.is_none(), &mut no) && !need("the account equity", f.account_equity.is_none(), &mut no) && !need("the sum of the sleeves that run", f.running_pct.is_none(), &mut no) {
                    let (all, equity, pct) = (f.account_gross.unwrap_or(0.0), f.account_equity.unwrap_or(0.0), f.running_pct.unwrap_or(0.0));
                    let limit = account_gross_limit(equity, pct);
                    if all + value > limit {
                        no.push(format!("account gross exposure {all:.2} USD plus {value:.2} USD is over {limit:.2} USD, the smaller of the account equity {equity:.2} USD and the capital of the sleeves that run {:.2} USD", equity * pct / 100.0));
                    }
                }
                if !need("the 20-day dollar volume", f.adv.is_none(), &mut no) {
                    let adv = f.adv.unwrap_or(0.0);
                    if after_value > adv * LIMITS.adv_pct / 100.0 {
                        no.push(format!("liquidity: position {after_value:.2} USD is over {}% of the 20-day dollar volume {adv:.0} USD", LIMITS.adv_pct));
                    }
                }
            }
            // No margin: the order value must be inside the sleeve's own cash, and inside the cash of the account (the second guard). Both are a
            // refusal of the order, never a retry.
            if !need("the sleeve's own cash", f.sleeve_cash.is_none(), &mut no) && value > f.sleeve_cash.unwrap_or(0.0) + 1e-9 {
                no.push(format!("the sleeve's own cash: the order value {value:.2} USD is over the sleeve's own cash {:.2} USD (its capital share of last_equity less its positions and its open buys)", f.sleeve_cash.unwrap_or(0.0)));
            }
            if !need("the cash", f.cash.is_none(), &mut no) && value > f.cash.unwrap_or(0.0) {
                no.push(format!("no margin: the order value {value:.2} USD is over the cash {:.2} USD", f.cash.unwrap_or(0.0)));
            }
        }
    }
    (no, skipped)
}

/// The window of a day. On an early-close day (`close_secs` before 16:00) the last two times move with the close: 15 and 5 minutes before it.
pub fn window_for(close_secs: i64) -> Window {
    let hm = |t: &str| super::cli::until_secs(t).unwrap_or(0);
    Window { earliest: hm(EARLIEST_NEW_YORK), no_new: hm(NO_NEW_POSITION_AFTER_NEW_YORK).min(close_secs - 15 * 60), latest: hm(LATEST_UNTIL_NEW_YORK).min(close_secs - 5 * 60) }
}

/// The time check of one order: `None` when the order may go, else the reason. A buy opens or adds to a long position; a sell closes or reduces it.
pub fn window_refusal(w: &Window, tod: i64, side: Side) -> Option<String> {
    let at = |t: i64| format!("{:02}:{:02}", t / 3600, t % 3600 / 60);
    if tod < w.earliest {
        return Some(format!("it is {} New York: no order before {} (the opening quotes are not settled)", at(tod), at(w.earliest)));
    }
    if tod >= w.latest {
        return Some(format!("it is {} New York: no order from {}", at(tod), at(w.latest)));
    }
    if side == Side::Buy && tod >= w.no_new {
        return Some(format!("it is {} New York: no order that opens or adds to a position from {} (a closing order may go until {})", at(tod), at(w.no_new), at(w.latest)));
    }
    None
}
