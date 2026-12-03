Status: PLAN, fixed before the draw (amendment 7, item 2, and "The check, in detail"). The count is added below after the draw. NOT VALIDATED until Quality and Risk passes it.

# Amendment 7: the check of rule 1 (the delisted branch)

Design: `analysis/priors/walk_forward_design_v6_2026-12-02.md`, amendment 7 (PR 466 and PR 471, merged at 085602c; design blob 18dc8b4).

Changes of this plan before the draw: the first version (fac9eca) named seed 8 and counted any exchange tag; the second (bbb5ce3) had a title rule of Technology that was not the rule of the design. This version follows the merged design (seed 17, the exact title test of PR 471). No draw was made with any seed.

## The plan (written and committed before the draw)

- **Group.** Seen points (the seen candidate list `analysis/priors/v6_cut_ciks_seen_2026-12-03.csv`, start years 2017 to 2023) where the latest of the forms 8-A12B, 25, 25-NSE and 15-12B filed on or before f is a 25, 25-NSE or 15-12B, and the 10-K filed at f has a 001- file number.
- **Points file.** The `--delisted-points` output of `fa dcf walkforward --version6 --counts-only --cache <store> --cuts-file analysis/priors/v6_cut_ciks_seen_2026-12-03.csv --delisted-points <file>` (code 9298b67, store 773b91e: 6,541 delisted points), kept to f on or after 2021-07-01 (`awk -F, 'NR==1 || $3>="2021-07-01"'`): 1,977 points, of which 1,871 have a 001- number (the group). The date 2021-07-01 is the date from which every filer has the cover tag (as in `v6_exchange_sample_2026-12-03.md`).
- **Seed: 17** (the design). 100 points without replacement from the 001- group (the seeded shuffle of the tool, the rows sorted by CIK, f and accession first). The other group is not drawn and not fetched (`--common-equity`).
- **Command.** `fa universe exchange-sample --points <the points file> --seed 17 --per-group 100 --store <store> --common-equity`. About 100 paced SEC requests (the 10-K primary documents), saved in the store and pushed before Quality and Risk reproduces the check.
- **"Names an exchange" (the design, "The exact test of a title", PR 471, design blob 18dc8b4).** Each `dei:Security12bTitle` is paired with the `dei:SecurityExchangeName` of the same contextRef (exact tag names). The title is normalised (HTML entities decoded, a no-break space as a space, lower case, one space between words). The first security word decides, each word matched only as a whole word or its plural: the equity words common, ordinary share, capital stock, beneficial interest, share(s), stock (the title counts, except when it contains "common stock purchase" or "ordinary share purchase"); "depositary" (counts only with "ordinary share" or "common" and without "preferred" or "preference"); any other word (note, debenture, bond, preferred, preference, warrant, right, unit) or no word: it does not count. A point names an exchange if one pair has a counting title and a non-empty exchange name (not NONE). Code: `normalise_title`, `is_common_equity`, `names_common_equity` in `rust/src/market/universe_exchange.rs`. Known limit (the design): a company name that is one of the other words ("preferred bank common stock") is decided wrongly; Quality and Risk reviews each printed title.
- **Before the draw.** Quality and Risk runs the final rule on the 200 covers already in the store (the check of amendment 6).
- **The rule (amendment 7, item 2).** If 80 or more of the 100 name an exchange for the common equity, rule 1 is adopted. If fewer than 80, rule 1 is not adopted, and option (a) applies as written (n 560, s90 0.097). A point with no document (a 404) is not counted, and the line is 80% of the points with a document.
- The page prints the title and the exchange of each class of each point, the count, the Wilson 95% interval and the sentence "The check is on filers of 2021 to 2023; the rule applies to the cuts 2012 to 2015."
- No other seed and no second draw.

## The result

(after the draw)
