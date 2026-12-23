# Outside owners: the design of the correction, before the code

Head of Fundamental Research, 2026-12-23. Ticket `T-20261223-outside-owners`. No run of the corrected model exists. The numbers of the examples are from the SEC facts of the store.

## 1. The rule in one line
Value for each share = equity value x (1 - h) / shares. Here h is the outside part: the part of the profit that belongs to the outside owners. If the diluted count already has the outside units in it, h = 0.

## 2. Why the part of the profit after tax is the correct part
- The model values the cash flow of all owners after the tax that the group pays. The profit of all owners (`net_income_incl_nci`) is the same thing in the accounts: after the tax of the group, before the split.
- The outside owners of a partnership pay their own tax, so the listed owners carry the tax of the group. The part after tax has this in it. The part before tax does not.
- So one rule is sufficient for partnership units (RYAN, VIRT) and for partners in subsidiaries (DVA). This corrects point 2 of the ticket.
- **Limit:** in the last years of the forecast, a model with a higher tax rate than today takes too much from the listed owners. The page gives the names where the model changes the tax rate.
- **Limit:** the part of the profit is not exactly the part of the value. Debt, growth and risk can be different in the subsidiary. The test in section 5 measures only if the part continues.

## 3. The outside part h
- For a fiscal year: outside profit N = `net_income_noncontrolling`; if it has no value, `net_income_incl_nci - net_income`. All profit A = `net_income + N`.
- Four candidates, from the fiscal years that were filed at the date: (a) the last year N / A; (b) sum of N / sum of A over 3 years; (c) the same over 5 years; (d) the median of N / A over 5 years, only years with A above 0.
- If the sum of A is 0 or less, or no year has N: h = 0 with the label `outside part not known`, when the balance sheet has a noncontrolling interest above 0.
- h is not below 0 and not above 0.95. Below 0.02, h = 0, and the value does not change at all.

## 4. Units that are already in the share count
The outside units are in the count when the diluted count is much larger than the basic count of the same period:
`shares_diluted / shares_basic - 1 >= 0.5 x h / (1 - h)`. Then h = 0 with the label `outside units in the count`.

| Company | h, last year | diluted / basic - 1 | Limit | Result |
|---|---|---|---|---|
| HESM 2025 | 0.48 | 0.72 | 0.46 | in the count, no cut |
| KNTK 2023 | 0.25 | 1.81 | 0.17 | in the count, no cut |
| KNTK 2025 | 0.66 | 0.01 | 0.97 | cut |
| RYAN 2025 | 0.70 | 0.09 | 1.17 | cut |
| VIRT 2025 | 0.49 | 0.00 | 0.48 | cut |

The check uses h of the last year, because the count is of the last year. A company with a small h can have a normal dilution above the limit (h = 0.05 gives a limit of 2.6%). So for h below 0.10 the check does not run, and the cut is made. The result page lists the names where the check changes the result.

## 5. The test, written before a run
**Question O1: which candidate gives the best forecast of the part in the next three years?**
- Company-years: all companies with a list in the store, template `standard`, 5 fiscal years before the date and 3 after it, sum of A above 0 in both. A company-year counts when one of the four candidates is 0.05 or more.
- Truth: sum of N / sum of A over the next 3 years, cut to 0 and 0.95.
- Choice on the cut years 2012 to 2017: the lowest mean absolute error. If two are within 0.005, the one with fewer years wins.
- Proof on the cut years 2018 to 2022, one run, for the chosen candidate only. Pass when all three are true:
  1. the mean absolute error is at least 40% below the error of h = 0 (the model today);
  2. the mean of (h - truth) is between -0.05 and +0.05;
  3. the lower end of the 95% interval of the gain (sampled again by company) is above 0.
- If O1 fails, no rule goes on main. The names with a part of 0.10 or more then get the label `outside owners, value too high`, and the lists leave them out.

**O2, fixed answers in the tests:** RYAN is cut, HESM is not cut, a negative N gives h = 0, IBM and each company with h below 0.02 are equal to the last digit.
**O3, point in time:** the poison test (a later filing with a different N does not change h).

**For information, no pass rule:** the values before and after for the S&P 500 list, for the 20 names of 2026-12-08 (without a statement about a trade) and for the implied premium. No test against stock returns.

## 6. Where the rule acts
- `fa dcf auto` and each command that uses the same value, with the option `--param outside_owners=0` or `1`. The default is 1 only after the pass and the gate.
- The frozen rules keep 0: the paper sleeve `dcf-sleeve-paper-v1` and `fa dcf premium-series`. A new id is necessary to change them.
- The equity weight (A-039): market value of the equity = price x shares / (1 - h). Else the weight of the equity is too low.
- The utility and bank models start from the equity of the listed owners, so they do not use the rule. The code agent confirms this in the code. The REIT model has its own rule for partnership units.
- New assumption record: the next free number after A-052. It contains the candidate, the limits 0.02, 0.10, 0.5 and 0.95, and the reason for each.

The limits are judgements. None was fitted on a value or a price.

## 7. Two additions (order of the Head of Staff, 2026-12-23)
**The paper sleeve again, with the correction.** After the pass of O1, one run of the selection for the date 2026-12-08, with the data of that date. The page gives the number of the 20 names that change, and which names have the label `outside units in the count`.
Then one run of the past result of S3b (+8.27%) with the correction. This is for information. It does not select a rule, and the record says that the fault was known before the run. If the run reads a registered window, Quality and Risk accepts the reason first.
The frozen rule v1 and its forward test do not change.

**Why no check found the fault, and the new check.**
- What I know now: the program printed the claim, but only as a memo line at book value. No test compared the claim with the profit of the outside owners. The model with a full review is IBM, and IBM has almost no outside owners.
- The result page completes this list from the code and from the review records.
- **New check in the program:** `outside owners` is a data check of each value. It compares the outside part of the profit with the part that the value takes out. A difference of 0.10 or more gives a warning in `fa dcf auto`, in the screen and in the target list of the sleeve.
- **New test:** a company with a part of 0.60 and the correction off must give the warning; with the correction on, it must not.
- **A second check for each list of names:** the share of the names with each label, in the list and in the universe. For the 20 names, 35% had the fault, against 4% in the S&P 500 list by the count of Quant. Such a difference is a sign that the list selects a fault.

## 8. Corrections after the early read of Quality and Risk (2026-12-23, before a run). This section wins.
**The outside profit N (section 3).** The second source, `net_income_incl_nci - net_income`, is permitted only when `net_income` comes from its own tag. From a formula, N would be 0 or would hold the preferred dividends.
A candidate uses the years that exist, two at least (candidate (a): one). A company with a noncontrolling interest on the balance sheet and no N gets h = 0 and the label `outside part not known`. Its book part is
`noncontrolling_interest / (equity + noncontrolling_interest)`. The book part is a label only. At 0.10 or more, the lists of names leave the company out.
**A claim that is still not in the value:** the tax receivable agreement of a partnership structure (payments of the listed company to the old owners). The page and the record name it.

**The share count (replaces section 4).** No yes/no check and no exception for a small h. One continuous cut:
`h_eff = max(0, 1 - (1 - h) x S / B)`. S is the share count of the model. B is S less the dilution of the latest fiscal year (`shares_diluted - shares_basic`, not below 0). So the value for each share is (1 - h) x equity value / B.
- HESM 2025 with h = 0.48: h_eff = 0.11. RYAN with 0.70 and S / B = 1.09: 0.67. VIRT with 0.49: 0.49. A loss year has S = B, so the full cut stays.
- **Limit:** S / B also has the dilution of options. For a company with h above 0 this gives a value that is too high by that dilution (2.7% for DVA in 2025). The page gives S / B for each name. No separation in this version.
- With no basic count: h_eff = h, with a label.

**Test O1 (replaces the years and the pass rules of section 5).**
- Choice: cut years 2012 to 2015. Proof: cut years 2018 to 2022. No fiscal year is a truth in both periods. Years 2016 and 2017 are not used.
- Before a run, a count mode prints for each period and band: company-years, companies, the number left out because the company has no 3 later years, and the number left out because the later sum of A is 0 or less. No error is printed. The head commits these counts first.
- Bands of h: 0.05 to 0.15; 0.15 to 0.35; above 0.35. The independent number is the number of companies, and each interval samples companies.
- **Pass for each band, on the proof years, all three:**
  1. The error of the listed part, |(1 - h) / (1 - truth) - 1|, has a median of 0.10 or less.
  2. The mean of (h - truth) is between -25% and +25% of the mean truth of the band, and its 95% interval is inside -50% to +50%.
  3. The mean absolute error is not larger than that of candidate (a), and at least 40% below that of h = 0.
- **Strength.** From the counts and the spread in the choice years, the page gives the expected half-width of the interval of rule 2 before the proof. If it is above 25% of the mean truth, the band cannot pass, and the page says so before the run.
- The rule is on only in the bands that pass. In another band the value keeps the label `outside owners, value too high`, and the lists leave the name out.
- For information: the same errors with the left-out company-years at the worst case (truth 0 or 0.95, the one that is farther from h).

**What was seen before the test.** The Head of Fundamental Research saw the parts of the ten names of the note for 2021 to 2025, and the count of the S&P 500 list for the last five years. These years are inside the proof period. The candidates came from this look: the sums exist because MGM has one extreme year. The proof is not blind for these names. The page also gives the result without the ten names.

**The families and the frozen rules (section 6 and 7).** The new selection of 2026-12-08 and the new S3b run are two variants of the `dcf-sleeve` family. They are counted in `trading/hypotheses/QUEUE.md` before the run.
The harness sets `outside_owners = 0` for each registered id that uses the value: `value-rank-sp500-v1` and `v2`, `a009-weekly-hold-v1`, `trade-walkforward-v1`, `dcf-sleeve-paper-v1` and the premium series. A corrected version of a rule is a new id.

**Point in time (O3).** The poison test changes N, A and the two share counts. Two limits: the store keeps the value that was filed last for a period end (trap 4), and the companies with a list are mostly the ones that lived.

**Accepted by Quality and Risk (2026-12-23), with two additions.**
- Band 0.05 to 0.15: rule 1 passes there almost by default (h = 0 against a truth of 0.10 gives an error of 0.11). So the pass of this band rests on rule 3.
- The proof is printed with and without the ten names that were seen. If the two differ in pass or fail, the band does not pass.

## 9. The method is fixed by reason; there is no choice run (2026-12-23, before any error was printed). This section wins.

**Why.** The cut years 2012 to 2015 are blind years of the repo. Quality and Risk closed the choice run on them (2026-12-23), also with no price
in it. Earlier years do not have sufficient data. So no data selects the method.

**The method: candidate (b), the sum of N / the sum of A over the last 3 fiscal years** that were filed at the date (two years at least).
- A sum, not one year: one bad year can make N / A very large or negative. In a sum, a year has the weight of its profit.
- A sum, not a median: a median ignores the size of the profit of each year.
- Three years, not five: the part changes when partners change their units into shares, and an old year then shows an old structure. Section 5 already
  said, before a run, that the method with fewer years wins when two are equal.
- **What was seen before:** the head saw the yearly parts of ten names for 2021 to 2025, and the counts of all four candidates
  (`outside_owners_counts_2026-12-23.txt`). No error of a candidate was seen.

**The proof.** One run, cut years 2018 to 2022, with the three rules of section 8 and its two additions. Candidate (a), the last year, is only the
comparison in rule 3. It cannot replace the method after the proof. The program has no mode `choose`, and candidates (c) and (d) are removed from the code.
The proof does not print them.

**Counts of the proof years for the method** (company-years with a truth / companies; without the ten names in brackets):

| Band | Counts |
|---|---|
| 0.05 to 0.15 | 209 / 96 (207 / 95) |
| 0.15 to 0.35 | 145 / 68 (136 / 66) |
| above 0.35 | 113 / 53 (106 / 50) |

**The strength number** needs a spread, and the choice years cannot give it now. It comes from the cut years 2016 and 2017, which are in no test and are not blind.
A mode `strength` prints for each band only the expected half-width of the 95% interval of rule 2, divided by the mean truth. It prints no mean error, no bias
and no error of a candidate. The later years of these two cuts overlap the first later years of the proof, so the spread is not fully independent of the proof.
Above 25%, the band cannot pass, and the page says so before the proof.

**Guard.** The modes `strength` and `proof` call `guard_scored_years`. The mode `count` prints counts only and can include the blind years.

**Accepted by Quality and Risk (2026-12-23), with four conditions for the mode `strength`.** (1) It prints only the half-width divided by the mean truth for each band.
(2) Its output is committed before the proof run. (3) A band above 25% is closed on the page before the proof, and no band, rule or method changes after this output.
(4) The page names the overlap of the later years with the proof. The pass at the proof uses the interval of the proof data, not the strength number.

## 10. Points that the design did not say (2026-12-23, before the mode `strength` ran)

The code was complete and no error number was printed. The head had seen the values of ten names with the rule on and off (not against a price). The method, the bands and the pass rules do not change.

1. **A part from 0.02 to 0.05** is in no tested band. It follows the switch of the lowest band.
2. **The limit of 25% for the strength** applies two times, with and without the ten names. If one of the two is above 25%, the band is closed.
3. **The expected half-width** is 1.96 x the standard error of the mean of (h - truth), with companies as the clusters, x the square root of (companies of the strength years / companies of the proof), / the mean truth.
4. **A later year with a profit and no N** has N = 0 in the truth: 29 of the later years of the proof. A missing N can also be a gap of the data, and the truth is then too low. The rule stays. The proof also prints rule 2
   without these years, for information; this does not change the pass (addition of Quality and Risk, 2026-12-23, after the strength output and before the proof).
5. **The counts.** With candidates (c) and (d) out of the code, the program lists a company-year only when the method or the last year is 0.05 or more: 601 company-years of the proof, not 710. Each row of a band is equal to the first count.
   New output: `outside_owners_counts_2_2026-12-23.txt`.
6. **A known limit of the method: units that changed into shares.** HESM 2025: the 3-year sum gives h = 0.64, the last year 0.48. The share step uses the counts of 2025. So the rule takes out 0.389 and not about 0.12, and the value of HESM is too low.
   Test O1 does not see this fault. The head looked at one repair (scale the old years with the count of the listed shares) and rejected it by reason: it is wrong for a company that buys back shares (DVA) or issues shares for a purchase (VNOM).
   The method stays. The page of the result names each company with S / B above 1.10.

## 11. The sleeve again: method (2026-12-23, after the proof failed and before these runs)
Test O1 failed in the three bands, so no claim is taken out of a value. The only correction that stays is: a list leaves out a company with outside owners. These two runs show its effect.
**Label of the two runs (limit of Quality and Risk): after the fact, with a rule that is not part of v1.** They change no list, log, target or trade of `dcf-sleeve-paper-v1`. A sleeve with this rule needs a new version, its own entry and the gate.

**The variant.** A one-time build, not in the repo: with `OUTSIDE_VARIANT=1`, a company has no value in the list when its outside part after the share count is above 0 (that is 0.02 or more before the share count), or when the part is not known and the book part is 0.10 or more.
The same program without this variable gives the base. The two use the same commit, store and data cut.

1. **The 20 names of 2026-12-08:** `fa dcf sleeve --rule trading/hypotheses/dcf-sleeve-paper-v1.toml --date 2026-12-08`, output in a scratch folder. The page gives the names that leave and the names that come in, and the difference between the base and the committed `targets-2026-12-08.csv` (an older engine).
2. **S3b:** two panels and two reports, 2018-01-01 to 2026-11-20. The page gives the excess return of the two and their difference. The end day is before the forward window of v1 (from 2026-12-01).
3. **Trials:** the two runs are two more variants of the family `dcf-sleeve` in the total of `trading/hypotheses/QUEUE.md`.
4. **What they cannot show.** The fault was known before the run, the years are not blind, and the universe is the list of today. The excess of the variant does not support or reject the rule.
