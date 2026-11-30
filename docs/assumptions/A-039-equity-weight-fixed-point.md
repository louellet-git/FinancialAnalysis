# A-039: The equity weight is the fixed point of the model's own equity value

Updated: 2026-11-30. Commit: the pull request of `T-20261130-equity-weight-study`.
Status: proposed 2026-11-30 by the Head of Fundamental Research; the model-change gate decides.

## Choice
Default: `ew_fixed_point` on (`--rules ew_fixed_point=1`).
The equity weight of the cost of capital is w = E(w) / (E(w) + D): E(w) is the equity value of the model at the means
(the value for each share x the shares) with that weight, and D is the gross debt of the balance sheet. The builder
starts at w = 1.0 and takes half steps until the change is below 1e-6; a step with no positive equity goes toward the
floor. A step where the engine has no value at the means (the cost of capital is too low for a value, for example at a
low trial premium with a low yield) has an equity above any value, so it goes to 1; at the end point the model is
built with w = 1 and its engine failure is "above any price" in a search (correction of 2026-11-30, ticket
`T-20261130-ew-fixed-point-low-premium`: before it, such a step went to the floor and the search counted the refusal as
the value 0, so the list premium had no solution on most Fridays from 2019 to 2022). The cut to 0.2 to 1.0 stays. If the end point has no positive equity, or the steps do not converge in 60, the
model has NO VALUE (the refusal "no fixed point of the equity weight"); such a company stays in the median of a list
search with its value at each trial premium (0 while its equity is not positive). The close of the stock does not
enter. In a search of the premium, the weight follows the trial premium. `--rules ew_fixed_point=0` gives the old rule (the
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
| 2020-04-17 | 388 / 115 | 370 / 133 (no fixed point 15 -> 13, engine error 0 -> 2) | 340 -> 0 | NaN (381) -> 6.37% (381) |
| 2023-10-20 | 418 / 85 | 382 / 121 (no fixed point 20) | 35 -> 0 | 3.69% (401) -> 3.69% (401) |
| 2026-11-20 | 418 / 85 | 418 / 85 (no fixed point 13) | 45 -> 3 | 3.19% (430) -> 3.19% (430) |

The one count that rises: "engine error" 0 -> 2 on 2020-04-17 (CRWD, DDOG). Reason: at our premium in April 2020 (a
10-year yield near 0.6%) their cost of capital is too low for a value, so the value is above any price; main counted them
as "no fixed point" and so as 0 in the median. They stay in the list median (as a company with no positive equity
stays): at each trial premium their value is "above any price" while the engine has no value, and their value after.

## When to examine it again
When the floor 0.2 or the cut at 1.0 of the weight is studied (A-020), or when the weight is drawn on the paths.
