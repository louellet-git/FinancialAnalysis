# A-205: SEC cover price proxy (float divided by a share count)

Updated: 2026-12-02. Ticket: `T-20261202-sec-float-proxy`.
Model document: `docs/models/float-proxy.md`.

## Choice
A price proxy for a company without a daily price: P = public float of the 10-K cover (`dei:EntityPublicFloat`) divided by a
share count and the splits after the date of the count. The count comes from three routes in order: the cover count, the
outstanding count, the weighted count. A scale filter (`float_huge`, `float_units`, `price_range`, `price_jump`) flags a wrong
float. The filter uses SEC facts only. The thresholds were set by the author before the measurement. They are not
pre-registered: they are in the work-in-progress commit c194867, before the first run but not in a commit of their own.
Source: SEC EDGAR `company_facts.json.gz` (the store) and `_corporate/splits.csv`.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Proxy | `rust/src/dcf/float_proxy.rs` | rules and thresholds of the scale filter |
| Check page | `rust/src/dcf/float_proxy_check.rs` | `ERROR_FACTOR`, `CLOSE_GAP_DAYS` |

No valuation model reads the proxy.

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| A paid price file of companies that left | Needs payment; the owner has not given it |
| Thresholds fitted to the check | The check would then test the fit, not the rule |

## Why this choice
The SEC data is free, public and goes back to 2008 in the store. The float is a fact of the filing, so the proxy has a known
filing date.

## Effect on the result
Evidence (the check page, `fa dcf float-proxy check`, 2026-12-02): Spearman of the returns (count ii-b, after the filter) 0.939 for 1 year and 0.954 for 3 years.
The level median of the error is -0.014 (log). The filter removes 81 of 174 real errors and 3 of 7,316 other rows.
After the filter, 93 of 174 errors stay. The Pearson value is about 0.00 on all rows and about 0.08 after the filter (count ii-b, 1 year), so only rank statistics are usable. The
Spearman near 0.94 is close to an identity (float = shares x price): it tests data quality, not information.

## Limits
- The check covers the names of today (survivors). The error for companies that left is not measured.
- The closes in the store exist for 2017 to 2025 only. The proxy is NOT validated for the float years 2008 to 2016 (about 5,000
  company-years), which are the version 6 blind cuts.
- Rule of use (Quality and Risk, 2026-12-02): The proxy of a float date t becomes public only when the 10-K that prints it is filed (about 237 days after t). It may be used from that filing date on: as an outcome (for example the last return of a company that left), or as old public information at a later decision date (version 6: the signal at the filing date f uses the last proxy printed by f). It is never the price at its own float date t, and never a price before its filing.
- A float excludes the shares of affiliates: for a float below 2 billion USD the proxy is about 0.7 of the close.

## Who decided and when
The author of ticket `T-20261202-sec-float-proxy`, 2026-12-02. Review: validated by Quality and Risk 2026-12-02,
PASS-WITH-NOTES.

## When to examine it again
When closes for 2008 to 2016 or for companies that left exist in the store, and before any model reads the proxy.

## Amendment, 2026-12-03: the decision side reads nothing filed after f

Validated rule changed to remove a look-ahead (Quality and Risk, 2026-12-03). The rule `price_jump` compares a proxy with the
proxies of the float dates before and after it. On the DECISION side of the version 6 float table (the selection of the points
and the proxy at the decision date f), the row of the next float date is filed after f, so it is not public at f. There the flags
are set again on the rows filed on or before f only: `price_jump` sees the earlier neighbour only (its one-neighbour form, 30
times). On the OUTCOME side (the proxies at t1 and t2) the two-neighbour form stays, because those are outcomes. Found by the
counts of 2026-12-03 (2 to 13 points per cut were removed by `price_jump` alone in the old form). Test:
`the_decision_side_filter_reads_no_row_filed_after_f` (`rust/src/dcf/wf_float.rs`): a poison row filed at f + 1 does not change
the proxy at f.

## Amendment, 2026-12-03 (finding F7): the neighbour of another count kind

Status: NOT VALIDATED (sent to Quality and Risk 2026-12-03). The rule `price_jump` compared a count only with a clean count of the
same kind in the neighbour row. On the decision side the earlier row can lack a count kind. For CIK 12239 at f 2016-03-29, the
row of 2014-06-30 has no count (ii-b). Thus the row of 2015-06-30 stayed unflagged in that kind while the kinds (i) and (ii-a)
were flagged, and the proxy took the unflagged kind. Now the neighbour price for kind k is its own clean count, or else the
price of its first other clean kind. The float is the same fact in all kinds, and only the count differs. A `price_jump` flag
of an earlier kind pass does not make a neighbour unclean. No threshold changed. The rule was frozen (commit 75476b1) before any
count of its effect was read. Tests (they fail on the old code): `price_jump_uses_a_neighbour_of_another_count_kind_when_the_own_kind_is_absent`
and `price_jump_between_two_different_counts_and_with_no_clean_neighbour_of_the_same_kind` (`rust/src/dcf/float_proxy.rs`).
Effect: 0 / 1 / 1 / 1 / 1 points removed in the blind start years 2011 to 2015 (`analysis/priors/v6_counts_f7_2026-12-03.md`).
The smallest count in the two upper thirds changes from 1,283 to 1,282. In the seen start years, 0 / 3 / 0 / 0 / 1 / 1 / 0 points
are removed (`analysis/priors/v6_seen_counts_f7_2026-12-03.md`).
