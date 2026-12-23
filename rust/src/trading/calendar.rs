//! Calendar helpers. A date is a number of days since 1970-01-01.
//! `busday_*` count Monday to Friday only (the rule of numpy's default `busday` functions, which the
//! Python backtester used). `session_*` also skip the NYSE holidays (`is_holiday`, A-146).

pub type Date = i32;

/// Days since 1970-01-01 for a civil date (proleptic Gregorian).
/// The one copy of the arithmetic is `mapcheck::dates::days_from_civil`.
pub fn days_from_civil(y: i32, m: u32, d: u32) -> Date {
    mapcheck::dates::days_from_civil(i64::from(y), i64::from(m), i64::from(d)) as Date
}

/// (year, month, day) for a number of days since 1970-01-01.
pub fn civil_from_days(z: Date) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Monday = 0 ... Sunday = 6. (1970-01-01 was a Thursday.)
pub fn weekday(d: Date) -> u32 {
    (d + 3).rem_euclid(7) as u32
}

pub fn iso(d: Date) -> String {
    let (y, m, day) = civil_from_days(d);
    format!("{y:04}-{m:02}-{day:02}")
}

/// Parse `YYYY-MM-DD`.
pub fn parse_iso(s: &str) -> Option<Date> {
    let b = s.as_bytes();
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let y: i32 = s.get(0..4)?.parse().ok()?;
    let m: u32 = s.get(5..7)?.parse().ok()?;
    let d: u32 = s.get(8..10)?.parse().ok()?;
    let day = days_from_civil(y, m, d);
    // A month past 12 or a day past the month end does not round-trip (finding P5: it was read as a later date).
    (civil_from_days(day) == (y, m, d)).then_some(day)
}

fn weekdays_before(x: i32) -> i32 {
    let w = x.div_euclid(7);
    let r = x.rem_euclid(7);
    w * 5 + (0..r).filter(|k| (3 + k) % 7 < 5).count() as i32
}

/// Number of business days in `[a, b)`; negative when `a > b` (numpy `busday_count`).
pub fn busday_count(a: Date, b: Date) -> i32 {
    weekdays_before(b) - weekdays_before(a)
}

/// numpy `busday_offset`: roll `d` to a business day (`forward` or backward), then move `n`
/// business days.
pub fn busday_offset(d: Date, n: i32, roll_forward: bool) -> Date {
    let mut d = d;
    while weekday(d) >= 5 {
        d += if roll_forward { 1 } else { -1 };
    }
    d += n.div_euclid(5) * 7;
    for _ in 0..n.rem_euclid(5) {
        d += 1;
        while weekday(d) >= 5 {
            d += 1;
        }
    }
    d
}

// ---- NYSE sessions (A-146) ----

/// Easter Sunday (Gregorian computus, Meeus/Jones/Butcher).
fn easter(y: i32) -> Date {
    let a = y % 19;
    let b = y / 100;
    let c = y % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    days_from_civil(y, month as u32, day as u32)
}

/// The n-th (1-based) given weekday (Monday = 0) of a month.
fn nth_weekday(y: i32, m: u32, wd: u32, n: i32) -> Date {
    let first = days_from_civil(y, m, 1);
    first + ((wd as i32 - weekday(first) as i32).rem_euclid(7)) + 7 * (n - 1)
}

/// The last given weekday of a month.
fn last_weekday(y: i32, m: u32, wd: u32) -> Date {
    let next = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
    let last = next - 1;
    last - (weekday(last) as i32 - wd as i32).rem_euclid(7)
}

/// A fixed-date holiday as the NYSE observes it: a Saturday holiday is observed on the Friday before,
/// a Sunday holiday on the Monday after. (New Year's Day on a Saturday is not observed on 31 December.)
fn observed(y: i32, m: u32, d: u32) -> Option<Date> {
    let day = days_from_civil(y, m, d);
    match weekday(day) {
        5 if m == 1 => None,
        5 => Some(day - 1),
        6 => Some(day + 1),
        _ => Some(day),
    }
}

/// The days that the NYSE closed for a whole day (not the early closes), for the years 2005 to 2026,
/// as `is_holiday` computes them: New Year's Day, Martin Luther King Jr. Day (3rd Monday of January),
/// Washington's Birthday (3rd Monday of February), Good Friday, Memorial Day (last Monday of May),
/// Juneteenth (from 2022), Independence Day, Labor Day, Thanksgiving (4th Thursday of November),
/// Christmas, and the one-time closes 2007-01-02 (day of mourning, President Ford), 2012-10-29 and
/// 2012-10-30 (Hurricane Sandy), 2018-12-05 (President G. H. W. Bush) and 2025-01-09 (President Carter).
/// Source of the rule and of the 2026 dates: the NYSE page "Holidays and trading hours"
/// (nyse.com/markets/hours-calendars, read 2026-11-30: 2026 to 2028). The earlier years are the same
/// rule; the test `holidays_match_the_spy_bar_dates` checks them against the SPY daily bars.
pub fn is_holiday(d: Date) -> bool {
    let (y, m, day) = civil_from_days(d);
    if weekday(d) >= 5 {
        return false;
    }
    if matches!((y, m, day), (2007, 1, 2) | (2012, 10, 29) | (2012, 10, 30) | (2018, 12, 5) | (2025, 1, 9)) {
        return true;
    }
    // A New Year's Day on a Sunday is observed on Monday 2 January; the table of the year of `d` is enough.
    let fixed = |mm, dd| observed(y, mm, dd) == Some(d);
    fixed(1, 1)
        || (m == 1 && d == nth_weekday(y, 1, 0, 3))
        || (m == 2 && d == nth_weekday(y, 2, 0, 3))
        || d == easter(y) - 2
        || (m == 5 && d == last_weekday(y, 5, 0))
        || (y >= 2022 && fixed(6, 19))
        || fixed(7, 4)
        || (m == 9 && d == nth_weekday(y, 9, 0, 1))
        || (m == 11 && d == nth_weekday(y, 11, 3, 4))
        || fixed(12, 25)
}

/// A day on which the NYSE is open: Monday to Friday and not a holiday.
pub fn is_session(d: Date) -> bool {
    weekday(d) < 5 && !is_holiday(d)
}

/// Number of NYSE sessions in `[a, b)`; negative when `a > b`.
pub fn session_count(a: Date, b: Date) -> i32 {
    if a > b {
        return -session_count(b, a);
    }
    (a..b).filter(|&d| is_session(d)).count() as i32
}

/// Roll `d` to a session (`forward` or backward), then move `n` sessions.
pub fn session_offset(d: Date, n: i32, roll_forward: bool) -> Date {
    let mut d = d;
    while !is_session(d) {
        d += if roll_forward { 1 } else { -1 };
    }
    let step = if n >= 0 { 1 } else { -1 };
    let mut left = n.abs();
    while left > 0 {
        d += step;
        if is_session(d) {
            left -= 1;
        }
    }
    d
}

/// First day with a Wednesday and a Monday weekly of SPY and QQQ in this model, and the first day with
/// an expiry on every weekday (Tuesday and Thursday added). The dates are approximate: 2016 to 2018 for
/// the Monday and Wednesday weeklies, and 2022-11-14 for Tuesday and Thursday of SPY and QQQ (later than SPX; A-146; not read from a
/// page in this session). Before the first date only the Friday expiry exists.
pub const MON_WED_FROM: (i32, u32, u32) = (2018, 1, 1);
pub const EVERY_DAY_FROM: (i32, u32, u32) = (2022, 11, 14);

/// Is there a listed SPY or QQQ expiry on `d`? A session day. Before `MON_WED_FROM`: Friday only (a
/// Thursday when the Friday is a holiday). Before `EVERY_DAY_FROM`: Monday, Wednesday, Friday (a
/// Friday holiday moves to Thursday). Later: every session.
pub fn is_listed_expiry(d: Date) -> bool {
    if !is_session(d) {
        return false;
    }
    let wd = weekday(d);
    let every = days_from_civil(EVERY_DAY_FROM.0, EVERY_DAY_FROM.1, EVERY_DAY_FROM.2);
    if d >= every {
        return true;
    }
    let mw = days_from_civil(MON_WED_FROM.0, MON_WED_FROM.1, MON_WED_FROM.2);
    match wd {
        4 => true,
        3 => is_holiday(d + 1),
        0 | 2 => d >= mw,
        _ => false,
    }
}

/// The first listed expiry on or after `d`.
pub fn next_listed_expiry(d: Date) -> Date {
    let mut d = d;
    while !is_listed_expiry(d) {
        d += 1;
    }
    d
}

/// The Sunday on or after `d`.
fn sunday_on_or_after(d: Date) -> Date {
    d + (6 - weekday(d) as i32)
}

/// The last Sunday of a month.
fn last_sunday(y: i32, m: u32) -> Date {
    let next = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
    next - 1 - ((weekday(next - 1) as i32 + 1) % 7)
}

/// First and last day (both Sundays, both inclusive) of daylight saving time in New York for a
/// year, as the time zone database has them (1960 to now). The change is at 02:00 local time, so
/// the whole of both Sundays after 02:00 is in daylight saving time.
fn ny_dst_days(y: i32) -> (Date, Date) {
    match y {
        2007.. => (sunday_on_or_after(days_from_civil(y, 3, 8)), sunday_on_or_after(days_from_civil(y, 11, 1))),
        1987..=2006 => (sunday_on_or_after(days_from_civil(y, 4, 1)), last_sunday(y, 10)),
        1976..=1986 | 1967..=1973 => (last_sunday(y, 4), last_sunday(y, 10)),
        1975 => (days_from_civil(1975, 2, 23), last_sunday(y, 10)),
        1974 => (days_from_civil(1974, 1, 6), last_sunday(y, 10)),
        _ => (last_sunday(y, 4), last_sunday(y, 10)), // before 1967: New York City rule (checked from 1960)
    }
}

/// Seconds east of UTC in New York at the UTC second `utc`: -18000 (EST) or -14400 (EDT).
pub fn ny_offset(utc: i64) -> i64 {
    let day = (utc - 5 * 3600).div_euclid(86_400) as Date;
    let (y, _, _) = civil_from_days(day);
    let (start, end) = ny_dst_days(y);
    let begin = start as i64 * 86_400 + 7 * 3600; // 02:00 EST
    let finish = end as i64 * 86_400 + 6 * 3600; // 02:00 EDT
    if utc >= begin && utc < finish {
        -4 * 3600
    } else {
        -5 * 3600
    }
}

/// `-05:00` or `-04:00` for an offset in seconds.
pub fn offset_text(offset: i64) -> String {
    let a = offset.abs();
    format!("{}{:02}:{:02}", if offset < 0 { '-' } else { '+' }, a / 3600, a % 3600 / 60)
}

/// ISO week number (1 to 53).
pub fn iso_week(d: Date) -> u32 {
    let (y, _, _) = civil_from_days(d);
    let wd = weekday(d) as i32; // Monday = 0
    let thursday = d - wd + 3; // the Thursday of this ISO week decides the ISO year
    let (ty, _, _) = civil_from_days(thursday);
    let jan1 = days_from_civil(ty, 1, 1);
    let _ = y;
    ((thursday - jan1) / 7 + 1) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The body of `days_from_civil` in this file before the helper rules (T-20261206): equal output on all valid months.
    #[test]
    fn the_day_number_is_that_of_the_old_copy_for_all_valid_months() {
        for y in -1200..=3200_i32 {
            for m in 1..=12_u32 {
                for d in 0..=33_u32 {
                    let shifted = if m <= 2 { y - 1 } else { y };
                    let era = shifted.div_euclid(400);
                    let yoe = shifted - era * 400;
                    let doy = (153 * ((m as i32 + 9) % 12) + 2) / 5 + d as i32 - 1;
                    let old = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
                    assert_eq!(days_from_civil(y, m, d), old, "{y}-{m}-{d}");
                }
            }
        }
    }

    #[test]
    fn civil_round_trip_and_weekday() {
        let d = days_from_civil(2026, 11, 19);
        assert_eq!(civil_from_days(d), (2026, 11, 19));
        assert_eq!(weekday(d), 3); // Thursday
        assert_eq!(weekday(0), 3);
        assert_eq!(iso(days_from_civil(2005, 1, 3)), "2005-01-03");
        assert_eq!(parse_iso("2005-01-03"), Some(days_from_civil(2005, 1, 3)));
        // P5: a day past the month end and a bad month are refused, a leap day is accepted.
        for bad in ["2025-02-29", "2026-04-31", "2026-13-01", "2026-00-10", "2026-01-00", "2026-01-32"] {
            assert_eq!(parse_iso(bad), None, "{bad}");
        }
        assert_eq!(parse_iso("2024-02-29"), Some(days_from_civil(2024, 2, 29)));
        assert_eq!(parse_iso("2026-12-31"), Some(days_from_civil(2026, 12, 31)));
    }

    #[test]
    fn business_day_rules_match_numpy() {
        let fri = days_from_civil(2026, 11, 20);
        let mon = days_from_civil(2026, 11, 23);
        let sat = days_from_civil(2026, 11, 21);
        assert_eq!(busday_count(fri, mon), 1); // only Friday is in [Fri, Mon)
        assert_eq!(busday_count(mon, fri), -1);
        assert_eq!(busday_count(fri, fri + 1), 1);
        assert_eq!(busday_count(sat, mon), 0);
        assert_eq!(busday_offset(fri, 1, true), mon);
        assert_eq!(busday_offset(sat, 0, true), mon);
        assert_eq!(busday_offset(sat, 0, false), fri);
        assert_eq!(busday_offset(mon, -4, false), days_from_civil(2026, 11, 17));
        assert_eq!(busday_offset(mon, 11, true), days_from_civil(2026, 12, 8));
    }

    #[test]
    fn nyse_holidays_fixed_answers() {
        let h = |y, m, d| is_holiday(days_from_civil(y, m, d));
        // 2026, from the NYSE page: 1 Jan, 19 Jan, 16 Feb, 3 Apr, 25 May, 19 Jun, 3 Jul (4 Jul is a Saturday),
        // 7 Sep, 26 Nov, 25 Dec.
        for (m, d) in [(1, 1), (1, 19), (2, 16), (4, 3), (5, 25), (6, 19), (7, 3), (9, 7), (11, 26), (12, 25)] {
            assert!(h(2026, m, d), "2026-{m}-{d}");
        }
        assert!(!h(2026, 7, 4) && !h(2026, 11, 27) && !h(2026, 12, 24));
        // 2027 from the same page: 31 Dec 2027 is NOT a holiday (New Year 2028 is a Saturday); 5 Jul 2027 is (4 Jul is Sunday).
        assert!(h(2027, 7, 5) && !h(2027, 12, 31) && h(2027, 6, 18));
        // Easter 2024 is 31 March: Good Friday 29 March. Easter 2019: 21 April.
        assert_eq!(easter(2024), days_from_civil(2024, 3, 31));
        assert_eq!(easter(2019), days_from_civil(2019, 4, 21));
        assert!(h(2024, 3, 29) && h(2019, 4, 19));
        // Juneteenth starts in 2022; one-time closes.
        assert!(!h(2021, 6, 18) && h(2022, 6, 20) && h(2023, 6, 19));
        assert!(h(2018, 12, 5) && h(2025, 1, 9) && h(2012, 10, 29) && h(2007, 1, 2));
        // A weekend is not a holiday; the 2022 New Year (Saturday) is not observed on 31 Dec 2021.
        assert!(!h(2021, 12, 31) && !h(2022, 1, 1));
        // A whole year: 2024 has 10 closed weekdays (Juneteenth in, 4 July on a Thursday).
        let n = (days_from_civil(2024, 1, 1)..days_from_civil(2025, 1, 1)).filter(|&d| is_holiday(d)).count();
        assert_eq!(n, 10);
    }

    #[test]
    fn sessions_skip_holidays() {
        let wed = days_from_civil(2026, 11, 25);
        // Wed 25 Nov to Fri 27 Nov: Thursday is Thanksgiving, so [Wed, Fri) has 1 session.
        assert_eq!(session_count(wed, wed + 2), 1);
        assert_eq!(busday_count(wed, wed + 2), 2);
        assert_eq!(session_offset(wed, 1, true), wed + 2);
        assert_eq!(session_offset(wed + 2, -1, false), wed);
        assert_eq!(session_offset(days_from_civil(2026, 11, 26), 0, true), wed + 2);
        assert_eq!(session_offset(days_from_civil(2026, 11, 26), 0, false), wed);
        assert_eq!(session_count(wed + 2, wed), -1);
        let mon = days_from_civil(2026, 11, 23);
        assert_eq!(session_offset(mon, 11, true), days_from_civil(2026, 12, 9));
    }

    #[test]
    fn listed_expiries_by_era() {
        let d = |y, m, dd| days_from_civil(y, m, dd);
        // 2015: Friday only; the Thursday before Good Friday (2015-04-03) is the expiry that week.
        assert!(is_listed_expiry(d(2015, 3, 6)) && !is_listed_expiry(d(2015, 3, 4)) && !is_listed_expiry(d(2015, 3, 2)));
        assert!(is_listed_expiry(d(2015, 4, 2)) && !is_listed_expiry(d(2015, 4, 3)));
        // 2019: Monday, Wednesday, Friday.
        assert!(is_listed_expiry(d(2019, 3, 4)) && is_listed_expiry(d(2019, 3, 6)) && !is_listed_expiry(d(2019, 3, 5)) && !is_listed_expiry(d(2019, 3, 7)));
        // 2026: every session, no holiday, no weekend.
        assert!(is_listed_expiry(d(2026, 11, 24)) && !is_listed_expiry(d(2026, 11, 26)) && !is_listed_expiry(d(2026, 11, 28)));
        assert_eq!(next_listed_expiry(d(2015, 3, 3)), d(2015, 3, 6));
        assert_eq!(next_listed_expiry(d(2026, 11, 26)), d(2026, 11, 27));
    }

    #[test]
    fn holidays_match_the_spy_bar_dates() {
        // Needs the cache of `fa trade fetch`; skipped without it. SPY trades on every session, so on 2005-2026
        // a day with an SPY bar is a session and a weekday with no bar is a holiday.
        let dir = std::env::var_os("TRADING_DATA_DIR").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/raw/trading"));
        let Ok(text) = std::fs::read_to_string(dir.join("SPY_1d.csv")) else {
            eprintln!("no SPY_1d.csv: test skipped");
            return;
        };
        let bars: std::collections::BTreeSet<Date> = text.lines().skip(1).filter_map(|l| parse_iso(l.get(0..10)?)).collect();
        let (from, to) = (days_from_civil(2005, 1, 3), *bars.iter().next_back().unwrap());
        let mut bad = Vec::new();
        for d in from..=to {
            if weekday(d) < 5 && bars.contains(&d) == is_holiday(d) {
                bad.push(iso(d));
            }
        }
        assert!(bad.is_empty(), "calendar and SPY bars disagree on {bad:?}");
    }

    #[test]
    fn new_york_offset_follows_the_us_rules() {
        let at = |y, m, d, h: i64, mi: i64| days_from_civil(y, m, d) as i64 * 86_400 + h * 3600 + mi * 60;
        // 2026: starts Sunday March 8 at 02:00 EST (07:00 UTC), ends Sunday November 1 at 02:00 EDT (06:00 UTC).
        assert_eq!(ny_offset(at(2026, 3, 8, 6, 59)), -18_000);
        assert_eq!(ny_offset(at(2026, 3, 8, 7, 0)), -14_400);
        assert_eq!(ny_offset(at(2026, 11, 1, 5, 59)), -14_400);
        assert_eq!(ny_offset(at(2026, 11, 1, 6, 0)), -18_000);
        assert_eq!(ny_offset(at(2026, 11, 18, 20, 30)), -18_000);
        assert_eq!(ny_offset(at(2026, 8, 26, 13, 30)), -14_400);
        // 1995 (first Sunday of April to last Sunday of October), 1980 (last Sunday of April), 1974 (January 6).
        assert_eq!(ny_offset(at(1995, 4, 2, 7, 0)), -14_400);
        assert_eq!(ny_offset(at(1995, 4, 1, 12, 0)), -18_000);
        assert_eq!(ny_offset(at(1980, 4, 27, 12, 0)), -14_400);
        assert_eq!(ny_offset(at(1980, 4, 20, 12, 0)), -18_000);
        assert_eq!(ny_offset(at(1974, 1, 7, 12, 0)), -14_400);
        assert_eq!(ny_offset(at(1962, 10, 20, 12, 0)), -14_400);
        assert_eq!(offset_text(-18_000), "-05:00");
        assert_eq!(offset_text(-14_400), "-04:00");
    }

    #[test]
    fn iso_week_numbers() {
        assert_eq!(iso_week(days_from_civil(2026, 1, 1)), 1);
        assert_eq!(iso_week(days_from_civil(2021, 1, 3)), 53);
        assert_eq!(iso_week(days_from_civil(2024, 12, 30)), 1);
        assert_eq!(iso_week(days_from_civil(2026, 11, 19)), 47);
    }
}
