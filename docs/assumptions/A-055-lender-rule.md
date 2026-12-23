# A-055: No value for a lender: claims of 25% of the assets and interest of 15% of revenue

Updated: 2026-12-23. Commit: the pull request of `T-20261223-mortgage-reit-class`.
Status: proposed 2026-12-23; the model-change gate decides.

## Choice
`lender_refusal` on (`--rules lender_refusal=1`) in the live commands (`fa dcf auto`, `screen`, `implied`); off in the sleeve and
the premium series. The rule `mapcheck::checks::is_lender` finds a lender from its last fiscal year:
- it has no current-assets total;
- loans + debt or mortgage securities + servicing rights (the largest tag of each group) are 25% (0.25) or more of total assets;
- the interest expense (else the interest paid) is 15% (0.15) or more of revenue. A year with no revenue above 0 passes with an
  interest expense above 0.

A company of the template `standard` that the rule finds gets no value. The template does not change. A bank, an insurer, a fund,
a utility, a REIT and a company with no revenue keep their own result.

## Where used
| Model | File | Parameter name |
|---|---|---|
| The rule | `rust/mapcheck/src/checks.rs` | `is_lender`, `LENDER_CLAIMS_SHARE`, `LENDER_INTEREST_SHARE`, `LENDER_CLAIMS_TAGS` |
| The flag of the live inputs | `rust/src/dcf/auto.rs` | `AutoInputs::lender` |
| The refusal | `rust/src/dcf/auto.rs` | `Rules::lender_refusal` |

On: `fa dcf auto`, `screen`, `implied`, and the other commands that use the default rules on a mapping report (`fa dcf price`,
`attribute`, `assumptions --effect`) or on dated facts (`fa dcf fund`: a lender in a fund is a line with no value). Off: `fa dcf sleeve` (`screen_rules`), the premium series (`series_rules`;
`attribute --premium-history` asks for it). No effect, because their inputs have no flag: `pit`, `returns`, value-rank, the panel,
`calibrate` and the walk-forward.

## Why the default differs by command
A live command answers a question about one company today: a value with no clear meaning must not show. The sleeve, the premium
series and the point-in-time tests are registered or recorded runs. A name near the limits can cross a limit with its next 10-K,
and would then leave a registered run with no change of a rule. Thus the rule is off there until the owner of the run makes a new
version.

Names near the limits (store `385e6c48e`, last fiscal year, `standard`, no current-assets total):

| Ticker | Claims / assets | Interest / revenue | Note |
|---|---|---|---|
| KKR | 35% | 14.3% | In `sp500.txt`, the sleeve universe, `a009_list.txt` and the benchmark files of `dcf-sleeve-paper-v1`. Interest was 19% in FY2023 and 27% in FY2022 |
| UWMC | 24% | 15.7% | In `next1000.txt` |

Near one limit only (claims 20% to 30%, or interest 12% to 18%): HGV, VAC, LPLA (claims); ARES, ATLC, JCAP, MRP, TRN (interest,
with claims near 0). The numbers are on the design page.

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| A template `lender` in `filer_template` (the first version) | It also changed `pit`, `returns`, value-rank, the panel, the walk-forward and calibrate: names left each past date and the fitted cells of other companies moved. It had no switch |
| Claims alone | It finds title insurers, asset managers and timeshare sellers (17 names at 25%) |
| Interest alone (15%) | 47 `standard` names, also brokers and lessors |
| Interest income / revenue | RITM tags no interest income that the variables read |
| A list of names, or the SIC code | A list does not follow the data; many names have no SIC code in the store |

## Why this choice
A lender holds claims that earn interest, and debt is its raw material. The limits are conventions: 15% is above the 95th
percentile (11%) of interest / revenue of the `standard` names. No reason uses a price or a value error. The limits were set
with the fixed cases known. Design: `analysis/priors/lender_refusal_design_2026-12-23.md`.

## Effect on the result
Store `385e6c48e`, 2,003 names. Latest data (`screen`): 8 rows differ, 6 lose a value, all in `next1000`. `implied`, names that
lose a value: none on 2019-01-11; EFC on 2020-04-17; EFC, PFSI and STWD on 2023-10-20; AGM, EFC, FMCC, PFSI, RITM and STWD on
2026-12-15. No premium of a list changes on these
four dates, and the rule refuses KKR on none of them. **On other dates it does.** KKR was above both limits in FY2023 (claims 34.2%, interest 19.1%). So the live commands
with a date from about 2024-02-29 to 2025-02-27 give no value for KKR. Measured on 2024-06-28 with `implied` on the S&P 500: 390 values and not 391, and the premium of
the list is 4.08% and not 4.06%. Details: the design page, section "Result".

## Who decided and when
Proposed by the agent of the ticket, 2026-12-23. The switch and the defaults: the coordinator of the ticket, after the gate,
2026-12-23. Owner decision: not known.

## When to examine it again
When a name near the limits crosses one, when a company that is not a lender gets no value, or when the company facts carry the
loans of a filer that is not found.
