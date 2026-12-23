# Token ledger: economics (louellet-git)

| Run | Date | Scope | Subagent tokens (approx) | Notes |
|---|---|---|---|---|
| 1 | 2026-11-21 | Industry research (`general-purpose`), first brief (`macro-economist`) | 188,000 | Brief and note written; gate requested |
| 2 | 2026-11-21 | Brief fixes, stress windows and fixes, long-history design (`macro-economist`, 4 runs) | 165,000 | Two gates PASS-WITH-NOTES; #116 merged |
| 3 | 2026-11-21 | Design pre-registration (3 runs), historian agent first note and fixes (2 runs), conditions | 590,000 | Four PRs merged (#118, #120, #124, #126) |
| 4 | 2026-11-21 | US findings, stock-signal checks, JST terms, JST design (2 cycles), cycle-model brief | 260,000 | #129, #138 merged |
| 5 | 2026-11-26 | URA and GLD decomposition (E2.S6): layer-3 design, URA, GLD and drivers pages, `fa macro fund-drivers` (auditor 4 runs, document reviewer 1, code reviewer 1, rates-credit-quant 2) | 440,000 | Gates: QR PASS on the three pages and the run of record |
| 6 | 2026-11-30 | Market premium page for Luc (E3.S6): numbers (`macro-economist`), history (`general-purpose` as market-historian), auditor | 220,000 | QR PASS aa5a3d3 |
| 7 | 2026-11-30 | Rest of layer 3 (E2.S6): design, WGC hand-read and checks (`general-purpose`, `web-fetch`), tests A-C (`rates-credit-quant`), code review, run of record, page, auditor | 470,000 | QR PASS-WITH-NOTES 5f51231; squash merge (R1) |
| 9 | 2026-11-30 | ERP assumption study A-022 (`macro-economist`, `web-fetch` x2) | 120,000 | FR decision: keep 4.41%, adopt range and rule |
| 8 | 2026-11-30 | Regimes and event days for the backtest harness (`general-purpose` dates, `web-fetch` NBER and FOMC checks, auditor) | 260,000 | QR PASS 9c2321c |
| 10 | 2026-11-30 | Catastrophe scenario set (X1): computation, `web-fetch` 1987, auditor; QR gate with model-validator and risk-compliance | 120,000 | QR PASS 7730c62 |
| 11 | 2026-11-30 | X2 crash lines (`rates-credit-quant` x2, auditor; QR gate with model-validator) | 135,000 | QR PASS 736f53e |
| 12 | 2026-11-30 | X3 variance margin (computation, auditor x2; QR gate with model-validator) | 110,000 | QR PASS 8be7cfd |
| 13 | 2026-11-30 | X4 margin by line (script, Nasdaq 100 run; Cboe terms: result in words only, QR decision) | 45,000 | QR: no public row; words only |
| 14 | 2026-11-30 | E2.S3 view engine code gate R1 (code-reviewer, test-engineer; fixes, 3 tests, 2 mutations) | 140,000 | pending QR |
| 15 | 2026-11-30 | Cboe removal (X1 VIX columns, X3 file and page numbers); X4 local gold and oil run (message only) | 40,000 | pending QR head check |
| 16 | 2026-11-30 | M4 value history (French library; web-fetch terms, auditor); view engine first real run and QR condition | 90,000 | pending QR |
| 17 | 2026-11-30 | M5 delisting returns (general-purpose literature search, auditor); JST reader started (valuation-quant) | 300,000 | pending QR |
| 18 | 2026-11-30 | JST reader (valuation-quant x2, code-reviewer, test-engineer; records R0, R0b) | 450,000 | pending QR code gate |
| 19 | 2026-11-30 | JST gate fixes (valuation-quant x2), xlsx `<t/>` fix (PR 376), R1 country lines (PR 379), inputs-only diagnosis (general-purpose), JST score page (PR 380, class Fail) | 600,000 | merged, QR PASS |
| 20 | 2026-12-01 | Premium series on 82d749c: three container stops, resumable segments, 102 of 412 weeks; paused (harness limit); partial copy on branch econ/premium-series-partial (no PR) | 150,000 | paused, waits for the store Actions run |
| 21 | 2026-12-09 | E7: X5 page already on main (merlan1996); Economics review of it and the offer for E7.S3 (ticket T-20261209-e7-design-review-economics) | 120,000 | review sent |
| 22 | 2026-12-22 | E7 review, revision 2 after the hold: read R1, R2 and the range results of merlan1996; one point withdrawn, one settled, one moot; PR 529 brought up to date with main | 150,000 | at the gate of Quality and Risk |
| 23 | 2026-12-22 | December premium points checked on the repaired store (same engine: +0.0, +0.0, +2.5 bp); late closes found (Nasdaq stop); A-047: label "old base" and the ticket of the new version of the series; E7.S6 started (3 general-purpose source searches) | 500,000 | label PR at the gate; S6 in work |
| 24 | 2026-12-22 | E7.S6 supply map, design page with cobalt as the pilot: three general-purpose source searches (trade flows, production and sites, price and paid data; about 560,000 agent tokens), two facts checked in the files by the head ; after the gate: two corrections (the full IMF conditions; no cobalt price level on a public page), "one-sided" written; dashboard written again after the compaction | 700,000 | PASS of Quality and Risk with two corrections, done |
| 25 | 2026-12-22 | E7.S6 cobalt map for the owner (order of the Head of Staff, step 1 and step 4): three source searches (events at the source, `general-purpose` on opus, 346,000; sites in Africa and sites in other countries, `general-purpose` on sonnet, 267,000 and 314,000); the DRC tables typed and checked by sums by the head; USGS, Glencore, CMOC and the state agency page checked by the head; Comtrade works with no key, Census does not | 927,000 | Owner page, `sites.csv` and `events.csv` at the gate of Quality and Risk; pilot cost so far below the 150 USD mark (estimate) |
| 26 | 2026-12-22 | E7.S6: Amendment 1 of the entry rule of test T1 (decision of the Head of Staff, 23:25 UTC); the 12-month export sum from the CTCPM yearly table computed by the head; no agent | 0 | At the gate of Quality and Risk |
| 27 | 2026-12-22 | E7.S6, first part of step 5: the supply acts of 1992 to 2024 for the event test (one `general-purpose` search on sonnet, by supply words, no price); the entry rule applied by the head; world numbers and the Mutanda act checked by the head | 202,000 | 4 episodes enter, 1 not seen; T1 stays a description; at the gate of Quality and Risk |
| 28 | 2026-12-23 | Macro brief of December (one `macro-economist` run, opus by its agent file); the FOMC statement, the Treasury rows, the payroll and unemployment numbers and the premium rows checked by the head; ticket `T-20261209-e7-design-review-economics` closed | 132,000 | At the gate of Quality and Risk |
| 29 | 2026-12-23 | Four tickets of Technology taken by order of the Head of Staff: the inventory of the FRED files and the history file of `fa rates nyfed` (one `data-engineer` run, scope changed after the word of Technology); `T-20261121-economics-data` closed with a decision for each item | 176,000 | Review of Technology and gate of Quality and Risk |
| 30 | 2026-12-23 | E7.S3 part A, `fa macro state` (one `rates-credit-quant` run, opus by its agent file); the base label change and its test, two mutants, the real run and the late run by the head | 198,000 | Review and gate asked |
