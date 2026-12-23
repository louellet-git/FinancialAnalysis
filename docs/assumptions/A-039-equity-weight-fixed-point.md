# A-039: The equity weight is the fixed point of the model's own equity value

Updated: 2026-11-30. Commit: the pull request of `T-20261130-equity-weight-study`.
Status: proposed 2026-11-30 by the Head of Fundamental Research; the model-change gate decides.

## Choice
Default: `ew_fixed_point` on (`--rules ew_fixed_point=1`).
The equity weight of the cost of capital is w = E(w) / (E(w) + D): E(w) is the equity value of the model at the means
(the value for each share x the shares) with that weight, and D is the gross debt of the balance sheet. The builder
starts at w = 1.0 and takes half steps until the change is below 1e-6; a step with no positive equity goes toward the
floor. The model equity E(w) has no value at a step when the engine has no value at the means, when the build fails, or
when the value is not a finite number (for example, a cost of capital that is too low at a low trial premium with a low
yield). Such a step has an equity above any value, so it goes to w = 1. If the end point is such a point, the model is
built with w = 1. If that final build fails too, the result is an engine failure, and a search counts it as "above any
price". Before the correction of 2026-11-30 (ticket `T-20261130-ew-fixed-point-low-premium`), such a step went to the
floor. The search then counted the refusal as the value 0, so the list premium had no solution on most Fridays from
2019 to 2022. The cut to 0.2 to 1.0 stays. If the end point has no positive equity, or the steps do not converge in 60,
the model has NO VALUE (the refusal "no fixed point of the equity weight"). Such a company is not in the median of a list
search: a refusal is never a number of the median (second correction of 2026-11-30, below). A company with a value at
our premium is a member; at each trial premium it has its model value there, or 0 where the fixed point fails at that
trial premium (the equity is not positive, or the steps do not converge in 60). `fa dcf implied` prints the count of
the members with no fixed point at the solution, by cause; above 0, the premium is flagged. A company with an engine failure stays in the median, with its value "above any price" at each trial
premium where the engine has no value. An input
that is not valid is not an engine failure: a share count at or below 0, or a cash or debt value that is not a finite
number, is a refusal of the builder ("missing"). Such a company leaves the list and never enters the median.
`fa dcf implied` prints the count of the companies that have no engine value at the top of the premium range, and the
companies that are not in the list, by reason. The close of the stock does not enter. In a search of the premium, the weight follows the trial premium. `--rules ew_fixed_point=0` gives the old rule (the
close x the shares against D).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic path model | `rust/src/dcf/auto.rs` (`build`) | `Rules.ew_fixed_point`, `Rules.ew_value`, `Summary.debt` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The close x the shares (the old rule) | The close of the stock sets a part of its own value (section 6): IBM 232.94 / 174.98 / 151.13 at one third, one and three times its close |
| One weight for all, the median of the list (0.879) | It depends on the prices of one date, and it gives the same weight to companies with no debt and with much debt (P10 of the change -19.9%) |
| Weight 1 | It removes the debt from the cost of capital: values -9.8% (median), more values at or below 0 |

## Why this choice
The weight comes from the value that the model gives, not from the market price: the usual way out of the circularity
of a DCF. It keeps the leverage of each company and the level of the list. Study:
`analysis/priors/equity_weight_study_2026-11-30.md`.

## Effect on the result
S&P 500, store 48f0b33, 2026-11-20: value at the means against the old rule, median +0.05% (P10 -9.7%, P90 +14.3%) on
the 401 companies with a value above 0 in both; 28 refusals (no positive model equity; for example NEE, AMZN, COIN);
premium of the list 3.07% (the same); the largest moves are in leveraged or loss-making companies (weight 0.2 to 0.5:
value median +39%). IBM value at the means 182.58 (old
rule 174.98 at the close of 224.44). The point-in-time test does not change (it has no price).

## Who decided and when
The Head of Fundamental Research proposed it on 2026-11-30, after the gate of `fa dcf price` (PR 275, condition 1)
and the decision of the Head of Staff to study it (system decisions, delegation of the person of 2026-11-30).

## Correction of 2026-11-30 (low premium)
`fa dcf implied --price-date 2019-01-11 --table trading/hypotheses/data/process_priors_cut2016.toml`, S&P 500, store
d2a5a7e: before the correction, 290 company searches were "not monotone" and the list premium had no solution (the
median value / price at the premium -4% was 0.000; the old rule gave 3.784); after it, 0 "not monotone" and the list
premium is 4.61% (the old rule: 4.61%). On 2026-11-20 (store 48f0b33) the values at the means and the list premium
(3.19%) do not change; 47 companies get an implied premium that was "not monotone" before.

### The regime dates (the rule of PR 363, section 5)
`fa dcf screen --as-of D` and `fa dcf implied --price-date D`, default table, S&P 500 list, store d2a5a7e, main 5433772
against the branch (the same store and list). Refused by reason: the same on both sides except where named.

| Date | Screen: value / refused (main = branch) | Implied: with a value / refused (main = branch) | Non-monotone searches, main -> branch | List premium (list size), main -> branch |
|---|---|---|---|---|
| 2019-01-11 | 390 / 113 | 354 / 149 (no fixed point 12) | 300 -> 1 | NaN (363) -> 5.65% (363) |
| 2020-04-17 | 388 / 115 | 370 / 133 (no fixed point 15 -> 13, missing shares_diluted 0 -> 2) | 340 -> 0 | NaN (381) -> 6.35% (379) |
| 2023-10-20 | 418 / 85 | 382 / 121 (no fixed point 20) | 35 -> 0 | 3.69% (401) -> 3.69% (401) |
| 2026-11-20 | 418 / 85 | 418 / 85 (no fixed point 13) | 45 -> 3 | 3.19% (430) -> 3.19% (430) |

**Note, 2026-12-23.** The column "Screen" of the three past dates was made before PR 654. The program then used company facts that were filed after the date. With the
public facts only (Head of Technology, store 7834827ff, a newer engine), value / refused is 356 / 147 (2019-01-11), 371 / 132 (2020-04-17) and 384 / 119 (2023-10-20).
The two sides of each old row used the same facts, so the comparison "main = branch" stays. The columns of `implied` always cut the facts at the date.

The 2023-10-20 row (a high-yield date) has no change of the list premium and no change of a count except the
non-monotone searches.

The one count that rises: "missing shares_diluted" 0 -> 2 on 2020-04-17 (CRWD, DDOG). The cause is a data gap, not
the premium: the share count of the facts of that date is 0, so the engine cannot give a value for each share. On main,
the fixed point read the engine failure as "no positive equity", so the refusal was "no fixed point" and the search
counted the company as 0 in the median. A share count at or below 0 is now a refusal of the builder: the two companies
leave the list (379 tickers), and the list premium is 6.35%. A first version of the branch kept them in the median as
"above any price" (6.37%, 381 tickers); the gate of Quality and Risk refused that, because a refusal must never become a
number of the median, in either direction. The screen counts do not change (main = branch on the four dates). The cause
of the share count of 0 is not traced further; it is a data question for the vintages of a recent listing (both
companies listed in 2019).

The 3 non-monotone searches that stay on 2026-11-20: DASH, MRNA and PLTR (the premium and the growth searches). Each
has a small value at the means against the price (value / price 0.026 to 0.055). A probable cause is a negative free
cash flow in the first years, so that the value does not move in one direction with the discount rate. This cause is
not proven.

## Second correction of 2026-11-30 (a refusal leaves the list)
Ticket `T-20261130-no-fixed-point-out-of-list`, asked by the Head of Staff after the trace of the list premium of
2026-11-20 (3.07% with the code of PR 280 to PR 325, 3.19% from PR 333). The first version of this record kept a
company with the refusal "no fixed point of the equity weight" in the median as the value 0 ("as the old rule kept such a
company with its low value"). That is a refusal counted as a number, the defect class of the first correction. For a
company such as AMZN the 0 is a limit of the free-cash-flow model, not a value. Before PR 333, 15 utilities counted as 0
in this way; that is the whole step from 3.07% to 3.19%. Now the company leaves the list, and `fa dcf implied` prints
its count by reason ("not in the list"). The membership is fixed at our premium: a member with a value at our premium
keeps its model value at each trial premium, or 0 where the fixed point fails at that trial premium. The 0 is a model
result when the equity is not positive there; it is not when the steps do not converge in 60 (both causes give 0 inside
the search). At the solution neither cause may occur: the line "members with no fixed point at the solution: N
(non-positive equity a, no convergence b)" gives 0 on the four regime dates, and the premium is flagged if N is ever
above 0 (note 1 of the gate of Quality and Risk on PR 373). The sector median of `fa dcf price` uses the same members and the same ratio.

The regime dates (`fa dcf screen --as-of D` and `fa dcf implied --price-date D`, default table, S&P 500 list, store
d2a5a7e, main 976666f against the branch). The screen is the same on both sides on the four dates (the refusal counts do
not change; only the membership of the list search changes).

| Date | Refusals "no fixed point" that left the median | List premium (list size), main -> branch |
|---|---|---|
| 2019-01-11 | 11 (the output names 12: the 12th has no price and was out of the list on main too) | 5.65% (363) -> 5.78% (352) |
| 2020-04-17 | 13 | 6.35% (379) -> 6.47% (366) |
| 2023-10-20 | 20 | 3.69% (401) -> 3.92% (381) |
| 2026-11-20 | 13 | 3.19% (430) -> 3.44% (417) |

The premium rises on each date (0.12 to 0.25 points): a value of 0 is below the median, so it pulled the median down.

**The market premium of record moved because of this rule (2026-11-30, PR 373).** On 2026-11-20 (store 48f0b33,
default table, S&P 500) the list premium of record is 3.44% (417 tickers), not 3.19% (430). The mark-to-market values of
`fa dcf price` fall with it: IBM US$215.59 at 3.45% (416 stocks without IBM), against US$226.53 at 3.19%. The sector
sizes of the price page drop where a refused company leaves (for example BusEq 96 -> 89). Under rule G2 of the market
gauge (docs/QUALITY-STANDARDS.md section 6), Economics makes the premium series again in full after the merge; a page that
quotes 3.19% as current gets a dated note.

## When to examine it again
When the floor 0.2 or the cut at 1.0 of the weight is studied (A-020), or when the weight is drawn on the paths.
