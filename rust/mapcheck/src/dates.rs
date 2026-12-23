//! Calendar dates as day numbers (days from 1970-01-01), with no external crate.

/// Days from 1970-01-01 for a proleptic Gregorian date.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Days in a month of a proleptic Gregorian year (the month is 1 to 12).
pub fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// "YYYY-MM-DD" -> day number. None if the text is not a date.
pub fn parse(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = text[0..4].parse().ok()?;
    let month: i64 = text[5..7].parse().ok()?;
    let day: i64 = text[8..10].parse().ok()?;
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// The text of the day `days` after the date text "YYYY-MM-DD" (negative: before). The one rule for a bad date: `None`, no
/// guess. Bad: a different form, a sign or a space in a field, a month that is not 1 to 12, a day that the month does not have.
pub fn add_days(date: &str, days: i64) -> Option<String> {
    let digits = date.bytes().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    let day = parse(date).filter(|_| digits)?;
    Some(format(day + days))
}

/// Day number -> (year, month, day) of the proleptic Gregorian calendar.
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// Day number -> "YYYY-MM-DD".
pub fn format(days: i64) -> String {
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The most days after 31 December at which a 52/53-week year can end and still be the year of that December.
pub const FISCAL_YEAR_SPILL_DAYS: i64 = 10;

/// The calendar year of a fiscal year that ends on `end` ("YYYY-MM-DD"): the year of the end date, but an end in the first ten
/// days of January is of the year before (a 52/53-week year: 2023-01-01 is the year 2022). This is the one rule of all
/// fiscal-year labels of the store, the backtest and the report. The filer's naming is added to it
/// (`CompanyFacts::fiscal_year_offset`).
pub fn fiscal_year_of_end(end: &str) -> Option<i32> {
    let day = parse(end.get(..10)?)?;
    i32::try_from(civil_from_days(day - FISCAL_YEAR_SPILL_DAYS).0).ok()
}

/// Today (UTC) as a day number.
pub fn today() -> i64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    secs / 86_400
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The body of `format` before RF stage 2 (it held the arithmetic that `civil_from_days` now holds).
    fn old_format(days: i64) -> String {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
        format!("{year:04}-{month:02}-{day:02}")
    }

    #[test]
    fn format_gives_the_same_output_as_before_rf_stage_2() {
        for days in (-1_000_000..=1_500_000).step_by(7).chain(-800..=800) {
            assert_eq!(format(days), old_format(days), "{days}");
        }
    }

    #[test]
    fn round_trip() {
        for text in ["1970-01-01", "2000-02-29", "2024-12-31", "2026-11-19"] {
            assert_eq!(format(parse(text).unwrap()), text);
        }
        assert_eq!(parse("1970-01-01"), Some(0));
        assert_eq!(parse("2024-12-31").unwrap() - parse("2024-01-01").unwrap(), 365);
    }

    #[test]
    fn add_days_crosses_month_and_year_ends_and_gives_none_for_a_bad_date() {
        for (date, days, want) in [("2020-12-31", 90, "2021-03-31"), ("2023-12-31", 90, "2024-03-30"), ("2026-03-01", -1, "2026-02-28"), ("2024-02-28", 1, "2024-02-29")] {
            assert_eq!(add_days(date, days).as_deref(), Some(want), "{date} {days}");
        }
        // equal output on the old inputs: each valid date text gives the day number plus the step, as the three old copies did
        for day in parse("2000-01-01").unwrap()..=parse("2030-12-31").unwrap() {
            assert_eq!(add_days(&format(day), 90), Some(format(day + 90)));
            assert_eq!(add_days(&format(day), -730), Some(format(day - 730)));
        }
        for bad in ["", "n/a", "2024-1-5", " 2024-01-05", "2024-01-05T00:00:00", "2024-13-01", "2026-02-30", "2024-+1-05", "+024-01-05"] {
            assert_eq!(add_days(bad, 1), None, "{bad:?}");
        }
    }

    #[test]
    fn rejects_text_that_is_not_a_date() {
        assert_eq!(parse("2024-13-01"), None);
        assert_eq!(parse("20241231"), None);
        assert_eq!(parse(""), None);
    }

    #[test]
    fn rejects_a_day_beyond_the_month_length() {
        assert_eq!(parse("2026-02-31"), None);
        assert_eq!(parse("2026-04-31"), None);
        assert_eq!(parse("2026-02-29"), None);
        assert_eq!(parse("1900-02-29"), None);
        assert!(parse("2024-02-29").is_some() && parse("2000-02-29").is_some());
        assert_eq!(parse("2026-02-28").map(|d| d + 1), parse("2026-03-01"));
        assert_eq!(parse("2026-01-00"), None);
    }

    #[test]
    fn a_year_end_in_the_first_days_of_january_is_of_the_year_before() {
        // Johnson & Johnson: two year ends in the calendar year 2023
        assert_eq!(fiscal_year_of_end("2023-01-01"), Some(2022));
        assert_eq!(fiscal_year_of_end("2023-12-31"), Some(2023));
        assert_eq!(fiscal_year_of_end("2022-01-02"), Some(2021));
        assert_eq!(fiscal_year_of_end("2021-01-10"), Some(2020));
        assert_eq!(fiscal_year_of_end("2021-01-11"), Some(2021));
        assert_eq!(fiscal_year_of_end("2024-01-28"), Some(2024));
        assert_eq!(fiscal_year_of_end("2024-12-31T00:00:00"), Some(2024));
        assert_eq!(fiscal_year_of_end("2024"), None);
    }
}
