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
