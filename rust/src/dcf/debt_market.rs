//! The debt at market value in the step from company value to equity value (`Rules::debt_market`, record A-048; design
//! `analysis/priors/debt_market_value_design_2026-12-23.md`, result `debt_market_value_result_2026-12-23.md`).
//!
//! Only the case that passed the test is here: a company with a reported fair value of its debt and a maturity ladder.
//! `R = F + M(d) - M(e)`: `F` is the reported fair value over the book value of the same scope and 10-K (date `e`; the book value
//! rule of the design is `DebtNote::book_in_f`), and `M(date)` is
//! the value of the ladder as bonds on the zero curve of that date plus the spread of the model. `d` is the model date.
//! Without a reported fair value, `R = 1` (test D1 failed). The interest, the discount rate and the equity weight do not change.
//! No price is an input.

use super::auto::{AutoInputs, CurveNumbers};
use mapcheck::mapper::PeriodData;
use mapcheck::registry::Registry;
use std::path::Path;

/// The maturity of each of the six amounts of the ladder (years).
const MATURITIES: [f64; 6] = [0.5, 1.5, 2.5, 3.5, 4.5, 15.0];
/// A reported ratio of fair value to book value outside this range shows two different scopes.
pub(super) const F_RANGE: (f64, f64) = (0.6, 1.4);
/// The limits of `M`.
const M_RANGE: (f64, f64) = (0.6, 1.4);
/// The limits of the coupon (interest expense over the mean book value).
const COUPON_RANGE: (f64, f64) = (0.005, 0.15);
/// The smallest number of amounts of the ladder with a positive value.
const MIN_AMOUNTS: usize = 3;
/// The oldest GSW row that is still the curve of the date of the 10-K (days; the age of a price, A-012).
const CURVE_MAX_AGE_DAYS: i64 = 10;
/// The largest gap between two book values of one scope (design, "Correction after the gate": a judgement, not fitted).
const BOOK_GAP: f64 = 0.01;
/// The variables of the book value of the debt, in the sequence of the test (the first with a tag value counts).
const BOOK_VARIABLES: [&str; 4] = ["long_term_debt_total", "total_debt", "debt_carrying_amount", "long_term_debt"];
const LADDER_VARIABLES: [&str; 6] = ["debt_maturity_year1", "debt_maturity_year2", "debt_maturity_year3", "debt_maturity_year4", "debt_maturity_year5", "debt_maturity_after_year5"];

/// The facts of the last 10-K that the rule reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DebtNote {
    /// The end of the fiscal year (the date `e`) and the filing date of the fair value.
    pub end: String,
    pub filed: String,
    /// The reported fair value, and the book value of the same scope in the note (`[[pair]]` of the registry): NB.
    pub fair: Option<f64>,
    pub pair_book: Option<f64>,
    /// The long-term debt (current part included), the short-term borrowings and the unamortized issue discount and cost of the
    /// same filing. The first two give B. All three decide which book value goes into `F` (`DebtNote::book_in_f`).
    pub long_term: Option<f64>,
    pub short_term: Option<f64>,
    pub discount: Option<f64>,
    /// The book value of the debt of the same filing, for the coupon and the amount after year 5 (as in the test).
    pub book: Option<f64>,
    /// The book value at the start of the year (the end of the fiscal year before).
    pub book_before: Option<f64>,
    /// Principal in years 1 to 5 and after year 5, from the same filing.
    pub ladder: [Option<f64>; 6],
    pub interest: Option<f64>,
}

/// The value of a variable that a tag gives (a formula value does not count: its terms can be of two filings).
fn tagged(registry: &Registry, p: &PeriodData, name: &str) -> Option<f64> {
    let i = registry.try_var(name)?;
    p.values[i].filter(|_| p.from_tag(i))
}

impl DebtNote {
    /// The note of the fiscal year `last`; `before` is the fiscal year before it.
    pub fn from_periods(registry: &Registry, last: &PeriodData, before: Option<&PeriodData>) -> DebtNote {
        let fair_filed = last.filed_of(registry, "debt_fair_value");
        let same_filing = |name: &str| fair_filed.is_some() && last.filed_of(registry, name) == fair_filed;
        let year_before = before.filter(|b| {
            let (Some(a), Some(z)) = (mapcheck::dates::parse(&b.end), mapcheck::dates::parse(&last.end)) else { return false };
            (350..=380).contains(&(z - a))
        });
        // the book value at the start: the column of the same filing, else that of the 10-K of the year before (as in the test)
        let book_before = year_before.and_then(|b| {
            let own = BOOK_VARIABLES.iter().filter(|n| fair_filed.is_some() && b.filed_of(registry, n) == fair_filed).find_map(|n| tagged(registry, b, n));
            own.or_else(|| BOOK_VARIABLES.iter().find_map(|n| tagged(registry, b, n)))
        });
        let own = |name: &str| tagged(registry, last, name).filter(|b| *b > 0.0 && same_filing(name));
        // the long-term debt of the balance sheet: its variable from a tag, else the two lines of the same filing (the formula of
        // the variable; a current part of 0 counts)
        let long_term = own("long_term_debt_total").or_else(|| {
            let current = tagged(registry, last, "long_term_debt_current").filter(|b| *b >= 0.0 && same_filing("long_term_debt_current"))?;
            Some(own("long_term_debt")? + current)
        });
        DebtNote {
            end: last.end.clone(),
            filed: fair_filed.or(last.filed.as_deref()).unwrap_or_default().to_string(),
            fair: tagged(registry, last, "debt_fair_value"),
            pair_book: own("debt_fair_value_book"),
            long_term,
            short_term: own("short_term_borrowings"),
            discount: own("debt_discount_unamortized"),
            book: BOOK_VARIABLES.iter().filter(|n| same_filing(n)).find_map(|n| tagged(registry, last, n)).filter(|b| *b > 0.0),
            book_before,
            ladder: LADDER_VARIABLES.map(|n| tagged(registry, last, n).filter(|_| same_filing(n))),
            interest: last.get(registry, "interest_expense").map(f64::abs),
        }
    }
}

/// Which book value goes into `F` (design, "Correction after the gate").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookCase {
    /// 1: NB is not more than 1% above B, or the filing has no B: `F` uses NB.
    Note,
    /// 2: NB is more than 1% above B, and NB less the issue discount is within 1% of B or of the long-term debt: the note gives
    /// the principal, and `F` uses NB - D.
    Principal,
    /// 3: the two have scopes that the facts do not explain: the debt stays at its book value.
    TwoScopes,
}

impl DebtNote {
    /// B: the long-term debt and the short-term borrowings of the balance sheet. `None` without a long-term debt.
    pub fn balance(&self) -> Option<f64> {
        self.long_term.map(|l| l + self.short_term.unwrap_or(0.0))
    }

    /// The case and the book value that goes into `F` (`None` in case 3). `None`: the note has no book value of a pair.
    pub fn book_in_f(&self) -> Option<(BookCase, Option<f64>)> {
        let note = self.pair_book?;
        let Some(balance) = self.balance() else { return Some((BookCase::Note, Some(note))) };
        if note <= balance * (1.0 + BOOK_GAP) {
            return Some((BookCase::Note, Some(note)));
        }
        let near = |x: f64, to: f64| (x - to).abs() <= BOOK_GAP * to;
        let net = self.discount.filter(|d| *d > 0.0).map(|d| note - d).filter(|n| near(*n, balance) || self.long_term.is_some_and(|l| near(*n, l)));
        Some(net.map_or((BookCase::TwoScopes, None), |n| (BookCase::Principal, Some(n))))
    }
}

/// The GSW curve of the date `end`: the last row on or before it, not older than `CURVE_MAX_AGE_DAYS`.
pub(super) fn curve_of_end(curves: &crate::forwards::Dataset, end: &str) -> Option<CurveNumbers> {
    super::auto::curve_on(curves, end).ok().filter(|c| {
        let (Some(row), Some(e)) = (mapcheck::dates::parse(&c.date), mapcheck::dates::parse(end)) else { return false };
        e - row <= CURVE_MAX_AGE_DAYS
    })
}

/// The GSW curve of the date of each 10-K (the curve of the date `e`). A company with no note or no curve keeps the book value.
pub fn attach(inputs: &mut [AutoInputs], cache: &Path) {
    let Some(curves) = std::fs::read_to_string(cache.join("rates").join("gsw_feds200628.csv")).ok().and_then(|t| crate::forwards::parse_gsw(&t).ok()) else { return };
    for inp in inputs {
        let Some(end) = inp.debt_note.as_ref().filter(|n| n.fair.is_some()).map(|n| n.end.clone()) else { continue };
        inp.debt_curve = curve_of_end(&curves, &end);
    }
}

/// The zero yield (continuous, decimal) of `t` years: the yields of the whole years of the curve, a straight line between
/// them, and the 1-year yield below 1 year (the reading of the test).
fn zero(c: &CurveNumbers, t: f64) -> f64 {
    let nss = crate::fit::Nss { b0: c.beta0 / 100.0, b1: c.beta1 / 100.0, b2: c.beta2 / 100.0, b3: c.beta3 / 100.0, tau1: c.tau1, tau2: c.tau2 };
    let k = t.max(1.0).floor();
    let w = t.max(1.0) - k;
    (1.0 - w) * nss.zero(k) + w * nss.zero(k + 1.0)
}

/// The value of one unit of principal due in `years`, with the coupon `coupon` paid each half year.
fn bond(curve: &CurveNumbers, years: f64, coupon: f64, spread: f64) -> f64 {
    let discount = |t: f64| (-(zero(curve, t) + spread) * t).exp();
    let coupons: f64 = (0..(2.0 * years) as usize).map(|k| years - 0.5 * k as f64).map(|t| coupon / 2.0 * discount(t)).sum();
    coupons + discount(years)
}

/// `M`: the value of the ladder over its principal, kept in `M_RANGE`. The principal must be above 0.
pub fn market_ratio(curve: &CurveNumbers, ladder: &[f64; 6], coupon: f64, spread: f64) -> f64 {
    let principal: f64 = ladder.iter().sum();
    let value: f64 = ladder.iter().zip(MATURITIES).map(|(a, t)| a * bond(curve, t, coupon, spread)).sum();
    (value / principal).clamp(M_RANGE.0, M_RANGE.1)
}

/// The ladder for the value: a missing amount after year 5 is the book value less the five amounts (not below 0).
/// `None`: fewer than `MIN_AMOUNTS` amounts are positive.
fn full_ladder(ladder: &[Option<f64>; 6], book: f64) -> Option<[f64; 6]> {
    let mut l = *ladder;
    if l[5].is_none() && l[..5].iter().any(Option::is_some) {
        l[5] = Some((book - l[..5].iter().map(|v| v.unwrap_or(0.0)).sum::<f64>()).max(0.0));
    }
    let l = l.map(|v| v.unwrap_or(0.0).max(0.0));
    (l.iter().filter(|v| **v > 0.0).count() >= MIN_AMOUNTS).then_some(l)
}

/// The case of one company on one model date.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    /// A reported fair value with a ladder: `r = f + md - me`; `book` is the book value in `f`.
    Market { f: f64, md: f64, me: f64, r: f64, book: f64 },
    /// The book value stays (`R = 1`), and why.
    Book(&'static str),
}

impl Outcome {
    /// The dollars that the debt of the bridge gets: `(R - 1) x min(book value in F, debt of the model)`.
    pub fn correction(&self, debt: f64) -> f64 {
        match *self {
            Outcome::Market { r, book, .. } => (r - 1.0) * book.min(debt.max(0.0)),
            Outcome::Book(_) => 0.0,
        }
    }
}

/// The ratio of the market value to the book value on the model date `as_of` (the curve `now` is that of the model).
pub fn evaluate(note: Option<&DebtNote>, then: Option<&CurveNumbers>, now: Option<&CurveNumbers>, as_of: &str, spread: f64) -> Outcome {
    use Outcome::Book;
    let Some(n) = note else { return Book("no 10-K values") };
    if !as_of.is_empty() && n.filed.as_str() > as_of.get(..10).unwrap_or(as_of) {
        return Book("the last 10-K was filed after the model date");
    }
    let Some(fair) = n.fair else { return Book("no reported fair value") };
    let Some((note_book, (_, in_f))) = n.pair_book.zip(n.book_in_f()) else { return Book("the fair value and the book value in the filing are not of the same scope (a mixed pair)") };
    let Some(in_f) = in_f else { return Book("the note and the balance sheet have two scopes that the facts do not explain") };
    let book = n.book.unwrap_or(note_book);
    let f = fair / in_f;
    if !(F_RANGE.0..=F_RANGE.1).contains(&f) {
        return Book("fair value over book value is outside 0.6 to 1.4");
    }
    let Some(ladder) = full_ladder(&n.ladder, book) else { return Book("the maturity ladder has fewer than 3 amounts") };
    let coupon = match (n.interest, n.book_before) {
        (Some(i), Some(before)) if i > 0.0 && book + before > 0.0 => i / ((book + before) / 2.0),
        _ => return Book("no coupon: no interest expense or no book value at the start of the year"),
    };
    if !(COUPON_RANGE.0..=COUPON_RANGE.1).contains(&coupon) {
        return Book("the coupon (interest over book value) is outside 0.5% to 15%");
    }
    let Some(then) = then else { return Book("no GSW curve on the date of the 10-K") };
    let Some(now) = now else { return Book("no curve on the model date") };
    let (me, md) = (market_ratio(then, &ladder, coupon, spread), market_ratio(now, &ladder, coupon, spread));
    Outcome::Market { f, md, me, r: f + md - me, book: in_f }
}
