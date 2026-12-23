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
14. The 60 filings of 2026-12-23 have one reader and no second reading. The item rule (3.01, 3.03 or 5.01) was found in the same sample.
15. "Listed" uses facts after the date t (see the section of 2026-12-23).

## 2026-12-23: the count on all filers, cut years 2009 to 2013, and the takeover count

No price was read. No return was calculated. This section replaces the shares above for the cut years 2009 to 2013.

**Sources.** The filing lists of `_cik/` in the store. The SEC `full-index` files 2009 to 2026 (all filers). 556 filing lists
for filers with no list in the store. About 640 SEC requests. Script: one-time, not in the repo.

**Rule.** The population, `t`, the window and "left" are those of "Method" above. Older list pages are read, so no row is "short".
Reason, after the filing date of the last 10-K, first match: 8-K item 2.01 (in 1,096 days); DEFM14A, DEFM14C or SC 14D9 (in
1,096 days); 8-K item 1.03 (in 1,096 days); Form 25 or 25-NSE; Form 15; form REVOKED; none.

**Counted and estimated.** Filers with a list in the store are counted (6,344 of 9,032 in 2009; 7,185 of 7,455 in 2013). The
rest (6,283 company-years) is estimated from 632 of them: the sample rows of this page (no list in the store) and 100 more a
year (Python `random.Random(20261223)`). The store lists are mostly of companies that lived to file XBRL facts,
so almost all early exits are in the estimated part (all of the 1-year exits of 2009). Intervals are 95%: Wilson for counts, bootstrap (200 draws) for shares. The same
company is in several years, so the pooled intervals are too narrow. "Listed" is the listed sign of Table 2.

**The row file.** `gone-return-hole_company_years.csv.gz` has the 35,487 rows of this count: one for each filer and cut year that was read (public SEC filing data, no price). `part` is `counted` (weight 1) or `sample` (weight = filers of
the year with no list in the store / sampled filers). A sum of the weights of the rows with class `float` gives Tables 5 and 6 again: 36,967 and 9,654 (26.1%). Store commit: `385e6c48e`.

**Steps.** (1) For each year 2009 to 2013: take the four files `edgar/full-index/YEAR/QTRn/form.idx`. Keep each CIK with a 10-K (not 10-KSB) and a 10-Q (not 10-QSB) of that year, amendments included. (2) CIKs with a list in the store: read
`submissions.json.gz` and its older pages. (3) The other CIKs: the rows of `gone-return-hole_rows.csv` of that year, and 100 more a year. For these 100, sort the other CIKs upward and take `random.Random(20261223).sample(list, 100)`, year after
year with the same generator. (4) Apply "Rule" to each list. (5) `listed_sign` is 1 for a ticker on Nasdaq, NYSE or CBOE in the SEC ticker file of 2026-12-23, or a form 8-A12B, 25, 25-NSE or 15-12B at any date.

**"Listed" is not point in time.** The sign uses a ticker of today and forms after the exit. A company with a Form 25 is "listed" because it left. So 17.1% is not the share that a person could calculate at the date t.

### Table 5: company-years with no float at the end of the window

| Cut year | Float at t (est.) | 1 year: count | share | 3 years: count | share |
|---|---|---|---|---|---|
| 2009 | 8,020 | 812 (629 to 1,021) | 10.1% (7.9 to 12.0) | 2,233 (2,017 to 2,433) | 27.8% (25.8 to 29.8) |
| 2010 | 7,681 | 809 (664 to 964) | 10.5% (8.6 to 12.2) | 1,972 (1,822 to 2,127) | 25.7% (24.1 to 27.1) |
| 2011 | 7,326 | 687 (656 to 747) | 9.4% (8.9 to 10.0) | 1,785 (1,746 to 1,851) | 24.4% (23.9 to 25.1) |
| 2012 | 7,100 | 657 (642 to 683) | 9.3% (9.0 to 9.5) | 1,851 (1,828 to 1,882) | 26.1% (25.7 to 26.4) |
| 2013 | 6,840 | 640 (629 to 659) | 9.4% (9.2 to 9.6) | 1,813 (1,796 to 1,835) | 26.5% (26.2 to 26.8) |
| All | 36,967 | 3,605 (3,369 to 3,875) | 9.8% (9.1 to 10.5) | 9,654 (9,387 to 9,918) | 26.1% (25.5 to 26.7) |
| All, listed | 23,886 | 1,415 (1,273 to 1,625) | 5.9% (5.3 to 6.7) | 4,092 (3,911 to 4,329) | 17.1% (16.5 to 17.8) |

**A "gap" is not in the hole.** A gap is a company-year with no float near the end of the window, but with a later 10-K float: the company lived, and a 10-K was late or missed. There are 737 at 1 year and 1,109 at 3 years (estimates).

The shares of Table 2 were too high. It left out the "short" rows. The 155 such rows of 2009 to 2016 all have a later float.

### Table 6: by exit reason, cut years 2009 to 2013 together (estimate; share of the company-years that left)

| Reason | 1 year, all | 3 years, all | 3 years, listed |
|---|---|---|---|
| Bought: 8-K 2.01 | 1,044 (922 to 1,239), 29% | 3,128 (2,967 to 3,349), 32% | 2,344 (2,217 to 2,539), 57% |
| Bought: deal document, no 2.01 | 198 (157 to 325), 5% | 517 (460 to 659), 5% | 376 (328 to 509), 9% |
| Failed: 8-K 1.03 | 142 (106 to 262), 4% | 347 (305 to 475), 4% | 193 (169 to 306), 5% |
| Delisted: Form 25 only | 190 (153 to 310), 5% | 519 (464 to 659), 5% | 519 (464 to 659), 13% |
| Deregistered: Form 15 only | 1,059 (931 to 1,259), 29% | 2,762 (2,584 to 2,999), 29% | 406 (361 to 539), 10% |
| REVOKED by the SEC | 644 (551 to 814), 18% | 1,740 (1,606 to 1,945), 18% | 111 (91 to 213), 3% |
| None found | 328 (256 to 483), 9% | 640 (563 to 800), 7% | 142 (124 to 247), 3% |

A Form 25 puts a company in the listed group, so the "Delisted" row is the same in both 3-year columns.

### What a filing gives

**The 60 filings of the seeded sample are read** (2026-12-23, seed 20261223, one SEC request each, no refusal). One reader, no second
reading. The payment that I read in each filing is in `gone-return-hole_filing_sample.csv`.

**The draw.** The pool: each company with "left" at 1 or 3 years in the row file, one time, with its first such cut year. One draw for each reason, in the order of the table, with one generator `random.Random(20261223)`, no company two times.
The group sizes (20, 14, 12, 8, 6) were chosen by hand to see the cases. They are not in proportion to the exits, so a share of all 60 filings has no meaning. The filing: for 2.01, 1.03 and the deal documents, the last such form in the 1,096 days; for
Form 25 and Form 15, the 8-K nearest to the form (90 days at most), else the form. The group of deal documents contains companies of both "bought" classes. "REVOKED" and "None found" have no exit filing, so no filing was drawn (25% of the 3-year exits).

| Group | Filings | Purchase of the company | Payment for each share in the filing | Cash only |
|---|---|---|---|---|
| Bought: 8-K item 2.01 | 20 | 14 | 14 | 9 |
| Bought: deal document, no 2.01 | 14 | 13 | 13 | 6 |
| Failed: 8-K item 1.03 | 12 | 0 | 2 (zero: shares cancelled) | 0 |
| Delisted: Form 25 only | 8 | 2 | 2 | 2 |
| Deregistered: Form 15 only | 6 | 0 | 0 | 0 |

- **When the company was bought, the filing gives the payment: 29 of 29.** For 17 of them it is cash only, so no other price is necessary.
  The other 12 need the price of the buyer, or the value of a later payment. One of the 13 deal documents gives only an estimate (LVB).
- **The class "Bought: 8-K 2.01" is too large.** 14 of 20 are a purchase of the company (70%, 95% interval 48% to 85%); 6 are not. One is a new parent company, and
  the holders stay. In three the company is the buyer, one sold its property, and one used the wrong item. So Table 6 gives an upper limit for this class.
- **A possible correction, found in this sample and not tested on other filings:** the 15 filings with a purchase or a new parent also have an item 3.01,
  3.03 or 5.01. The other 5 have none of these. The two purchases in the class "Delisted" also have items 3.01 and 5.01, but no 2.01.
  **But the items alone are not a purchase:** four other filings of the sample have item 3.01 or 3.03 and are no purchase: Powerwave (CIK 1023362), ALCO Stores (30302), Eastern Light Capital (1021422) and a Nuveen fund (1522699).
- **Failed companies:** two of 12 say that the shares are cancelled with no payment, and one expects very little or no value. The other nine are about the start of
  the case or a plan, and give no word on the shares. Zero is an assumption for them, not a fact of the filing.
- **Deregistered companies give no price** (0 of 6). This is 29% of the 3-year exits of all filers, and 10% of the listed ones.
- **Traps.** A share ratio can be followed by a consolidation on the same day (Towers Watson: 2.6490, then 1 for 2.6490). A Form 25 can be for notes of a subsidiary (2 of 8).

**Can a program read the price?** One simple rule, written one time (the text after "converted into the right to receive", then the offer price): it
gives the correct price in 11 of the 17 cash cases, no price in 6, and a wrong number in 3 of the 60 filings (one par value or issue price, one condition of a contract,
one other amount in a deal in shares). The result for each filing is in the column `program_rule`. A wrong number is worse than none, so a person or a second rule must check each price before use.

**What this means for the return hole.** For listed companies and 3 years, the two "bought" classes are 66% of the exits. If the sample is correct for them,
about half of the exits can get a payment from a filing. The rest needs a market price or a bound. The free Alpaca bars start in 2016-01, so they do not cover the exits
of 2009 to 2015.

The lists show this (counted filers only, no filing read): 1,561 of 1,911 listed "8-K 2.01" company-years (82%) have a
DEFM14A, DEFM14C, SC 14D9 or SC TO-T from 365 days before the last 10-K to the 8-K. A form in a list does not show that a
price is in it. For 8-K 1.03, a filing exists by the definition of the class; Table 4 found no price for each share in 6 of 6.

### Table 7: takeovers by year of exit, 2010 to 2026 (counts, no estimate)

Rule: one for each company. Take the last DEFM14A, DEFM14C or SC 14D9 (no amendments). Take the first Form 25 or 25-NSE at
0 to 400 days after it. The year of exit is the year of that Form 25. Float: `dei:EntityPublicFloat`, the latest float date
filed before the first deal document of the 400 days up to the last one, and at most 1,096 days before it.

"All filers" uses the index files. The other columns use the store lists. "Year of document" is the store count with the year
of the last deal document.

| Year | All filers | Store lists | under $100M | $100M to 500M | $0.5B to 2B | over $2B | no float | Year of document |
|---|---|---|---|---|---|---|---|---|
| 2010 | 198 | 14 | 0 | 0 | 0 | 1 | 13 | 20 |
| 2011 | 191 | 47 | 0 | 2 | 14 | 17 | 14 | 56 |
| 2012 | 170 | 132 | 34 | 41 | 24 | 21 | 12 | 139 |
| 2013 | 186 | 178 | 49 | 64 | 40 | 22 | 3 | 184 |
| 2014 | 165 | 161 | 43 | 54 | 34 | 25 | 5 | 173 |
| 2015 | 203 | 197 | 45 | 51 | 44 | 55 | 2 | 202 |
| 2016 | 225 | 210 | 38 | 57 | 59 | 53 | 3 | 202 |
| 2017 | 230 | 219 | 44 | 73 | 51 | 49 | 2 | 204 |
| 2018 | 207 | 184 | 43 | 43 | 48 | 49 | 1 | 199 |
| 2019 | 200 | 170 | 33 | 35 | 49 | 50 | 3 | 158 |
| 2020 | 166 | 108 | 16 | 31 | 27 | 31 | 3 | 107 |
| 2021 | 256 | 151 | 29 | 47 | 38 | 33 | 4 | 156 |
| 2022 | 236 | 131 | 20 | 43 | 33 | 35 | 0 | 114 |
| 2023 | 222 | 98 | 21 | 25 | 25 | 25 | 2 | 98 |
| 2024 | 201 | 76 | 14 | 22 | 22 | 18 | 0 | 89 |
| 2025 | 217 | 100 | 25 | 21 | 28 | 26 | 0 | 103 |
| 2026 | 218 | 111 | 17 | 30 | 35 | 29 | 0 | 81 |

**The count of the Head of Fundamental Research** (2016 to 2026) is "Year of document", not the year of exit. It agrees in 9 of
11 years. It has 1 less in 2018 and in 2019. The two companies have a lag of 400 days (CIK 1547638) and 399 days (CIK 1447599).
The cause of its exclusion is not known. 2026 is not a full year.

**What the store lists cannot see.**
- Companies with a first 10-K after 2016: in "All filers" they are 17 in 2018, 51 in 2020, 92 in 2021, 118 in 2024 and 96 in 2026.
  From 2023 they are 44% to 59% of the takeovers. Their float is not in the store.
- Early exits: 179 in 2010 and 140 in 2011 are companies with a 10-K by 2016 and no list in the store.
- Failed offers: the rule removes them. Deal documents with no Form 25 in 400 days are 26 to 69 companies a year of document.
  This number mixes failed offers, buyers that vote on a merger, open deals and other cases. The lists cannot separate them.

The rule is an approximation. A buyer that files a DEFM14A and later removes a note with a Form 25 counts as bought. In the
store lists, 2,138 of 2,287 rows (93%) also have an 8-K item 2.01 or 5.01 within 60 days of the Form 25.
