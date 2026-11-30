# Company data before 2009 from the free SEC archive: one small sample (2026-11-30)

Ticket: `T-20261130-m3-pre2009-sources`. Purpose: find out, with one small sample, how far back a program can read
company numbers from the free SEC EDGAR archive, how good the numbers are, and what the full set costs.
No agent read a filing to make a number. All numbers below come from the Rust program `mapcheck pre2009 ...`
(`rust/mapcheck/src/pre2009.rs`, `rust/mapcheck/src/ex27.rs`). The raw files are in a scratch folder, not in the repo and not
in the data store.

## Short result

| Period | Source | What the program reads today | Verdict |
|---|---|---|---|
| Fiscal years 1994 to 2000 | EX-27 financial data schedule in the 10-K | Net income, total assets, revenue, long-term debt, EPS. Shares only as an approximation. No cash flow, so no free cash flow. | Usable for part of the values. A check against the next 10-K keeps only the values that agree. |
| Fiscal years 2001 to 2006 | Tables of the 10-K | Nothing yet. | A table parser is possible, but the quality is only usable with cross-checks. About 1 to 2 weeks of work. See part 3. |
| Fiscal years 2007 and 2008 | XBRL comparatives (company facts) | Only large filers that existed in 2009 or later. About 10 percent of the store reaches 2007, about 25 percent reaches 2008. | Partial. Balance sheet items start one year later than the income items. |
| 2009 and later | XBRL company facts | Everything that the mapper reads. | Already in the store. |

Two findings change the plan:

1. **The store has a survivor bias.** The store holds company facts only for tickers that exist today. The SEC has
   no XBRL file for 9 of the 13 sample companies that were removed or failed (HTTP 404). The other 4 files start in
   2009 or later and are not the old company (a shell after bankruptcy, a bank bought by another bank). For these
   companies, only the EX-27 and the 10-K tables give any history. Any back test with only the XBRL data drops
   each company that failed before 2009. This is the reason for the sample to include failed companies.
2. **There is a gap of about 6 years (fiscal years 2001 to 2006)** that only a 10-K table parser can close.

## Method

1. **Sample.** 20 companies (`rust/mapcheck/universe/pre2009_sample.csv`): 7 members of the S&P 500 on 2004-04-02 that are
   still listed; 9 members of that list that were removed later (acquired, failed or delisted); 4 companies that were
   never in the S&P 500 and failed or were delisted. The list of 2004-04-02 is `fa members on 2004-04-02`
   (495 names; the file of `fja05680/sp500`, commit `a2430f2a`). The sample is a convenience sample, not a random
   one: I chose well known names with different statement types (bank, thrift, two broker-dealers, two insurers,
   retailers, telecom, software, pharma, energy, food distribution). It is too small for a rate with a small error:
   read each share as "about", not as a measure.
2. **Never members.** I took names that I know failed between 2003 and 2010 (IndyMac Bancorp, Movie Gallery,
   Fleming Companies, Tweeter Home Entertainment). I checked two things by program: the name does not appear in the member
   file (1996 to 2026; the old tickers FLM, IMB and MOVI are not in it; TWTR in the file is Twitter, not Tweeter), and the
   SEC filing list of the company has 10-K filings in the 1990s and stops. I did not take them from the SEC lists of
   Form 25 or Form 15 filers. A systematic choice needs the quarterly index of those forms (the same `form.gz` files as
   below). That is an open point.
3. **CIK.** Each CIK is from the EDGAR company search (`mapcheck pre2009 find NAME`, which gave IndyMac, Movie Gallery,
   Fleming, Tweeter and Bear Stearns) or a CIK that I know. The program then read the name in the SEC filing
   list. One CIK was wrong (777917 is Pruco Life Insurance, not Bear Stearns; the right one is 777001). I removed that
   row before any filing was read. The file of the sample has the mapping and its source.
4. **Part 1 (XBRL).** For each company of the store (`/home/user/fa-data`, 2,484 companies with a company facts file) the
   program maps the annual periods with the normal mapper (`mapper::map_company`, 80 periods) and takes the earliest
   fiscal year end with a value, for 7 groups of variables (revenue, net income, total assets, debt, shares,
   operating cash flow, capex). No request.
5. **Part 2 (EX-27).** For each sample company the program reads the filing list (the SEC `submissions` JSON and its older
   pages), selects the forms 10-K and 10-K405 filed 1993-01-01 to 2002-12-31, and gets the full submission text of
   each (one request each). `ex27.rs` cuts the `EX-27` documents and reads the tags. The next 10-K filing (at least
   200 days later) is the check source.
6. **Check of a value.** A value is "confirmed" when a table row of the next 10-K with the right label (net income, total
   assets, revenue, long-term debt) holds the same number, in the unit of that table ("in thousands", "in millions"),
   within the rounding of the table and of the multiplier of the schedule. A different scale does not count: this
   finds a wrong multiplier. A value that is not found, a zero (it cannot be checked), a value with no label to
   find, and a value with no unit are **left out** of the usable count. I do not guess them.
7. **Part 3.** For 3 companies (IBM, Circuit City, Lehman Brothers), 2 filings each (filed 2004 and 2008): the full text of
   the 10-K, and a probe that prints the table rows that hold the main items. I read the probe output. I did not read the
   filings.

## The sample

The columns "EX-27" give the fiscal years with a schedule, the article type and the number of confirmed values (rev =
revenue, NI = net income, debt = long-term debt, sh = shares from net income / EPS, within 5 percent of a number on a
"shares" row). XBRL gives the earliest fiscal year end of the mapped values (r = revenue, a = total assets). 10-K
is the number of 10-K and 10-K405 files of 1993 to 2002 that the program saved.

| Company | CIK | Kind | 10-K files | EX-27 years (article) | Confirmed values of EX-27 | XBRL reach |
|---|---|---|---|---|---|---|
| International Business Machines | 0000051143 | survivor | 9 | 1994-1999 (5) | rev 6, NI 6, debt 0, sh 5 | r 2007, a 2008 |
| JPMorgan Chase (old Chase Manhattan) | 0000019617 | survivor | 9 | 1994-1999 (9) | rev 2 (bank: interest income), NI 5, debt 4, sh 4 | r 2007, a 2008 |
| American International Group | 0000005272 | survivor | 9 | 1994-1999 (7) | rev 0 (sum, no label), NI 5, debt 0, sh 6 | r 2007, a 2008 |
| General Electric | 0000040545 | survivor | 9 | 1994-1999 (5) | rev 0, NI 6, debt 6, sh 6 | r 2007, a 2008 |
| Exxon Mobil | 0000034088 | survivor | 9 | 1994-1999 (5) | rev 6, NI 6, debt 5, sh 4 | r 2009 (new CIK 2115436), a 2008 |
| Microsoft | 0000789019 | survivor | 9 | 1994-2000 (5) | rev 3, NI 4, debt 0, sh 3; 3 schedules with no unit | r 2008, a 2009 |
| Pfizer | 0000078003 | survivor | 9 | 1994-1999 (5) | rev 2, NI 3, debt 2, sh 1; 2 with no unit | r 2007, a 2008 |
| Lehman Brothers Holdings | 0000806085 | removed | 8 | 1995-1999 (BD) | rev 0 (sum, no label), NI 5, debt 5, sh 1 | no XBRL file |
| Bear Stearns | 0000777001 | removed | 7 | 1995-1999 (BD) | rev 0, NI 5, debt 5, sh 5 | no XBRL file |
| Washington Mutual | 0000933136 | removed | 6 | 1996-1999 (9) | rev 2, NI 2, debt 0, sh 2; 2 with no unit | file of the later shell WMIH, from 2011 |
| Merrill Lynch | 0000065100 | removed | 10 | 1994-1998 (BD) | rev 0, NI 3, debt 3, sh 4; 1 with no unit | file of the bank unit, from 2009 |
| Ambac Financial | 0000874501 | removed | 6 | 1996-1999 (7) | rev 0, NI 4, debt 0, sh 4 | from 2010 |
| Circuit City Stores | 0000104599 | removed | 9 | 1995-2000 (5) | rev 4, NI 5, debt 5, sh 2; 1 with no unit | no XBRL file |
| PeopleSoft | 0000875570 | removed | 6 | 1996-1999 (5) | rev 3, NI 3, debt 0, sh 2; 1 with no unit | no XBRL file |
| Nextel Communications | 0000824169 | removed | 6 | 1996-1999 (5) | rev 3, NI 4, debt 4, sh 4 | no XBRL file |
| Wyeth | 0000005187 | removed | 9 | 1994-1999 (5) | rev 5, NI 6, debt 5, sh 4 | file exists, no mapped value |
| IndyMac Bancorp | 0000773468 | never | 9 | 1994-1999 (5) | rev 1, NI 6, debt 0, sh 6 | no XBRL file |
| Movie Gallery | 0000925178 | never | 6 | 1997-2000 (5) | rev 0, NI 4, debt 0, sh 4 | no XBRL file |
| Fleming Companies | 0000352949 | never | 8 | 1994-1999 (5) | rev 3, NI 5, debt 5, sh 5 | no XBRL file |
| Tweeter Home Entertainment | 0001060390 | never | 5 | 1998-2000 (5) | rev 1, NI 1, debt 0, sh 2; 1 with no unit | no XBRL file |

Notes on the table. The "5" in brackets is article 5 (commercial company), 7 insurer, 9 bank, BD broker-dealer. Many
"debt 0" cells have a different cause: the schedule value is zero (IBM wrote 0 in BONDS for each year, although it had debt;
see the traps), or the label did not match. The EX-27 files end with the 10-K of fiscal year 2000 for a few companies: the
SEC removed the duty in 2001.

## Part 1: XBRL comparatives (store, no request)

Count of the 2,484 companies of the store whose earliest fiscal year with a value is not later than the year:

| Group | 2005 or earlier | 2006 | 2007 | 2008 | 2009 | 2010 | no value |
|---|---|---|---|---|---|---|---|
| revenue | 0 | 0 | 245 | 634 | 1,068 | 1,192 | 231 |
| net income | 6 | 7 | 260 | 672 | 1,111 | 1,231 | 141 |
| total assets | 0 | 0 | 6 | 260 | 703 | 1,158 | 141 |
| debt | 0 | 0 | 5 | 202 | 494 | 799 | 455 |
| shares | 0 | 0 | 247 | 646 | 1,049 | 1,194 | 178 |
| operating cash flow | 0 | 0 | 255 | 665 | 1,109 | 1,232 | 147 |
| capex | 0 | 0 | 226 | 602 | 1,020 | 1,144 | 295 |
| all 7 groups | 0 | 0 | 3 | 174 | 443 | 723 | 644 |

(The columns count companies up to the year; "2007" means the earliest value is a fiscal year that ends in 2007 or
earlier.) Reading: the income statement and cash flow reach fiscal year 2007 for about 10 percent of the store, because
the 10-K for fiscal year 2009 has two comparative years of the income and cash flow statements and one of the balance sheet.
The balance sheet items (assets, debt) reach 2008 for about 10 percent and 2009 for 28 percent. Only 3 companies have all
7 groups for 2007. The 7 sample survivors in the store: revenue, net income, shares, operating cash flow reach 2007 for
6 of 7 (Microsoft: 2008, because of its June year end); total assets 2008 for 6 of 7. The file of Exxon Mobil is under
the new holding company (CIK 2115436); its revenue starts in 2009 in the mapper while its net income starts in 2007: a
mapping gap to look at. The store is not a list of all XBRL filers: it holds only tickers that exist now.

Companies of the sample that are not in the store (13): I asked the SEC for the company facts file of each (13 requests):
9 gave HTTP 404 (Lehman, Bear Stearns, Circuit City, PeopleSoft, Nextel, IndyMac, Movie Gallery, Fleming, Tweeter);
Washington Mutual (the file is the later shell WMIH; first fiscal year 2011), Merrill Lynch (the file is the bank unit of
Bank of America; first value 2009), Ambac (first value 2010) and Wyeth (a file with no mapped value) have a file that is
not usable for 2007 or 2008. Share of the 13 with usable XBRL history before 2009: **0**.

## Part 2: EX-27 schedules (1994 to 2000)

What the program reads. An EX-27 document is a list of tags (`<TOTAL-ASSETS> 81,490`) with a `<MULTIPLIER>`. The
rules, with the tests in `rust/mapcheck/src/ex27.rs`:

| Article | Revenue | Debt | Net income, total assets, EPS |
|---|---|---|---|
| 5 commercial | `TOTAL-REVENUES` (exact), else `SALES` (labelled as sales only) | `BONDS` | `NET-INCOME`, `TOTAL-ASSETS`, `EPS-PRIMARY` |
| 7 insurer | sum of `PREMIUMS`, `INVESTMENT-INCOME`, `INVESTMENT-GAINS`, `OTHER-INCOME` (approximation) | `NOTES-PAYABLE` | same |
| 9 bank | `INTEREST-TOTAL` only: no non-interest income (approximation) | `LONG-TERM` | same |
| BD broker-dealer | `TOTAL-REVENUE`, else the sum of 5 revenue lines (approximation) | `LONG-TERM` | same |
| UT utility | `GROSS-OPERATING-REVENUE` | `LONG-TERM-DEBT-NET` | same |

Shares: no schedule has a share count. The program gives net income / EPS and labels it an approximation. **Free
cash flow: the schedule has no cash flow line, so the program gives none. FCF coverage from EX-27 is 0.** Capex and
operating cash flow exist only in the text of the 10-K.

Two features of the format that the program handles: a line can hold several columns (restated years, or the groups of
a tracking stock such as Circuit City and CarMax; the first column is the consolidated one), and the unit can be missing
from the `<MULTIPLIER>` tag (AIG 1994 names it only in the legend; Circuit City 1997 not at all).

Result for the 104 annual schedules of the sample (fiscal year = year of the period end). Counts of values that the next 10-K
confirms, with a known multiplier. "of" gives the number of schedules (companies that have an EX-27 for that year, of 20).

| Fiscal year | Schedules | Revenue (exact) | Revenue (approx.) | Net income | Total assets | Debt (not zero) | Shares (approx.) | FCF |
|---|---|---|---|---|---|---|---|---|
| 1994 | 11 | 4 | 1 | 11 | 10 | 7 | 10 | 0 |
| 1995 | 13 | 5 | 0 | 10 | 10 | 7 | 9 | 0 |
| 1996 | 18 | 8 | 0 | 15 | 14 | 10 | 11 | 0 |
| 1997 | 19 | 6 | 0 | 15 | 12 | 8 | 14 | 0 |
| 1998 | 20 | 9 | 2 | 19 | 16 | 9 | 14 | 0 |
| 1999 | 19 | 3 | 1 | 15 | 13 | 7 | 13 | 0 |
| 2000 | 4 | 2 | 0 | 3 | 4 | 1 | 3 | 0 |
| Total | 104 | 37 | 4 | 88 | 79 | 49 | 74 | 0 |

"Revenue (approx.)" is only the bank interest income that matched a "total interest income" row. The sums of the
insurers and broker-dealers cannot be checked (no row holds the same sum): they are left out (25 schedules).
So, by fiscal year 1998 (the best year), of 20 companies: net income 19, total assets 16, revenue 9 to 11, debt 9, shares 14
(approximation), FCF 0.

Share of the 104 schedules with a usable value: net income 85 percent, total assets 76 percent, shares (approximation) 71
percent, debt 47 percent, revenue 36 percent (exact) and 39 percent with the approximations, FCF 0 percent.
By kind (never a member 18 schedules, removed 43, survivor 43): net income 89 / 86 / 81 percent. The three groups do not
differ in a way that this small sample can show.

### The overlap check

The only overlap that exists is a value of year t in the EX-27 of the 10-K of year t, and the same value in the table of the 10-K
of year t+1 (the prior-year column or the selected financial data). **XBRL against EX-27 has no overlap**: the last EX-27
is fiscal year 2000 and the first XBRL value is fiscal year 2007. For the same reason the XBRL data cannot check the
2001 to 2006 values.

| Field | Confirmed | Not found | Cannot be checked |
|---|---|---|---|
| Net income | 90 | 14 | 0 |
| Total assets | 79 | 25 | 0 |
| Revenue | 41 | 38 | 25 (no row for a sum of lines) |
| Long-term debt | 49 | 31 | 24 (value zero) |
| Shares, net income / EPS, within 5 percent | 79 | 21 | 4 (no EPS) |

Where the number is confirmed, the error is 0 within the rounding of the table (up to 0.5 of the table unit). I did not compute a
error for a value that was not found: I do not know which number of the next 10-K to compare with (a restated value,
another row, or a parse failure). The causes that I found by hand, each one a trap in `docs/HIDDEN-ASSUMPTIONS.md`:

- **A wrong or missing multiplier.** 11 of 104 schedules have no unit at all (Microsoft and Pfizer write 8,671 and 10,021 where
  the values are in millions). AIG 1995 writes `<MULTIPLIER> 1` and values in thousands: the scale check finds it (the same
  digits stand in a table "in thousands"), and the value is left out.
- **The schedule revenue is not the reported revenue.** General Electric reports `TOTAL-REVENUES` 53,404 (millions) for 1997: the
  sales of goods and services of GE without GECS. The 10-K total revenues are 90,840. Revenue "not found" for GE in all 6 years.
- **Restated values.** JPMorgan 1995 and Pfizer 1999 net income do not appear in the next 10-K: both companies restated
  after a merger accounted as a pooling of interests (Chase and Chemical; Pfizer and Warner-Lambert).
- **A zero is not a fact.** IBM writes 0 in `BONDS` for all 6 years, although it had long-term debt of billions of dollars.
  A zero cannot be checked. It stays out of the usable count.

Usable count of a company-year = the value is in the schedule, the unit is known, and the next 10-K confirms it. Without
the check the same sample would count 104 values for each field. The check removes 15 percent (net income) to 64 percent (exact revenue) of them.

## Part 3: 2001 to 2008 (no EX-27, no XBRL)

I saved the 10-K of 3 companies in 2004 and 2008 and ran the probe (`mapcheck pre2009 probe --file F`) that prints the
rows with the labels of the main items.

| Filing | Form of the tables | Where the statements are | The probe finds |
|---|---|---|---|
| IBM, filed 2004-03 | HTML | EX-13 (annual report), not in the main document | revenue 89,131; net income; total assets 104,457; debt 16,986; operating cash flow; capex (4,393) |
| IBM, filed 2008-02 | HTML (Word export, a label can run over 2 lines, `$` in its own cell) | EX-13 | revenue 98,786; net income 10,418; total assets 120,431; debt 23,039; capex (4,630); OCF 16,094 |
| Circuit City, filed 2004-05 | text, dots between label and number, no tags | EX-13 | all items except net income (the right row has a different label) and operating cash flow (the label is on 2 lines) |
| Circuit City, filed 2008-04 | HTML | main document | revenue 11,744; total assets 3,746; debt 57; capex 325; net income and cash flow rows not found by the first rule |
| Lehman, filed 2004-02 | HTML | EX-13.01 | the items are found, but the first row is not always the right one: the same label stands in condensed tables of the parent and the guarantors |
| Lehman, filed 2008-01 | HTML | main document | same: total assets 691,063 (right), operating cash flow (45,595) (right, but a broker's cash flow is not a free cash flow) |

Check against XBRL, the only overlap for the later years: IBM fiscal year 2007. The values that the probe took from the
10-K filed 2008 are revenue 98,786, net income 10,418, capex 4,630, operating cash flow 16,094. The XBRL company
facts (from the 10-K of fiscal year 2009) hold the same four numbers. The XBRL data has no balance sheet for 2007
(the first total assets value is 2008). The 10-K table gives 120,431. So a parser adds values, and it agrees with the
XBRL on the four it can be checked against. This is one company and one year.

What a real parser must do (the work):

1. Find the **right document** in the submission text: main document or EX-13 (4 of the 6 filings put the statements mostly in
   EX-13). About 100 lines.
2. Read a **text table** (dots, columns by spaces, wrapped labels) and an **HTML table** (cells in `<td>`, `$` and `)` in
   their own cells, labels over 2 lines, `&#151;` for a dash, Word and FrontPage exports). About 400 lines and a test
   fixture for each style.
3. Find the **statement** (income, balance sheet, cash flow) and its **columns** (which column is the current year; the order
   changes) and the **unit** ("in millions" near the table). About 300 lines.
4. A **label dictionary** for each item. The labels vary a lot ("Net sales", "Total revenues", "Revenues", "Sales and other
   operating revenues"; "Net earnings"; "Purchases of property and equipment", "Payments for plant, rental machines and
   other property", "Capital expenditures"). Banks and broker-dealers have other statements (no revenue line; interest income
   and non-interest income; no capex line that means anything). About 300 lines, and it needs a second pass after the first full run.
5. **Cross-checks that decide whether a value is kept**: assets = liabilities + equity; net income of the income statement =
   first line of the cash flow; the prior-year column of the filing of year t+1 = the value of year t (the check of this
   document, also for restatements); the unit equals the unit of the neighbour values. A value that fails is left out.
   About 300 lines.

Estimate: **about 1,500 lines of Rust, 8 to 10 fixture files, 1 to 2 weeks** for a first version with a measured
error. It runs offline on saved files.

Likely quality, said plainly:

- **Usable with checks** for a commercial company: revenue, net income, total assets and operating cash flow. My guess
  is that 70 to 85 percent of the company-years pass all cross-checks; the rest are left out. This is a guess from 6
  filings and from the EX-27 experience (88 of 104 net income values confirmed). It must be measured on a sample of 100
  filings before anybody uses it.
- **Weaker**: long-term debt (labels differ: notes, debentures, "long-term obligations"), shares (weighted average, basic or
  diluted, in thousands or in shares), capex (net of sales, several rows), so FCF = operating cash flow - capex
  reaches maybe 50 to 65 percent.
- **Not usable as a free cash flow**: banks, insurers and broker-dealers. Their operating cash flow is a trading result.
  For them the values are net income, total assets, equity and the interest income, and a different valuation model.
- A usable quality for **fiscal years 2001 and 2002 is unlikely to be better than the rest**: the tables are in the same
  forms, but many companies restated for pooling and for the SEC rules after 2002 (Enron era). The value of year t in the
  filing of year t+1 is the value to use when they differ, and a later restated value is not what an investor saw
  then. The program must keep the filing date of each value.
- **2007 and 2008** are partly covered by XBRL. They are the cheapest years for the parser to check.

## Requests and time of the sample

All requests went through the paced SEC client (`Client::sec`, a pause of 0.25 s between two requests; the SEC limit is 10
requests a second; the declared User-Agent comes from `sec_contact.toml`). No request was refused. There was no HTTP 403 or
429. The 9 answers HTTP 404 are the companies without a company facts file.

| Request | Count | Size | Time (sum of the requests) |
|---|---|---|---|
| Filing lists (submissions JSON, with older pages) | 122 | 39.9 MB | 45 s |
| Full 10-K text (1993 to 2002: 158, part 3: 6) | 164 | 131.4 MB | 55 s |
| Company facts of the 13 companies not in the store | 13 | 6.7 MB | 2.5 s |
| Company search (CIK) | 6 | 0.1 MB | 17 s |
| Total of `mapcheck pre2009` | 305 | 178 MB | 120 s |

Also: 1 request for the member list (`fa members get`, raw.githubusercontent.com), 2 pages of the SEC (the access
rules, read for the terms), 1 request for the index of one quarter (the test below). Total: 309 requests. One of the 305 was
a mistake (the wrong CIK of Bear Stearns). The filing list is cheap for most companies (1 to 5 requests), but
JPMorgan has 26,603 recent filings and 72 older pages: **73 of the 122 list requests belong to one company** (the
banks file many structured note supplements).

## The full set

**Set.** The union of all names in the member file from 2004-04-02 to the last row: 991 tickers (about 950 to 990
companies; a company with a new ticker counts twice). Since 1996 the file has 1,209 names. The set must include the
removed companies, or the back test has a survivor bias.

**Better list of filings: the quarterly index.** `https://www.sec.gov/Archives/edgar/full-index/YYYY/QTRn/form.gz` has
all filings of the quarter, with the form, the CIK and the file name. I tested one (2001 quarter 1: 1 request, 2.2 MB, 5,199 rows
with form 10-K*). 64 quarters (1993 to 2008) give each 10-K of each company in 64 requests and about 140 MB,
instead of about 3,500 requests for the filing lists (1 to 5 each, with a few outliers such as JPMorgan). The index has the CIK but not the
ticker: the CIK of each company of the set must be found first (the SEC ticker list has only current names; an old name needs the
company search, about 1 request for each of the removed companies, about 300 to 400).

**Fetch.**

| Part | Requests | Size | Time at 0.25 s pause |
|---|---|---|---|
| Quarterly indexes 1993 to 2008 | 64 | 140 MB | 2 minutes |
| Company search for the removed companies (CIK) | about 400 | 8 MB | 5 minutes |
| 10-K of fiscal years 1994 to 2000 (7 per company, 0.5 MB average in the sample) | about 7,000 | 3.5 GB | 70 to 90 minutes |
| 10-K of fiscal years 2001 to 2008 (8 per company; 1 to 7 MB in the sample, 3 MB average) | about 8,000 | 24 GB | 3 to 4 hours |
| Same, only main document and EX-13 (2 or 3 requests for each filing: the folder index and the documents) | about 20,000 | 12 to 16 GB | 7 to 9 hours |

The time uses the sample rate (about 0.35 s of transfer for a 0.5 MB file, 1 to 3 s for a large one) and the pause. The size
is the amount of data that passes the program. The program should keep only what it reads: the EX-27 rows (a few KB for
each company) and the extracted statement rows, with the record of the source address and the date, and not the filing
text. The store then grows by tens of MB, not by GB. A company-year of text is read once and stays in the scratch
folder for a re-run only if disk space allows.

Rules for the run, from the SEC page that I read: a declared User-Agent (done), no more than 10 requests a second (the run
uses at most 4), "download only what you need", and "the SEC does not allow botnets or automated tools to crawl the site":
the run needs a known list of files from the index, not a crawl, and must run in several sessions with a stop at
the first 403 or 429 (the code of `Fetcher` does this: a block stops the run, there is no retry). The first run is
a job for the Head of Technology (the store is written by this role only).

Order that keeps the cost low: (1) the 7,000 EX-27 era filings and `ex27.rs` (the format is stable and the parser exists);
(2) the part 3 parser on 100 filings of 2001 to 2008, which measures the quality; (3) only then the 8,000 filings of 2001 to 2008.
Only (1) is cheap enough to start with the sample result alone.

## Open points

1. Choose the never-member failed companies by program from the quarterly index of Form 25 and Form 15 (the sample has 4 by hand).
2. The EX-27 revenue of a sum (insurers, broker-dealers) and of GE cannot be confirmed. A rule that the revenue of an
   EX-27 needs a label match could be replaced by the 10-K table parser later.
3. The XBRL mapper gives no revenue for ExxonMobil before 2009. Look at it with the mapping owner.
4. `fa sync` does not know these data sets. If the owner wants them, add the data set names `ex27` and `statements_pre2009`
   to `rust/src/sync/` after the full run is planned.
5. The check "the next 10-K has the same number" cannot separate a restatement from a parse failure. The parser of part 3
   needs the prior-year column for this.

## Files

- `rust/mapcheck/src/ex27.rs`: the EX-27 parser (8 tests, fixtures in `rust/mapcheck/tests/fixtures/ex27_*.txt`, each one cut to the EX-27 document of a real filing).
- `rust/mapcheck/src/pre2009.rs`: the sample tools (`find`, `list`, `fetch`, `companyfacts`, `main`, `ex27`, `xbrl`, `probe`; 7 tests).
- `rust/mapcheck/universe/pre2009_sample.csv`: the sample, with the CIK and the kind of each company.
- Scratch folder of the run (not in git): `/tmp/claude-0/-home-user/93b82429-52bd-5ac2-b515-0ec814ae8eea/scratchpad/m3-sample/` (raw filings, `requests.log`, `ex27_table.csv`, `xbrl_earliest.csv`).

## Decision on the order (Head of Staff, 2026-11-30, after this sample)

1. No full EX-27 run now. It gives no cash flow lines and an exact revenue for 36 to 40% only, so it cannot feed the
   DCF model. The simple signals of that period are tested without survivor bias on the French files. The parser and
   this page stay; the run is parked.
2. First, prices of the live companies back to 2009 or earlier (approved sources; Tiingo after its test), so that M2
   gets test years from about 2013.
3. Then the gone filers of 2009 and later in the compact form, the removed S&P 500 names first.
4. The 2001-2008 parser is a bounded step with a go or no-go: about 100 filings, banks and insurers apart; test first
   if every second or third 10-K covers the years (3 years of income and cash flow, 2 of balance sheet), with the
   restated values labelled and compared with the own-year filing on a sample.
