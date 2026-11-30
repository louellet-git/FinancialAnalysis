# IBM: the short-term debt line holds the current part of long-term debt, and the tags add it two times

*Trap:* In the 10-Q of 2026-09-30, IBM has one current debt line, "Short-term debt" (`ShortTermBorrowings`, 7.013B). The line holds the current part of long-term debt (`LongTermDebtAndCapitalLeaseObligationsCurrent`, 7.009B, a detail in the notes). The two tags differ by 4M, so the rule "same value, counted one time" did not apply. `debt_current` was 14.022B and `total_debt` was 70.826B. The correct value is 63.817B (63.813B in the tag `LongTermDebtAndCapitalLeaseObligationsIncludingCurrentMaturities`, which leaves out the other 4M of the line). In the screen (4,000 paths, seed 7) the P50 of IBM moved from 118.71 to 123.70.

*Why a value test fails:* Two separate lines can be almost equal. A window of 1% joined the separate lines of AEE 2019-12-31 (440M and 442M), ATO 2018-09-30 (575.78M and 575.0M), D 2022-03-31 and 2025-03-31, and ETR 2025-03-31 (1,329.985M and 1,330.112M, 0.01% apart). PM at 2026-06-30 has 3.341B and 3.406B, and they are separate. No value limit is safe.

*Why the tie-out alone fails:* `long_term_debt_total` - `long_term_debt` = `long_term_debt_current` is an identity for each filer. It holds for HON, GWW, ETR and PM too. It shows that the current tag is a real current maturity. It does not show that the short-term line holds it.

*Rule:* `debt_current` is the short-term line alone (S) only when all hold (`current_debt_inside_short_line` in `rust/mapcheck/src/mapper.rs`): (1) no `DebtCurrent` value, S and the current part (C) from tags, S > C; (2) tie-out in one filing: `long_term_debt_total` - `long_term_debt` = C, with a rounding of 1M, and the four values are in one filing; (3) S - C is at most 1% of S (the rest is other short-term items; IBM 4M of 7,013M, DOV 0.6M of 400M); (4) the filer shows, in one filing and one period no more than 400 days from this period, the same value to the dollar in both tags (IBM: 6.424B in the 10-K of 2025); (5) in the period just before or just after (up to 130 days) S is not smaller than C. Equal values in the period are one item as before. In every other case the two amounts are added. `DebtCurrent` still wins. A total debt that comes from a tag (DOV 2024-12: `DebtLongtermAndShorttermCombinedAmount`) does not use `debt_current`.

*Cases that stay added:* DOW 2019-12 (S 586M, C 435M, gap 151M), ELV 2018-12 (1,145M and 849M) and 2026-03 (724M and 350M; in 2025-12 S is smaller than C), HWM 2012 to 2018 (the proof is a restatement years later, and in 2012 and 2013 S is smaller than C), GWW and YUM (no proof), IBM 2026-03 (8,655M and 7,554M: gap above 1%).

*IBM periods that are NOT clean:* IBM 2019 to 2023 (no filer proof within 400 days) and IBM 2026-03 (gap above 1%) stay
added. IBM's short-term debt line usually holds the current long-term debt plus commercial paper and short-term loans,
so these periods probably still count about 7.5B of current debt two times (as on main before this change). The error
is toward more debt (a lower value). Do not read the total debt of these IBM periods as clean. The IBM headline path
(`analysis/IBM/driver_model.toml`, `fa dcf drivers IBM`) does not read it.

*Scope in the S&P 500 cache of 2026-11-30:* the rule changes `total_debt` in 9 periods of 2 filers: IBM (2024-12, 2025-03, 2025-06, 2025-09, 2026-06, 2026-09) and DOV (2025-03, 2025-06, 2025-09). At the latest balance sheet only IBM changes. The rule can be wrong for a filer that changes its balance sheet.

*What to do:* If a filer has the two lines and the check `total_debt_estimates` is not clear, read the balance sheet of the filing (`mapcheck filing TICKER --statement balance`) and put a reviewed value in the model.

*Evidence:* `mapcheck values IBM`, `mapcheck filing IBM --statement balance` (one debt line in current liabilities), `fa dcf auto IBM --cache data/raw --explain` (debt $63.82B), the tests `tie_out_and_the_filer_showing_it_once_make_one_item_ibm`, `near_equal_separate_lines_are_added_without_the_filer_showing_it` and `commercial_paper_and_current_long_term_debt_are_added` in `rust/mapcheck/src/mapper.rs`.
