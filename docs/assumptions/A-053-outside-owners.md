# A-053: the claim of the outside owners comes out of the value for each share

Updated: 2026-12-23. Commit: d1db4dbc. Status: proposed, default off. No test result.

## Choice
`outside_owners` off (`--rules outside_owners=0`). The method is fixed by reason: the sum of N / the sum of A of the last 3 fiscal
years filed at the date (two at least). No data selects it (design, section 9). With the rule on: value for each share = equity value x (1 - h_eff) / S, on
each path, and `h_eff = max(0, 1 - (1 - h) x S / B)`.
- h: the outside part of the profit, N / A, with A = `net_income` + N. N = `net_income_noncontrolling`; else `net_income_incl_nci` -
  `net_income`, only when `net_income` has its own tag.
- S: the share count of the model. B: S less the dilution of the latest fiscal year (`shares_diluted` - `shares_basic`, not below 0).
  With no basic count: h_eff = h, with a label.
- The equity weight by price uses price x S / (1 - h_eff). The default fixed point (A-039) is on the equity of all owners and does not move.

| Number | Value | Reason |
|---|---|---|
| Cut of h | 0 to 0.95 | A negative part is no claim; a part near 1 leaves no listed company |
| Floor of h | 0.02 | A small part does not move a decision; the value stays equal to the last digit |
| Years of the sum | 3; 2 at least | A sum, not one year: one bad year. Not 5: partners change units into shares, and an old year shows an old structure |
| Bands of h | 0.05 to 0.15, to 0.35, above | The test passes or fails each band (`BANDS_ON`); a part from 0.02 to 0.05 is in no tested band and follows the lowest band |
| Book part | 0.10 | `outside part not known`, `noncontrolling_interest` / (`equity` + it): a label only; the lists leave the name out |
| Data check | 0.10 | The part that is not in the count, less the part that the value takes out: a warning |

All numbers are judgements (constants of `rust/src/dcf/outside_owners.rs`). None was fitted on a value or a price.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Automatic path model, template `standard` | `rust/src/dcf/outside_owners.rs`, `rust/src/dcf/auto.rs` | `outside_owners` |

The utility and bank models start from the common equity of the listed owners (`equity`): no use. Each registered id that uses the value
has `outside_owners=0`: `value-rank-sp500-v1`, `v2`, `a009-weekly-hold-v1`, `trade-walkforward-v1`, `dcf-sleeve-paper-v1`, the premium series.

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The claim at its book value (`noncontrolling_interest`) | RYAN: a few USD a share against 0.60 to 0.70 of the profit |
| The part of the profit before tax | The outside owners of a partnership pay their own tax |
| A yes or no check of the units in the count | A step: a small change of a count moves the whole value |
| The last year alone | One year can be very large or negative; it is only the comparison of pass rule 3 |
| The sum or the median of 5 years | An old year shows an old structure; a median ignores the size of each profit |
| A choice run on the cut years 2012 to 2015 | Blind years of the repo (Quality and Risk, 2026-12-23) |

## Why this choice
Design `analysis/priors/outside_owners_design_2026-12-23.md` (section 9, then 8), read by Quality and Risk. Seen before: the yearly
parts of ten names for 2021 to 2025 and the counts (`analysis/priors/outside_owners_counts_2026-12-23.txt`). No error was seen.

## Limits
- The part of the profit is not the part of the value: debt, growth and risk of the subsidiary can differ.
- The tax receivable agreement of a partnership structure is a claim that is still not in the value.
- **Units that changed into shares in the 3 years:** the sum shows the old structure, and S / B shows the new one. The cut is then too large and the value too low. HESM 2025: 0.389 is taken out; with the last year alone it is
  about 0.12. Test O1 does not see this, because it tests h and not the share step. A scale of the old years with the count of the listed shares is not a repair: it is wrong for a company that buys back shares (DVA) or issues shares for a purchase (VNOM).
- S / B also has the dilution of options: for h above 0 the value is too high by that dilution.

## Effect on the result
Not measured. Test O1 (`fa dcf outside-check strength`, then one run of `proof`) decides the bands.
The output of `strength` is committed before the proof. A band with an expected half-width above 0.25 of the mean truth is closed
before the proof, and no band, rule or method changes after that output. The pass uses the interval of the proof data. The later
years of the strength cuts overlap the first later years of the proof.

## Who decided and when
Proposed by the Head of Fundamental Research, 2026-12-23. No decision.

## When to examine it again
After test O1.
