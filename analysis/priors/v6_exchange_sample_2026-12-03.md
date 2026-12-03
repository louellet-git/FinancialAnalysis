Status: NOT VALIDATED (Quality and Risk gate G-A). Code: d32f7ac (branch claude/v6-harness; the later commits do not change this code path). Store: fa-data 773b91e (the filing lists of every candidate and the 200 sampled 10-K documents, docs/DATA-SOURCES.md).
Command: `fa universe exchange-sample --points <no-form points, f on or after 2021-07-01> --seed 7 --per-group 100 --store <store>`. Points file: the `--no-form-points` output of the seen counts run (13,422 points of the seen start years 2017 to 2023 with no listing form by f), kept to f on or after 2021-07-01 (3,033 points: 519 with 001-, 2,514 other).

Why f on or after 2021-07-01 and not the start years 2019 to 2023: the SEC cover-page tag (dei:SecurityExchangeName) came in phases (large accelerated filers for periods from mid-2019, accelerated filers from mid-2020, all others from mid-2021; from the SEC rule as known to the Head of Technology, not checked on a source here). Before that date a small filer has no tag, so its 10-K would read "none" for a reason that is not its listing. The cut removes that false "none".

# Exchange named on the 10-K cover, by file number prefix

seed 7; K 100 for each group; requests 200; date 2026-12-03; points without a document 0.

| file number | exchange named | none | n | share with an exchange | Wilson 95% |
|---|---:|---:|---:|---:|---|
| 001- | 89 | 11 | 100 | 89.0% | 81.4% to 93.7% |
| 000- or none | 42 | 58 | 100 | 42.0% | 32.8% to 51.8% |

## Reading (counts, not validated)

- 42 of 100 points with a 000- number or none name an exchange on the cover of their own 10-K at f (Wilson 32.8% to 51.8%). The 001- branch of amendment 6 puts these points out. This is above the 10% line of amendment 6: a finding of scope; the rule stays (amendment 6 text and the decision of the Head of Staff).
- 11 of 100 points with 001- name no exchange (Wilson 6.3% to 18.6%).
- A probable cause, not checked: Nasdaq companies registered under section 12(g) before Nasdaq became an exchange in 2006 keep their 000- file number.
