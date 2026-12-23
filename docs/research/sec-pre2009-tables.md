# Company data for the fiscal years 2001 to 2008 from the tables of the 10-K (2026-12-23)

Ticket `T-20261130-m3-pre2009-sources`. Follows `sec-pre2009-sample.md`. Head of Fundamental Research.

## 1. The question and the pass rule (written before a number is read)

**Question.** Can a program read the values of 2001 to 2008 from 10-K tables with an error that is small enough for a test of a model or a list of stocks?

**Values.** Revenue, net income, total assets, long-term debt, diluted shares, operating cash flow, capital expenditure. FCF = operating cash flow - capital expenditure.

**Companies.** The 20 of `rust/mapcheck/universe/pre2009_sample.csv`. The rules of the parser can be made on 6 of them only (IBM, Circuit City, Lehman Brothers, Pfizer, Nextel, Washington Mutual).
The other 14 are the test companies: the program runs on them one time after its rules are fixed, and no rule changes after that run.

**Accepted value.** A value is accepted only when two different filings of the company give the same number for the same fiscal year, in the unit of each table (within the rounding of the table). Each other value is left out and counted with its reason.
A value that a later filing gives differently (a restatement) is counted as "changed" and is left out.

**Truth.** (a) XBRL company facts for the fiscal years that they have (2007 to 2009), from the store. (b) The EX-27 values of fiscal year 2000 or before, for the years that the 10-K tables also have.

| Rule, on the 14 test companies | Limit |
|---|---|
| T1 Error: accepted values that differ from the truth by more than 1% | 2% of the compared values at most, and at least 50 compared values |
| T2 Cover: accepted values / (companies x fiscal years 2001 to 2008 in which the company filed a 10-K), for revenue, net income and total assets | 70% or more |
| T3 Cover of FCF | 50% or more |

- T1 fails: the parser is not usable, and the ticket closes with this result.
- T1 passes and T2 or T3 fails: usable for the values that pass, with the number of the missing ones.
- All pass: the page gives the work and the number of SEC requests for the S&P 500 members of 1996 to 2009. The full run is a new decision.

## 2. The result (2026-12-23, one run on the 14 test companies): FAIL

**The parser is not usable. The ticket closes with this result, and the code does not go to `main`.** T1 fails on two counts: the error, and only 41 of the 50 compared values.

| Rule | Limit | 14 test companies (95 company-years) | 6 development companies (42 company-years) |
|---|---|---|---|
| T1 Error | 2% at most, 50 compared values at least | 6 of 41 = 14.6%: **FAIL** | 0 of 31 |
| T2 Cover of revenue, net income, total assets | 70% | 141 of 285 = 49.5%: **FAIL** | 54.8% |
| T3 Cover of FCF | 50% | 26 of 95 = 27.4%: **FAIL** | 52.4% |

| Variable | Accepted | Changed by a later filing | In one filing only | Conflict, no unit or columns | Not found |
|---|---|---|---|---|---|
| Revenue | 36 (37.9%) | 43 | 11 | 0 | 5 |
| Net income | 56 (58.9%) | 22 | 13 | 0 | 4 |
| Total assets | 49 (51.6%) | 25 | 18 | 1 | 2 |
| Long-term debt | 39 (41.1%) | 10 | 10 | 8 | 28 |
| Diluted shares | 26 (27.4%) | 5 | 13 | 13 | 38 |
| Operating cash flow | 43 (45.3%) | 33 | 11 | 6 | 2 |
| Capital expenditure | 30 (31.6%) | 6 | 9 | 6 | 44 |

**The six differences, examined after the run.** This does not change the result.
- Three have a truth that the company changed later: GE revenue 2007 and 2008, and JPMorgan operating cash flow 2008. The parser value is equal to the first XBRL filing (2010-02), and the test used the last one.
- Tweeter debt 2000: 14.0 against 13.638 million US$. It can be a rounded number in the table; not checked.
- AIG debt 1999 (22.9 against 23.6 billion US$) and IndyMac revenue 1999 (150.5 against 167.0 million US$) can have a different definition; not checked.
- Without the three GE and JPMorgan values, the error is 3 of 38 = 7.9%, and the compared values are still less than 50. T2 and T3 do not depend on the truth.

**Why the cover is low.** Two causes: later filings change old years (43 of the 95 revenue values), and the parser does not find the row (capital expenditure 44, diluted shares 38, long-term debt 28).
The first cause is a property of the companies. The rule "the first filing counts" can get these years, but then no second filing confirms the number.

**What this means.** The SEC archive gives no safe history of company data for 2001 to 2008 by this program. A test of a model or a list of stocks starts at the XBRL years (2009).
A second try needs a different way to confirm a number (for example the sums inside one statement) and new test companies, because these 14 are now seen.

**The run.** Code: commit a41fe45b on the branch `claude/f-pre2009-tables-1223` (frozen and pushed before the run). Program SHA-256 38021719a90d24f5f350775e0c0a20f473c4793dbc5ae863d44ddf475d1fe152. Store 385e6c48e. Start 2026-12-23 06:34:07 UTC, exit 0.
Command: `mapcheck pre2009 tables --sample rust/mapcheck/universe/pre2009_sample.csv --set test`. Output: `sec-pre2009-tables-output-2026-12-23.txt`. SEC requests: 186, no refusal.
