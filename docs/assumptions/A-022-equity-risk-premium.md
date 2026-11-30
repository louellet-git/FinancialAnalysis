# A-022: equity risk premium of the automatic model

Updated: 2026-11-30 (study of Economics; decision of the Head of Fundamental Research). Cache commit: 48f0b33.
Model: `docs/models/auto-path-model.md`.

## Choice
Mean 4.41% (kept), standard deviation (std) 0.75%, lower bound 2%, a yearly rate. Cost of equity = risk-free
rate (A-023) + beta (A-025) x premium, so the premium is over the 10-year Treasury yield. **Supported range 3.5% to 5.5%; 4.41% is inside it, so it stays.** The low end is near the value after the CAPE rise (3.4 to 4.7); the high end is near the realised geometric premium (4.7 to 6.4). The std has no `--rules` key
(register row "standard deviation": `none`); it was not tested. IBM reviewed model: 4.5%, std 0.75% (closed, no change).

## Where used
`rust/src/dcf/auto.rs` `Rules::erp` = (0.0441, 0.0075), `--rules erp=V`; `fa dcf implied` (`auto_implied.rs`, `ERP_RANGE`); IBM and ANT models (driver `erp`).

## Evidence (no price used for the choice; yearly rates, percent)
Realised, S&P composite with dividends: Robert J. Shiller, https://shillerdata.com/ (file of 2026-11-21 in the store, read
2026-11-30) and 10-year par bond return from GS10 (monthly; the calculation: `analysis/priors/data/erp-study-2026-11-30/erp.awk`, run with awk on the TB3MS and Shiller files). Calendar years. Bills: `macro/fred/TB3MS.csv`, from 1934.
| Period | Over 10y bond: arithmetic (se) | geometric | Over bills: arithmetic (se) | geometric |
|---|---|---|---|---|
| 1872-2025 (154 y) | 6.15 (1.53) | 4.74 | 1934-2025: 9.07 (1.85) | 7.67 |
| 1926-2025 (100 y) | 7.14 (2.03) | 5.66 | same as above | same |
| 1950-2025 (76 y) | 7.36 (2.15) | 6.38 | 8.78 (1.96) | 7.49 |
| 1990-2025 (36 y) | 6.76 (3.21) | 5.74 | 9.39 (2.75) | 8.05 |
Geometric = difference of the two geometric means. The Shiller price is a monthly average (a smooth series). A rise of the CAPE (10.7 in 1950-01, 17.0 in 1990-01, 39.6 in 2025-12) explains part of these numbers: about 1.7 points a
year for 1950-2025 and 1.2 for 1926-2025. Without it: about 4.2 to 4.7 (1872-2025, 1926-2025, 1950-2025) and 3.4 (1990-2025).
This step uses the CAPE of 2025-12 as an end point, so it is an estimate, not a measurement.
Published sources (the status column says what was read):
| Source | Value | Status |
|---|---|---|
| Survey of Professional Forecasters, Federal Reserve Bank of Philadelphia, philadelphiafed.org (median levels file of 2026-11-21, read 2026-11-30; private copy; Q1 surveys 1992-2026): 10-year stock less bond return | mean 2.4 points (2013-2026: 2.5); 2026: 3.0 | read; a premium over bonds, a forecast of professionals |
| Damodaran implied premium, `pages.stern.nyu.edu/~adamodar/New_Home_Page/datafile/implpr.html`, read 2026-11-30 | mean 1961-2016: 4.11 (1961-2007: 3.86; 2008-2016: 5.58) | read, but the page copy ends at 2016; uses prices: cross-check only |
| Fernandez et al., survey of the market risk premium (2024, 2025, 2026 editions) | no number (not read) | not read: SSRN gave 403 on two editions (2026-11-30) |
| Dimson, Marsh, Staunton, UBS Yearbook; Duke / Richmond Fed CFO Survey | no number (not read) | not read: CFA summary page 404; CFO page has no series text (2026-11-30) |

## Reading
Realised premiums over bonds are 4.7 to 6.4 (geometric) and 6.2 to 7.4 (arithmetic), with standard errors of 1.5 to 3.2
points: the data cannot tell 3.5 from 5.5. The premium for a long-run owner is a yearly compounding rate, so geometric is the
match for a 10-year value; the arithmetic one is for a one-year expected return. A premium of the model must be over the
10-year bond (A-023), so the "over bonds" column applies, not "over bills". The re-rating argument and the SPF mean point
lower (2.4 to 4.7); the realised geometric means point higher (4.7 to 6.4). No survey of analysts was read, so no survey number enters this reading. The other reading: the high
realised values are the true premium and the re-rating is part of it.
Model point: the Damodaran premium is found with growth after year 5 equal to the risk-free rate. This model grows below
that rate (A-001). A price-implied premium of that kind is not the same quantity as a premium required by an owner, so do
not use it as the level. An owner premium from non-price evidence does not depend on the growth rule.

## Alternatives and effect
Command: `fa dcf assumptions --effect erp=V --tickers-file rust/mapcheck/universe/sp500.txt --cache /home/user/fa-data-ro --as-of 2026-11-20`
(seed 7; 503 tickers; 403 with a value). IBM: `fa dcf auto IBM --cache /home/user/fa-data-ro --as-of 2026-11-20 --rules erp=V`.
| erp | Median P50 / price (list) | IBM P10 / P50 / P90 ($) |
|---|---|---|
| 0.035 | 0.7355 | 19.20 / 165.45 / 517.13 |
| 0.0441 (default) | 0.6330 | 15.47 / 144.12 / 434.10 |
| 0.045 (proposed by Economics) | 0.6262 | 14.98 / 142.10 / 428.08 |
| 0.055 | 0.5544 | 11.78 / 124.54 / 366.56 |
The point-in-time test does not change (the premium does not enter it). `fa dcf drivers IBM` stays $83.84 / $151.84 / $258.03.

## When to examine it again (decided rule)
Fixed. Examine each January against named non-price sources: the realised premium over the 10-year bond (Shiller file,
geometric, 1926 to last year), the SPF long-run gap (private copy, result only), and, when a page can be read, the Fernandez survey and the Yearbook of Dimson, Marsh and Staunton. Change the value only if the mean of these moves outside 3.5% to 5.5%. Never set it from the price or from `fa dcf implied`.

## Who decided and when: Head of Fundamental Research, 2026-11-30: keep 4.41% ("inside the range of the rule; a move inside the range is noise"; 4.5% moves the median value / price by -0.007, far below the standard errors); adopt the evidence, the range and the rule. Original value: first in the repo 2026-11-19, source not known.
