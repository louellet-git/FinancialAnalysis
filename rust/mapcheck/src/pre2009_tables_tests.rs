//! Tests of the table parser. Each fixture is a few rows cut from a real 10-K of a development company (the source is
//! named at the fixture; cells and columns are removed, numbers are not changed). The answers are fixed by hand.

use super::*;

/// IBM, 10-K for fiscal year 2002 (0001047469-03-008194), balance sheet in exhibit 13: an HTML table with `$` in its
/// own cell and the unit "in million".
const IBM_BALANCE_2002: &str = r##"<P>Consolidated Statement of Financial Position</P>
<TABLE><TR><TH><FONT SIZE=1><I>(dollars in million except per share amounts)<BR> </I></FONT><FONT SIZE=1><B>AT DECEMBER 31:<BR> </B></FONT></TH>
<TH><B>NOTES</B></TH><TH><B>2002</B></TH><TH><B>2001*</B></TH></TR>
<TR><TD><FONT SIZE=1>Long-term debt</FONT></TD><TD>K &amp; L</TD><TD>&nbsp;</TD><TD><B>19,986</B></TD><TD>15,963</TD></TR>
<TR BGCOLOR="#CCEEFF"><TD COLSPAN=2><FONT SIZE=1><B>TOTAL ASSETS</B></FONT></TD><TD>&nbsp;</TD><TD><B>$</B></TD>
<TD ALIGN="RIGHT"><B>96,484</B></TD><TD>&nbsp;</TD><TD>$</TD><TD ALIGN="RIGHT">90,303</TD></TR></TABLE>"##;

/// Circuit City, 10-K for fiscal year 2003 (filed 2003-05-27), exhibit 13: a text table in thousands.
const CC_SELECTED_2003: &str = "Selected Financial Data
(Amounts in thousands except per share data)                2003         2002          2001           2000         1999
- --------------------------------------------------------------------------------------------------------------------------

Net sales and operating revenues.......................  $9,953,530    $9,518,231   $10,329,982   $10,502,992    $9,275,867
Net earnings...........................................  $  106,084    $  218,795   $   160,802   $   197,590    $  142,924
Total assets...........................................  $3,799,117    $4,542,033   $ 3,871,333   $ 3,955,348    $3,445,266
Long-term debt, excluding current installments.........  $   11,254    $   14,064   $    33,080   $   127,984    $  286,865
";

/// Circuit City, the same filing, cash flow statement: parentheses and a label over two lines.
const CC_CASH_2003: &str = "Consolidated Statements Of Cash Flows

                                                                                                Years Ended February 28
(Amounts in thousands)                                                                     2003         2002         2001
- -----------------------------------------------------------------------------------------------------------------------------
                                                                                        -------------------------------------
    NET CASH (USED IN) PROVIDED BY OPERATING ACTIVITIES
      OF CONTINUING OPERATIONS.........................................................    (258,544)     799,699      150,374
                                                                                        -------------------------------------
INVESTING ACTIVITIES:
    Purchases of property and equipment................................................    (150,757)    (172,580)    (274,722)
";

/// Lehman Brothers, 10-K for fiscal year 2003, schedule I: the balance sheet of the parent company only.
const LEHMAN_PARENT_2003: &str = "LEHMAN BROTHERS HOLDINGS INC.
CONDENSED FINANCIAL INFORMATION OF REGISTRANT
Balance Sheet
(Parent Company Only)
(In millions, except for per share data)
November 30,
2003  2002
ASSETS
Total assets  $  70,170  $  62,724
";

/// Circuit City, 10-K for fiscal year 2008: a statement with a percent of sales after each amount.
const CC_PERCENT_2008: &str = "CONSOLIDATED STATEMENTS OF OPERATIONS
(Amounts in thousands)
Years Ended February 29 or 28  2008  %  2007  %  2006  %
NET (LOSS) EARNINGS  $  (319,897  )  (2.7  )  $  (8,281  )  (0.1  )  $  139,746  1.2
";

fn text_of(fixture: &str) -> Vec<Table> {
    tables(&lines_of(fixture))
}

fn get(f: &FilingValues, var: usize, year: i32) -> Option<f64> {
    f.values.get(&(var, year)).map(|v| v.value)
}

#[test]
fn a_statement_in_html_with_millions() {
    let t = text_of(IBM_BALANCE_2002);
    assert_eq!(t.len(), 1);
    assert_eq!((t[0].class, t[0].unit, t[0].consolidated), (Class::Balance, Some(1e6), true));
    let f = filing_values(&t);
    assert_eq!(get(&f, ASSETS, 2002), Some(96_484e6));
    assert_eq!(get(&f, ASSETS, 2001), Some(90_303e6));
    // the note column "K & L" is not a part of the label
    assert_eq!(get(&f, DEBT, 2002), Some(19_986e6));
}

#[test]
fn a_text_table_in_thousands_with_five_years() {
    let f = filing_values(&text_of(CC_SELECTED_2003));
    assert_eq!(get(&f, REVENUE, 2003), Some(9_953_530e3));
    assert_eq!(get(&f, NET_INCOME, 1999), Some(142_924e3));
    assert_eq!(get(&f, ASSETS, 2002), Some(4_542_033e3));
    assert_eq!(get(&f, DEBT, 2001), Some(33_080e3));
}

#[test]
fn parentheses_and_a_label_over_two_lines() {
    let f = filing_values(&text_of(CC_CASH_2003));
    assert_eq!(get(&f, OCF, 2003), Some(-258_544e3));
    assert_eq!(get(&f, OCF, 2002), Some(799_699e3));
    // capex is positive
    assert_eq!(get(&f, CAPEX, 2001), Some(274_722e3));
}

#[test]
fn the_parent_company_table_is_refused() {
    assert!(text_of(LEHMAN_PARENT_2003).is_empty());
}

#[test]
fn percent_columns_are_dropped() {
    let f = filing_values(&text_of(CC_PERCENT_2008));
    assert_eq!(get(&f, NET_INCOME, 2008), Some(-319_897e3));
    assert_eq!(get(&f, NET_INCOME, 2006), Some(139_746e3));
}

fn one(var: usize, year: i32, value: f64, step: f64) -> FilingValues {
    let mut f = FilingValues::default();
    f.values.insert((var, year), Value1 { value, step });
    f
}

#[test]
fn two_filings_must_agree_and_a_restated_value_is_left_out() {
    // IBM net income 2001: 7,723 in the 10-K for 2002 and 2003, restated to 6,484 in the 10-K for 2005.
    let a = one(NET_INCOME, 2001, 7_723e6, 1e6);
    let b = one(NET_INCOME, 2001, 7_723e6, 1e6);
    let c = one(NET_INCOME, 2001, 6_484e6, 1e6);
    assert_eq!(decide(&[a, b], NET_INCOME, 2001), (Reason::Accepted, Some(7_723e6)));
    let a = one(NET_INCOME, 2001, 7_723e6, 1e6);
    assert_eq!(decide(std::slice::from_ref(&a), NET_INCOME, 2001), (Reason::OneFiling, None));
    assert_eq!(decide(&[a, c], NET_INCOME, 2001), (Reason::Changed, None));
    assert_eq!(decide(&[], NET_INCOME, 2001), (Reason::NotFound, None));
}

#[test]
fn the_rounding_of_each_table_counts() {
    // thousands against millions: 9,953,530 thousand is 9,954 million within the rounding
    let k = Value1 { value: 9_953_530e3, step: 1e3 };
    assert!(same(k, Value1 { value: 9_954e6, step: 1e6 }));
    assert!(!same(k, Value1 { value: 9_955e6, step: 1e6 }));
    // the finer number is the accepted one
    let r = decide(&[one(REVENUE, 2003, 9_954e6, 1e6), one(REVENUE, 2003, 9_953_530e3, 1e3)], REVENUE, 2003);
    assert_eq!(r, (Reason::Accepted, Some(9_953_530e3)));
}

#[test]
fn year_headers() {
    assert_eq!(header_years("(Dollars in millions)  2003  2002  2001"), Some(vec![2003, 2002, 2001]));
    assert_eq!(header_years("February 29, 2004   February 28, 2003"), Some(vec![2004, 2003]));
    assert_eq!(header_years("Years Ended February 29 or 28  2008  %  2007  %  2006  %"), Some(vec![2008, 2007, 2006]));
    assert_eq!(header_years("Revenue rose in 2003 as compared with the year 2002."), None);
    assert_eq!(header_years("2003  2001"), None);
}

#[test]
fn filings_of_a_company() {
    let row = |form: &str, filed: &str, report: &str| FilingRow { accession: filed.into(), form: form.into(), filing_date: filed.into(), report_date: report.into(), primary_document: String::new() };
    let rows = vec![row("10-K", "2004-05-13", "2004-02-29"), row("10-K/A", "2004-08-01", "2004-02-29"), row("10-K405", "2002-03-01", ""), row("10-K", "2006-03-01", "2006-01-01")];
    let a = annual_by_year(&rows);
    // an amendment is no new source; an end in the first week of January belongs to the year before
    assert_eq!(a.keys().copied().collect::<Vec<_>>(), [2001, 2004, 2005]);
    assert_eq!(a[&2004].filing_date, "2004-05-13");
    let have: BTreeSet<i32> = (1999..=2001).collect();
    assert_eq!(table_years(&have), BTreeSet::from([2001]));
    let all: BTreeSet<i32> = (1999..=2010).collect();
    assert_eq!(table_years(&all), BTreeSet::from([2002, 2003, 2005, 2006, 2008, 2009]));
}

#[test]
fn the_atom_list_of_edgar() {
    let atom = "<feed><entry><content><accession-number>0000019617-04-000001</accession-number><filing-date>2004-02-27</filing-date><filing-type>10-K</filing-type></content></entry></feed>";
    let rows = parse_atom(atom);
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].form.as_str(), rows[0].filing_date.as_str()), ("10-K", "2004-02-27"));
}

#[test]
fn only_the_report_and_its_exhibits_are_kept() {
    let text = "<DOCUMENT>\n<TYPE>10-K\nbody\n</DOCUMENT>\n<DOCUMENT>\n<TYPE>GRAPHIC\npixels\n</DOCUMENT>\n<DOCUMENT>\n<TYPE>EX-13\nannual\n</DOCUMENT>\n";
    let kept = reduce(text);
    assert!(kept.contains("annual") && kept.contains("body") && !kept.contains("pixels"));
    assert_eq!(decode(b"a \x97 b"), "a \u{2014} b");
}
