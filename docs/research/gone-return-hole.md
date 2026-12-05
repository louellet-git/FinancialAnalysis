# The return hole: companies that leave after their last 10-K

Ticket: `T-20261202-gone-return-hole`. Date of the measurement: 2026-12-02. This page measures counts. It uses no price, no signal
and no model run. It extends `docs/research/pit-universe-coverage.md` (M1).

Exit classes corrected on 2026-12-02 after the check of Quality and Risk (window anchored on the last 10-K); shares unchanged.
Before the correction, a late filing (S-8 POS, Form 25 of the buyer, a revocation years later) moved the anchor of the 8-K 2.01 and
1.03 window, and some mergers and failures were shown as Form 25 or revoked. Tables 1 and 2 (the shares) did not change.

## Question

The M2 test (version 6) uses the float on the 10-K cover as a price proxy. The float date t is the end of the second fiscal
quarter of the 10-K (period of report minus 6 months). A company that leaves after its last 10-K has no float at t + 1 year
or t + 3 years. Its last return (from its last float date to its exit) is then not observed. How many company-years is that,
why did the company leave, and what does a filing give for the last price?

## Method

1. **Cut year.** The cut year is the calendar year of t. The population of a cut year is the M1 set: filers with a 10-K and a
   10-Q in that calendar year (the four `full-index` files). M1 gives its size ("M1" column).
2. **Sample.** Every k-th CIK of that set, 180 a year (systematic, no random seed), for the cut years 2009 to 2016 (1,440 draws,
   1,340 different CIKs; a CIK can be in several years).
   One request for each CIK: `submissions/CIK##########.json`. The list holds the form, the filing date, the period of
   report and the 8-K items.
3. **Float at t.** A 10-K (not an amendment, not a 10-KSB) with a float date in the cut year. Else the company is "no point"
   if it filed anything after its predicted t (it was alive, but it filed no 10-K for t). A company that filed nothing after
   its predicted t left before t: it is not in the universe at t.
4. **Window.** A float date within 45 days of t + 1 year (or t + 3 years) is a float at the end of the window. Else the window is
   "left" if no later float exists, and "gap" if a later 10-K exists (a late or missed 10-K).
5. **Exit reason** (after the last 10-K, from the list, no filing read): 8-K item 2.01 = merger; item 1.03 = failure; Form
   25 = delisted; Form 15 = deregistered; form type REVOKED (the SEC removed the registration) = revoked; none = unknown.
   The order of precedence is this order (2.01 first). An 8-K item 2.01 or 1.03 counts if it is filed on or after the last 10-K
   (not an amendment, not a 10-KSB) and within 3 years (1,096 days) of it. The exit comes after the last 10-K, so the last 10-K is
   the anchor; a late filing of the list (S-8 POS, Form 25 of the buyer, REVOKED) does not move it. The limit of 3 years fits the
   3-year window of Table 2 and keeps an unrelated item of a company that lived on out. Form 25, Form 15 and REVOKED are
   taken after the last 10-K without a limit. The same rule is in `exit_of` of `fa universe` (one constant,
   `EXIT_ITEM_DAYS`).
6. **Estimates.** Estimated count = share of the sample x the M1 filers of the year (all filers), or share of the
   sub-sample with a listed sign x the M1 listed estimate (listed). Sample: the shares. M1: the totals.
7. **What a filing gives.** `fa universe peek` read 18 filings (one request each): the 8-K of the exit form.
   The forms in the list (DEFM14A, S-4, SC 14D9) were counted from the list without a request.

The rows of the sample (one a company and a cut year, public SEC filing data, no price) are in `docs/research/gone-return-hole_rows.csv`,
the output of `fa universe hole` (the column `later_10k` = a 10-K with a float date after the cut year exists); each table of this page can be computed again from it.

Code: `rust/src/market/universe_hole.rs` (`fa universe hole`, `fa universe peek`), 5 fixture tests with fixed answers. The raw
files are in `data/local/_universe/` (git-ignored, not the store).

## Requests made

1,391 requests, all through the paced SEC client (about 4 a second, the declared User-Agent from the SEC contact file):
1 ticker file, 32 index files, 1,340 filing lists, 18 filing documents. No block, no HTTP 403 or 429.

## Table 1: float at t, by cut year

Sample = rows read, without the "short" rows (a filing list with older pages that `recent` does not reach: 15 to 37 a year,
left out and assumed like the rest). M1 = M1 filers of the year.

| Cut year | M1 | Sample | Float at t | Est. count | No point | Est. count |
|---|---|---|---|---|---|---|
| 2009 | 9,032 | 143 | 87% | 7,832 | 13% | 1,137 |
| 2010 | 8,550 | 147 | 87% | 7,445 | 12% | 1,047 |
| 2011 | 8,242 | 150 | 84% | 6,923 | 15% | 1,264 |
| 2012 | 7,859 | 153 | 88% | 6,934 | 12% | 925 |
| 2013 | 7,455 | 152 | 84% | 6,278 | 16% | 1,177 |
| 2014 | 7,324 | 153 | 93% | 6,845 | 5% | 383 |
| 2015 | 7,163 | 163 | 93% | 6,680 | 6% | 439 |
| 2016 | 6,704 | 165 | 83% | 5,566 | 17% | 1,138 |

"No point" = alive after t, but no 10-K with a float at t. Of 147 such rows, 6 have a later 10-K (late filer; column `later_10k` of the CSV).
The exit reasons of the 147 rows: 54 merger, 6 failure, 53 Form 25 or 15 only, 27 revoked, 7 unknown. This is the group "no 10-K after t".
The coordinator rule "no 10-K in 8 months after t" is not used: a 10-K for t is due 9 to 12 months after t, so the test is the
10-K with the float date itself.

## Table 2: no float at the end of the window (company-years with a float at t)

Share = of the companies with a float at t (sample). Est. = M1 estimate, all filers / listed (the M1 listed estimate: about
4,800 to 5,000).

| Cut year | Float n | 1 year: left | share | est. all / listed | 3 years: left | share | est. all / listed |
|---|---|---|---|---|---|---|---|
| 2009 | 124 | 14 | 11% | 884 / 530 | 33 | 27% | 2,084 / 985 |
| 2010 | 128 | 16 | 12% | 931 / 491 | 40 | 31% | 2,327 / 1,191 |
| 2011 | 126 | 14 | 11% | 769 / 184 | 37 | 29% | 2,033 / 795 |
| 2012 | 135 | 19 | 14% | 976 / 471 | 50 | 37% | 2,568 / 1,001 |
| 2013 | 128 | 11 | 9% | 540 / 338 | 42 | 33% | 2,060 / 1,410 |
| 2014 | 143 | 17 | 12% | 814 / 451 | 40 | 28% | 1,915 / 953 |
| 2015 | 152 | 26 | 17% | 1,143 / 507 | 42 | 28% | 1,846 / 968 |
| 2016 | 137 | 14 | 10% | 569 / 222 | 35 | 26% | 1,422 / 754 |
| Pooled | 1,073 | 131 | 12.2% | | 319 | 29.7% | |
| Pooled, listed sign | 660 | 56 | 8.5% | | 142 | 21.5% | |

"Gap" (no float at the date, a later float exists): 1 to 6 a year (1 to 4% of the float rows). It is small. Listed sign =
listed ticker now, or Form 8-A12B, 25 or 15-12B in the list (M1 rule). The listed estimate has a sample error of about 3 to 4
points on a share (about 130 rows a year). The year-to-year spread in the table is mostly sample noise.

## Table 3: exit reason of the companies that left (pooled over 2009 to 2016)

| Reason | 1 year, all | 1 year, listed | 3 years, all | 3 years, listed | Months from last float date to exit form (median, min to max) |
|---|---|---|---|---|---|
| Merger (8-K 2.01) | 47 | 33 | 125 | 100 | 15.0 (8.3 to 39.5) |
| Failure (8-K 1.03) | 5 | 2 | 11 | 4 | 18.3 (8.5 to 28.8) |
| Form 25 only | 11 | 11 | 23 | 23 | 15.4 (9.0 to 110) |
| Form 15 only | 35 | 6 | 79 | 10 | 18.0 (7.5 to 71.2) |
| Revoked by the SEC | 23 | 2 | 61 | 3 | no exit form of the company |
| Unknown (none found) | 10 | 2 | 20 | 2 | none |
| Total | 131 | 56 | 319 | 142 | |

The last float date is about 9 months before the 10-K is filed. So the unobserved return runs about 15 months (merger) from the
last float date, of which about 6 months after the last 10-K. Of the 10 and 20 "unknown" rows, 1 and 2 still file other forms.

Reading: in the listed group, merger is 70% of the 3-year exits (100 of 142), Form 25 16%, failure 3% (4 of 142). The failure share is
small: a bankrupt company often keeps its 10-K until it is delisted (Form 25), and a Form 25 alone does not say why. In the
all-filer group, Form 15 and revoked shells are 44% of the 3-year exits (140 of 319), but they are mostly not listed.

## Table 4: what a filing gives for the last price (18 filings read, one request each)

| Reason | Read | Price per share (or terms) in the exit 8-K | Not in the 8-K |
|---|---|---|---|
| Merger | 12 | 9: cash price (Inspire $5.00, EDAC $17.75, Sutron $8.50, Anaren $28.00, Zale $21.00, Alberto-Culver $37.50) or an exchange ratio (Smurfit-Stone 0.30605 RockTenn share + $17.50, dressbarn 1 to 1, Vertro 1.546) | 3: National Coal (sale of an asset, no deal), Cooperative Bankshares (the bank was closed; the 2.01 is the bank sale; "no assets for the holders"), Corinthian (asset sale, $24 million; the company was in bankruptcy) |
| Failure | 6 | 0 of 6 give an equity price. Jennifer Convertibles: the plan cancelled all old shares. TranSwitch: Chapter 7, assets liquidated. AmericanWest, UniTek, Edison Mission, PFO Global: a plan or a filing, no per share value | all |

List check, no request (merger rows with 2.01 as exit, 3-year left or no point): a DEFM14A, DEFM14C, S-4 or tender offer form
(SC 14D9 or SC TO-T) in the 12 months before the exit: 105 of 135 listed rows (78%); 108 of 179 all rows (60%). A 2.01 item is also
filed for the sale of an asset (Corinthian) and for the closing of a bank, so "merger" is an upper bound of the takeovers. The
number of such cases was not measured; 3 of 12 read. (Before the correction the check read 90 of 111 and 92 of 132; the
last count is 93 of 132 when computed again.)

Reading: for a takeover, the deal price (cash or ratio) is in the 8-K or the proxy for most listed cases, so the last return can
be bounded by the deal price (an exchange ratio needs the acquirer price on the date). For a failure the 8-K gives no price;
the equity often got nothing, but 4 of 6 plans are not read to the end. A Form 25 only, a Form 15 only and a revoked
registration give no price at all.

## What this means (counts only)

- In the sample, 12% of the companies with a float at t have no float at t + 1 year, and 30% have none at t + 3 years. For
  the listed group: 8.5% and 21.5%. In the M1 universe that is about 190 to 530 (1 year) and about 750 to 1,400 (3 years)
  listed company-years a cut year.
- Merger is the largest listed group (70% of 3-year exits). Its last price is reachable from a filing for about 4 of 5 cases (the list check: 78%).
  Failure is 3% of the listed exits (4 of 142), and the filing gives no price.
- A company with no 10-K for t (no point) is 5 to 17% of the companies alive at t. They are not in a float-date universe at all.

## Limits

1. Sample of 180 a year. The 3-year shares have a sample error of about 3 to 4 points a year; pooled about 1.5 points.
   The listed estimate uses the M1 listed rule, which is a floor (a listing before 1996) and also counts debt-only listings.
2. "Short" rows (15 to 37 a year) are filers with older list pages (large filers). They are left out and assumed alike.
3. The float date uses the period of report minus 6 months. A 52-week year, a transition period (10-KT) and a change of the
   fiscal year can move it by days. The window is 45 days. A float on the cover is for the last business day of the quarter.
4. Item 2.01 also covers an asset sale and a bank closing. Item 1.03 covers a plan confirmation of a company that lives on
   (the rows with "has" in the window are not counted as left). The exit reason is by form type, not by reading.
5. Only 18 filings were read, 12 mergers and 6 failures, chosen to show the cases, not at random. The share "price in the 8-K" (9
   of 12) is not an estimate with an error bound.
6. The list holds the filings of the company, not of the buyer. A tender offer by the buyer (SC TO-T) is in the list of the
   target only as SC 14D9 or as a form of the target.
7. No price was read. A deal price is not a market price at the last float date, and the return from the float to the exit
   needs the float (as a price proxy, 6 months old at the 10-K) and the deal price.
8. M1 counts and the "listed" estimate come from `docs/research/pit-universe-coverage.md` (computed again from the cached index
   files by `fa universe hole`). All shares come from the sample.
9. The sample is systematic (every k-th CIK, no seed) and the same CIKs come back in several years (1,340 different of 1,440
   draws). The pooled error is therefore smaller than for independent years, but the years are not independent draws.
10. "Still files" uses a fixed date: a list with a filing on or after 2026-06-01 (`STILL_FILING` in the code).
11. "Merger" (8-K item 2.01) is an upper bound of the takeovers: the item also covers an asset sale and a bank closing.
12. Filing lists with older pages (the "short" rows, 214 of the 1,440 draws) are left out. If large long-lived filers leave
    less often, the shares are too high; the direction was not measured.
13. The exit classes use the window of the last 10-K plus 3 years. An item 2.01 or 1.03 later than that is not counted.
