# The rest of layer 3 for URA and GLD: pre-registration

Head of Economics, 2026-11-30. Status: frozen (section 7, record R1). No data for these tests was read. This design adds to the frozen design `2026-11-25-fund-drivers-design.md` (records R1 to R5) and does not change it.

## 1. Question

Layer 3 left 88% of the monthly moves of GLD and 75% of the moves of the URA reactor and fuel names (URA-R) not explained. Luc's rule: a page must not stop at "not explained"; it finds the reason that the market gives and tests it. This design fixes three tests before the data is read:

- A. GLD: are the quarterly returns consistent with central-bank buying and with the flows into the fund?
- B. URA-R: are the monthly returns consistent with the driver that the market names most often (power for AI data centers), beyond the market and the chip stocks?
- C. News days: do URA-R and GLD move more on fixed news days than on other days?

The answer is a measurement, not a forecast and not a trade view.

## 2. What the market names (sources, read 2026-11-30)

- Reactor names: "power for AI data centers" is the driver named most often, for the rises and the falls of 2025 and 2026 (for example Wedbush via Investopedia, 2025-05-27; Bloomberg, 2025-10-08, secondary; Stocktwits, 2026-07-17). US policy (the executive orders of 2025-05-23, the DOE reactor pilot program) is named second. No source named interest rates.
- Gold: central-bank buying and flows into gold funds (the GLD page and its limits).

## 3. Data

1. GLD fund flow F: the change of the ounces held by the trust in each quarter, as a percentage of the ounces at the start (from the 10-Q and 10-K that `fa fund attribution GLD` already reads; our own calculation from SEC filings). 12 quarters, 2023-12-31 to 2026-09-30.
2. Central-bank buying CB: the quarterly net purchases of central banks in tonnes (World Gold Council, Gold Demand Trends; source Metals Focus). The WGC terms permit "review and commentary" with limited extracts and a citation, and forbid redistribution. CB enters only if Quality and Risk (risk-compliance) agree that 12 quarterly numbers in a private local file, with a citation and not in the public data store, meet these terms. Without that agreement, test A uses F only, and the page says so.
3. AI-power proxy P: the monthly log return of an equal-weight basket of the two listed US power producers that the market ties most to data-center deals, Constellation Energy (CEG) and Vistra (VST). Nasdaq closes, by the same rules as layer 3. Neither is a holding of URA. The closes are in the data store (CEG and VST are in sp500.txt) to 2026-11-20, so the tests end on that date.
4. Outcomes: the GLD quarterly NAV return (layer 2), and URA-R (layer 3, record R3, the same 36 months).
5. Daily data for C: the daily closes of the 7 URA-R names, SPY and GLD (in the store or the private cache).

## 4. Fixed rules

1. Test A (quarterly, 12 points): GLD NAV return on F and CB (or F only), OLS with an intercept, Newey-West lag 1, degrees of freedom 9 (or 10). Placebo: the circular shifts 2 to 10 (9 shifts) of all drivers together; p = (1 + count R² at or above the true R²) / 10. Words: "consistent with the drivers" only if p is at or below 0.10 (the smallest possible p). No out-of-sample check (too few points). The page also says that the same-quarter flow can follow the price (buyers follow a rise), so the direction is not shown.
2. Test B (monthly, 36 points): URA-R on U, S, C and P (32 degrees of freedom less 1 = 31), Newey-West lag 3. The question is what P adds. Placebo: shift P only, circularly, 6 to 30 months (25 shifts); p = (1 + count of R² gains at or above the true gain) / 26. Out of sample: the expanding window of rule 3.3 of the frozen design, for the model with P and the model without P. Words: "consistent with the AI-power driver beyond the market and chips" only if the gain is at or above the true gain in fewer than 10% of shifts (p < 0.10) AND the out-of-sample R² with P is above the one without P. Else "not shown with this proxy".
3. Test C (daily): the fixed news days below. A window is the first trading day whose close is after the event, and the day after (2 days), because the time of day of some events is not known.
   - URA-R basket: the daily return (start weights of the quarter, record R3) less beta x the SPY return. Beta is estimated on the 250 trading days before 2025-05-23, with no news day in them.
   - GLD: the daily return less beta x the SPY return, the same rule.
   - Measure: the mean absolute abnormal return on the news windows against all other 2-day windows of the same period (2025-05-01 to 2026-10-30). p by a permutation: 10,000 random sets of the same number of 2-day windows, seed 20261130. Words: "larger moves on the news days" only if p < 0.10.
4. The news days (fixed now; each date is checked at a primary source by the auditor before the run; an event with no primary source is dropped before the run, not after):
   - URA-R: 2025-05-23 (executive orders on nuclear power), 2025-05-29 (NRC approval of the NuScale US460 design, Federal Register), 2025-08-12 (DOE reactor pilot selections), 2026-01-09 (Meta nuclear power agreements, including Oklo), 2026-07-06 (first trading day after the missed DOE criticality date of 2026-07-04 for Oklo), 2026-08-06 (Oklo first criticality and results).
   - GLD: the FOMC decision days from 2025-05-01 to 2026-10-30 (federalreserve.gov calendar).
   - Days chosen because a press report names a large move are not used (for example 2026-07-16 and the November 2025 fall), because that choice would select the result.
5. The count of tests is on the page (A, B, C for URA-R, C for GLD: four), next to the words. With four tests at 10%, one false positive is possible.

## 5. What the design does not allow

- No driver, proxy, news day or window is added or changed after a result is seen. A change before the run needs a dated record in section 7.
- One run of record. A result that fails a rule is reported as "not shown", not hidden.
- No series values of WGC or of the IMF on the page; the results only, with the source named.

## 6. Limits (stated on the page)

- 12 quarters for test A: a very weak test; the smallest possible p is 0.10.
- F and the GLD price are in the same quarter: flows can follow the price.
- P is a proxy: two power producers stand for "AI power demand"; they also move with power prices and their own news.
- The news days come from press and official sources found on 2026-11-30, after the moves happened. The rule 4.4 excludes days chosen by their move, but the list can still lean to events that the press reported because the stocks moved.
- Test B: the placebo shifts P alone, so a shifted P loses its link with S and C, and it can add more R² than the true P, which moves with the market and chips. The test is conservative (harder to pass).
- Test C: the comparison pool excludes the news windows; the permutation draws from all 2-day windows of the period. Two days (2026-07-06, 2026-08-06) are close to known moves, but they are scheduled events: each stays only if a primary source shows that the date was announced in advance.
- Test A: a fit of F says only that flows and the price moved together; the direction is not shown.
- A fit is not a cause: "consistent with".

## 7. Size and dated records

Size: about 20 to 25 USD. A Rust agent extends `fa macro fund-drivers` with the three tests and fixed-answer tests (about 10 USD); Technology adds the CEG and VST closes to the private cache and, if permitted, the WGC numbers; one run of record; one page; an auditor; the gate (about 10 to 15 USD).

**Record R1 (2026-11-30, before any data of these tests is read; Head of Quality and Risk, PASS-WITH-NOTES; Head of Staff, size accepted).** (1) WGC central-bank tonnes: twelve quarterly numbers read by hand from Gold Demand Trends (no automatic download), with the citation (World Gold Council, Gold Demand Trends, source Metals Focus, the date read), in a local file outside the repo and outside the public data store; never in a commit, a fixture or a page; the page shows results only, with the source named. (2) CEG and VST: the Nasdaq closes of the data store (to 2026-11-20); no new download. (3) The notes of section 6 on tests A, B and C are part of the design. The design is frozen with this record. Note (2026-11-30): an early draft commit of the page on the branch (e9c514b) had two WGC values; the pull request is squash-merged so main has none.

**Record R2 (2026-11-30, before the run; primary-source check of the news days, rule 4.4).** Confirmed at a primary source: 2025-05-23 (whitehouse.gov, signature date), 2025-05-29 (NRC news release 25-033), 2025-08-12 (energy.gov; it also sets the goal of criticality "by July 4, 2026"), 2026-01-09 (Meta newsroom). 2026-07-06 stays: the DOE goal of 2026-07-04 was announced in advance (energy.gov, 2025-08-12), and the DOE record shows that Oklo reached criticality only on 2026-08-05 (energy.gov, 2026-08-06). 2026-08-06 goes out: the criticality was not announced in advance (Oklo release of 2026-08-06), and the results came on 2026-08-07, a different event. URA-R test C uses 5 news days. GLD: 13 FOMC decision days, 2025-05-07 to 2026-10-28 (federalreserve.gov calendar; the notation vote of 2025-08-22 is not a meeting and is not used).

**Record R3 (2026-11-30, before the run; resolutions in the code review, no data of these tests read).** Test A: the outcome is ln(1 + GLD NAV return); F uses the ounces as the filing reports them (no settlement adjustment); no yearly fits are printed. Test B: P is the mean of the monthly log returns of CEG and VST. Test C: simple daily returns; a 2-day abnormal return is the sum of the two days; the window of 2025-05-23 (a Friday before the Memorial Day holiday) is 05-23 and 05-27; beta is the OLS slope on the 250 trading days before 2025-05-23, without the news days of the tables (FOMC days of 2024 stay in the GLD beta sample); the comparison pool is the non-overlapping 2-day windows that touch no news day; the permutation draws sets of distinct windows from all 2-day windows; a basket member with a missing close drops out for its quarter, with a note. Errors on the WGC file never print a value.

**Record R4 (2026-11-30, the run of record).** `fa macro fund-drivers --rest --cache <fa-data> --wgc <private file>` on code 6e1cba4, data store fa-data 48f0b33. U: IMF PCPS G001.PURAN.USD.M, read 2026-11-30T13:58:35Z, 65650 bytes, 418 months (1992-01 to 2026-10), SHA-256 b40ac431270dd8b10e04ad24962a79cfa3c759ae4e5ec6c90521062776ed37ce. WGC: the private file of record R1 (12 quarters, latest edition of each, checked by hand on 2026-11-30). No news day excluded. The output (results only) is analysis/macro/2026-11-30-fund-rest-run-of-record.txt. This was the only run.
