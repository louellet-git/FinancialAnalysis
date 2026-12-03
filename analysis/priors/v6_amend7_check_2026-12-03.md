Status: PLAN, fixed before the draw (amendment 7, item 2). The count is added below after the draw. NOT VALIDATED until Quality and Risk passes it.

# Amendment 7: the check of rule 1 (the delisted branch)

Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md`, amendment 7 (PR 466).

## The plan (written and committed before the draw)

- **Group.** Seen points (the seen candidate list `analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`, start years 2017 to 2023) where the latest of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before f is a 25, 25-NSE or 15-12B, and the 10-K filed at f has a 001- file number.
- **Points file.** The `--delisted-points` output of `fa dcf walkforward --version6 --counts-only --cache <store> --cuts-file analysis/priors/v6_cut_ciks_seen_2026-12-03.csv` (code 9298b67), kept to f on or after 2021-07-01 (the date from which every filer has the cover tag, as in `v6_exchange_sample_2026-12-03.md`). The tool puts the 001- points in its group 1; the points with another number are not in the group.
- **Seed: 8.** K = 100 for each group of the tool; the count is read from the 001- row only.
- **Command.** `fa universe exchange-sample --points <the points file> --seed 8 --per-group 100 --store <store>`. If the group has fewer than 100 points, the tool takes all of them, and the rule below uses the share (80% or more).
- **The rule (amendment 7, item 2).** If 80 or more of the 100 name an exchange on their own 10-K (the tag `dei:SecurityExchangeName`), rule 1 is adopted. If fewer than 80, rule 1 is not adopted, and option (a) applies as written (n 560, s90 0.097).
- No other seed and no second draw.

## The result

(after the draw)
