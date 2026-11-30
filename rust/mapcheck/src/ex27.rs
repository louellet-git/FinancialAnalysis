//! EX-27 financial data schedules (SEC EDGAR, 10-K filings of about 1995 to mid-2001).
//!
//! The SEC required a schedule of tagged summary numbers as exhibit 27 of a filing until June 2001. A schedule has an
//! article type (5 commercial companies, 7 insurers, 9 banks, BD broker-dealers, UT utilities), a multiplier, and tags.
//! The schedule has no cash flow line: a free cash flow from it does not exist. A value that the code derives from
//! other tags (a revenue sum, shares from income and EPS) carries `exact: false` and a basis text.

use std::collections::BTreeMap;

/// One schedule (one column of one EX-27 document).
#[derive(Debug, Clone, PartialEq)]
pub struct Ex27 {
    /// `5`, `7`, `9`, `BD`, `UT` ... (as written; empty if the tag is missing).
    pub article: String,
    /// The value of `<MULTIPLIER>`. If the tag is missing: the unit in the legend ("in thousands"), else 1.
    pub multiplier: f64,
    /// `tag`, `legend` (the tag is missing; the legend names the unit) or `assumed 1` (no unit anywhere: do not trust).
    pub multiplier_basis: &'static str,
    /// `YEAR`, `12-MOS`, `3-MOS` ...
    pub period_type: String,
    /// ISO date of `<PERIOD-END>` (empty if the date is not readable).
    pub period_end: String,
    /// The numbers as printed (not multiplied).
    pub tags: BTreeMap<String, f64>,
}

/// A value in dollars (or in shares, or per share) with its basis.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub value: f64,
    /// False when the value is an approximation (a sum of tags, or a quotient).
    pub exact: bool,
    pub basis: String,
}

/// The standard fields of one schedule.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fields {
    pub revenue: Option<Field>,
    pub net_income: Option<Field>,
    pub total_assets: Option<Field>,
    /// Long-term debt only (the tag differs by article; short-term debt is not in it).
    pub debt: Option<Field>,
    pub eps_basic: Option<Field>,
    pub eps_diluted: Option<Field>,
    /// Net income divided by basic EPS: always an approximation.
    pub shares_implied: Option<Field>,
}

/// The bodies of the EX-27 documents of a full submission text (`<TYPE>EX-27...` to `</DOCUMENT>`).
pub fn documents(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("<TYPE>EX-27") {
        let tail = &rest[start..];
        let end = tail.find("</DOCUMENT>").unwrap_or(tail.len());
        out.push(&tail[..end]);
        rest = &tail[end..];
    }
    out
}

/// A printed number: "1,234", "(2,480)", "-5", "$ 3.5", "12 <F1>" -> value. None for text.
pub fn parse_number(raw: &str) -> Option<f64> {
    let mut s = raw.trim();
    if let Some(i) = s.find('<') {
        s = s[..i].trim();
    }
    let negative = (s.starts_with('(') && s.ends_with(')')) || s.starts_with('-');
    let digits: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
    if digits.is_empty() || digits == "." {
        return None;
    }
    let v: f64 = digits.parse().ok()?;
    Some(if negative { -v } else { v })
}

/// "DEC-31-1997" -> "1997-12-31". Empty if the text is not in this form.
pub fn parse_date(raw: &str) -> String {
    let parts: Vec<&str> = raw.trim().split('-').collect();
    if parts.len() != 3 {
        return String::new();
    }
    let month = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"].iter().position(|m| parts[0].to_uppercase().starts_with(m));
    match (month, parts[1].trim().parse::<u32>(), parts[2].trim().parse::<u32>()) {
        (Some(m), Ok(d), Ok(y)) if (1..=31).contains(&d) && y > 1900 => format!("{y:04}-{:02}-{d:02}", m + 1),
        _ => String::new(),
    }
}

/// The unit that the legend names when the multiplier tag is missing: "(In thousands" or "in millions".
fn legend_unit(body: &str) -> Option<f64> {
    let re = regex::Regex::new(r"(?i)\bin\s+(thousands|millions)\b").unwrap();
    let head: String = body.chars().take(2500).collect();
    let end = head.find("<PERIOD-TYPE>").unwrap_or(head.len());
    re.captures(&head[..end]).map(|c| if c[1].eq_ignore_ascii_case("thousands") { 1e3 } else { 1e6 })
}

/// The schedules of one EX-27 document. A line can hold several columns (restated years, or the groups of a tracking
/// stock): each column is one schedule, in the order of the columns. A new `<PERIOD-TYPE>` or a tag that comes a
/// second time starts new schedules; the article and the multiplier carry over.
pub fn parse_document(body: &str) -> Vec<Ex27> {
    let re = regex::Regex::new(r"(?m)<([A-Z][A-Z0-9&\-]*)>[ \t]*([^\r\n]*)").unwrap();
    let mut out: Vec<Ex27> = Vec::new();
    let mut article = String::new();
    let mut multiplier: (f64, &'static str) = (legend_unit(body).unwrap_or(1.0), if legend_unit(body).is_some() { "legend" } else { "assumed 1" });
    let mut types: Vec<String> = Vec::new();
    let mut ends: Vec<String> = Vec::new();
    let mut cols: Vec<Ex27> = Vec::new();
    for c in re.captures_iter(body) {
        let (tag, value) = (&c[1], c[2].trim());
        let tokens = |v: &str| -> Vec<String> { v.split_whitespace().filter(|t| !t.starts_with('<')).map(str::to_string).collect() };
        match tag {
            "ARTICLE" => {
                out.append(&mut cols);
                article = value.split_whitespace().next().unwrap_or("").to_string();
            }
            "MULTIPLIER" => multiplier = parse_number(value).map(|m| (m, "tag")).unwrap_or(multiplier),
            "PERIOD-TYPE" => {
                out.append(&mut cols);
                types = tokens(value);
            }
            "PERIOD-END" => ends = tokens(value).iter().map(|t| parse_date(t)).collect(),
            "TYPE" | "SEQUENCE" | "DESCRIPTION" | "TEXT" | "PAGE" | "S" | "C" | "TABLE" | "LEGEND" | "FN" | "CURRENCY" | "FISCAL-YEAR-END" | "PERIOD-START" | "EXCHANGE-RATE" | "NAME" | "CIK" | "RESTATED" | "MULTIPLE" | "FLAWED" => {}
            t if t.len() > 1 && t.starts_with('F') && t[1..].chars().all(|ch| ch.is_ascii_digit()) => {}
            _ => {
                let numbers: Vec<f64> = tokens(value).iter().filter_map(|t| parse_number(t)).collect();
                if numbers.is_empty() {
                    continue;
                }
                if cols.first().is_some_and(|s| s.tags.contains_key(tag)) {
                    out.append(&mut cols);
                }
                while cols.len() < numbers.len() {
                    let j = cols.len();
                    cols.push(Ex27 {
                        article: article.clone(),
                        multiplier: multiplier.0,
                        multiplier_basis: multiplier.1,
                        period_type: types.get(j).or(types.first()).cloned().unwrap_or_default(),
                        period_end: ends.get(j).or(ends.first()).cloned().unwrap_or_default(),
                        tags: BTreeMap::new(),
                    });
                }
                for (col, v) in cols.iter_mut().zip(numbers) {
                    col.tags.insert(tag.to_string(), v);
                }
            }
        }
    }
    out.append(&mut cols);
    out
}

/// All schedules of a full submission text.
pub fn parse_filing(text: &str) -> Vec<Ex27> {
    documents(text).into_iter().flat_map(parse_document).collect()
}

impl Ex27 {
    /// A schedule of a full year (`YEAR` or `12-MOS`).
    pub fn is_annual(&self) -> bool {
        matches!(self.period_type.to_uppercase().as_str(), "YEAR" | "12-MOS")
    }

    fn money(&self, tag: &str) -> Option<f64> {
        self.tags.get(tag).map(|v| v * self.multiplier)
    }

    fn sum(&self, tags: &[&str], basis: &str) -> Option<Field> {
        let present: Vec<f64> = tags.iter().filter_map(|t| self.money(t)).collect();
        if present.is_empty() {
            return None;
        }
        Some(Field { value: present.iter().sum(), exact: false, basis: basis.to_string() })
    }

    fn exact(&self, tag: &str) -> Option<Field> {
        self.money(tag).map(|value| Field { value, exact: true, basis: tag.to_string() })
    }

    /// The standard fields. The rules for each article are in the research document.
    pub fn fields(&self) -> Fields {
        let revenue = match self.article.as_str() {
            "5" => self.exact("TOTAL-REVENUES").or_else(|| self.exact("SALES").map(|f| Field { exact: false, basis: "SALES only (no TOTAL-REVENUES)".into(), ..f })),
            "7" => self.sum(&["PREMIUMS", "INVESTMENT-INCOME", "INVESTMENT-GAINS", "OTHER-INCOME"], "sum of PREMIUMS, INVESTMENT-INCOME, INVESTMENT-GAINS, OTHER-INCOME"),
            "9" => self.money("INTEREST-TOTAL").map(|value| Field { value, exact: false, basis: "INTEREST-TOTAL only (no non-interest income)".into() }),
            "BD" => self.exact("TOTAL-REVENUE").or_else(|| {
                self.sum(&["TRADING-REVENUE", "INTEREST-DIVIDENDS", "COMMISSIONS", "INVESTMENT-BANKING-REVENUES", "FEE-REVENUE"], "sum of the five revenue lines of article BD")
            }),
            "UT" => self.exact("GROSS-OPERATING-REVENUE"),
            _ => None,
        };
        let debt_tag = match self.article.as_str() {
            "5" => Some("BONDS"),
            "7" => Some("NOTES-PAYABLE"),
            "9" | "BD" => Some("LONG-TERM"),
            "UT" => Some("LONG-TERM-DEBT-NET"),
            _ => None,
        };
        let net_income = self.exact("NET-INCOME");
        let eps_basic = self.tags.get("EPS-PRIMARY").or_else(|| self.tags.get("EPS-BASIC")).map(|&value| Field { value, exact: true, basis: "EPS-PRIMARY".into() });
        let eps_diluted = self.tags.get("EPS-DILUTED").map(|&value| Field { value, exact: true, basis: "EPS-DILUTED".into() });
        let shares_implied = match (&net_income, &eps_basic) {
            (Some(n), Some(e)) if e.value.abs() > 0.0 && n.value * e.value > 0.0 => {
                Some(Field { value: n.value / e.value, exact: false, basis: "NET-INCOME / EPS-PRIMARY".into() })
            }
            _ => None,
        };
        Fields {
            revenue,
            net_income,
            total_assets: self.exact("TOTAL-ASSETS"),
            debt: debt_tag.and_then(|t| self.exact(t)),
            eps_basic,
            eps_diluted,
            shares_implied,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IBM_1997: &str = include_str!("../tests/fixtures/ex27_ibm_1997_article5.txt");
    const AIG_1994: &str = include_str!("../tests/fixtures/ex27_aig_1994_article7.txt");
    const JPM_1994: &str = include_str!("../tests/fixtures/ex27_jpm_1994_article9.txt");
    const CC_1997: &str = include_str!("../tests/fixtures/ex27_circuitcity_1997_columns.txt");
    const MER_1994: &str = include_str!("../tests/fixtures/ex27_merrill_1994_articleBD.txt");

    #[test]
    fn numbers_and_dates() {
        assert_eq!(parse_number("1,234"), Some(1234.0));
        assert_eq!(parse_number("(2,480)"), Some(-2480.0));
        assert_eq!(parse_number("63,099,943<F1>"), Some(63099943.0));
        assert_eq!(parse_number("-5.25"), Some(-5.25));
        assert_eq!(parse_number("YEAR"), None);
        assert_eq!(parse_date("DEC-31-1997"), "1997-12-31");
        assert_eq!(parse_date("garbage"), "");
    }

    #[test]
    fn article_5_ibm() {
        let s = parse_filing(IBM_1997);
        assert_eq!(s.len(), 1);
        let s = &s[0];
        assert_eq!((s.article.as_str(), s.multiplier, s.period_end.as_str()), ("5", 1_000_000.0, "1997-12-31"));
        assert!(s.is_annual());
        let f = s.fields();
        assert_eq!(f.revenue.as_ref().unwrap().value, 78_508e6);
        assert!(f.revenue.as_ref().unwrap().exact);
        assert_eq!(f.net_income.unwrap().value, 6_093e6);
        assert_eq!(f.total_assets.unwrap().value, 81_490e6);
        // IBM wrote 0 in BONDS although it had long-term debt: the schedule value is 0 (a trap, not a fact).
        assert_eq!(f.debt.unwrap().value, 0.0);
        assert_eq!(f.eps_basic.unwrap().value, 6.18);
        let sh = f.shares_implied.unwrap();
        assert!(!sh.exact && (sh.value - 6093e6 / 6.18).abs() < 1.0);
    }

    #[test]
    fn article_7_insurer_revenue_is_a_sum() {
        let s = &parse_filing(AIG_1994)[0];
        assert_eq!(s.article, "7");
        assert_eq!(s.period_type, "12-MOS");
        let f = s.fields();
        let r = f.revenue.unwrap();
        assert!(!r.exact);
        assert_eq!(r.value, (17_011_152.0 + 3_183_520.0 + 86_853.0 - 68_591.0) * 1000.0);
        assert_eq!(f.net_income.unwrap().value, 2_175_515_000.0);
        assert_eq!(f.debt.unwrap().value, 11_984_159_000.0);
    }

    #[test]
    fn article_9_bank_revenue_is_interest_only() {
        let s = &parse_filing(JPM_1994)[0];
        assert_eq!(s.article, "9");
        let f = s.fields();
        assert!(!f.revenue.as_ref().unwrap().exact);
        assert_eq!(f.revenue.unwrap().value, 9088.0 * s.multiplier);
        assert_eq!(f.debt.unwrap().value, 7991.0 * s.multiplier);
    }

    #[test]
    fn article_bd_broker_dealer() {
        let s = &parse_filing(MER_1994)[0];
        assert_eq!(s.article, "BD");
        let f = s.fields();
        assert_eq!(f.revenue.unwrap().value, (2_334_924.0 + 9_577_561.0 + 2_870_541.0 + 1_239_465.0 + 1_739_452.0) * 1000.0);
        assert_eq!(f.debt.unwrap().value, 14_863_383_000.0);
        // the footnote reference <F1> does not break the number
        assert_eq!(s.tags["INSTRUMENTS-OWNED"], 63_099_943.0);
    }

    #[test]
    fn a_repeated_tag_starts_a_new_column() {
        let text = "<TYPE>EX-27\n<ARTICLE> 5\n<MULTIPLIER> 1,000\n<PERIOD-TYPE> YEAR\n<PERIOD-END> DEC-31-1999\n<TOTAL-ASSETS> 10\n<NET-INCOME> 1\n<PERIOD-TYPE> YEAR\n<PERIOD-END> DEC-31-1998\n<TOTAL-ASSETS> 8\n<NET-INCOME> 2\n</DOCUMENT>";
        let s = parse_filing(text);
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].tags["TOTAL-ASSETS"], 8.0);
        assert_eq!(s[1].multiplier, 1000.0);
        assert_eq!(s[1].period_end, "1998-12-31");
        assert!(documents("no schedule here").is_empty());
    }

    #[test]
    fn columns_of_a_line_are_separate_schedules() {
        // Circuit City 1997: three columns with the same period (consolidated, two stock groups), no unit anywhere.
        let s = parse_filing(CC_1997);
        assert_eq!(s.len(), 3);
        assert!(s.iter().all(|x| x.period_end == "1997-02-28" && x.is_annual()));
        assert_eq!(s[0].tags["TOTAL-ASSETS"], 3_081_173.0);
        assert_eq!(s[2].tags["NET-INCOME"], -266.0);
        // no unit in the tag or in the legend: the value is not usable (a bank of shares of the real scale is in thousands)
        assert_eq!(s[0].multiplier_basis, "assumed 1");
    }

    #[test]
    fn a_missing_multiplier_is_marked() {
        let s = &parse_filing("<TYPE>EX-27\n<ARTICLE> 5\n<TOTAL-ASSETS> 10\n</DOCUMENT>")[0];
        assert_eq!((s.multiplier, s.multiplier_basis), (1.0, "assumed 1"));
        // AIG: no tag, the legend says "(In thousands, except per share amounts)"
        let a = &parse_filing(AIG_1994)[0];
        assert_eq!((a.multiplier, a.multiplier_basis), (1000.0, "legend"));
        assert_eq!(parse_filing(IBM_1997)[0].multiplier_basis, "tag");
    }
}
