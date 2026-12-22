# The cobalt supply map: sources and checks

For the page `analysis/macro/2026-12-22-cobalt-supply-map.md`. All sources were read on 2026-12-22. No data file of a source is in the repo. "Head" = read and checked by the Head of Economics in the file. "Agent" = read by a research agent; check it again before a new use.

## Files of this folder
- `sites.csv`: one row for each site (country, province, town, site, operator, owners, product, capacity, output, status, source, class). "e" after a capacity is a USGS estimate. "not found" = no source of this run gave the value.
- `events.csv`: one row for each act (date of the act, date of effect, who, type, tonnes in the act, text, address, class).

## Sources
| Source | Address | Used for | Read by | Terms |
|---|---|---|---|---|
| USGS Mineral Commodity Summaries 2026, cobalt | https://pubs.usgs.gov/periodicals/mcs2026/mcs2026-cobalt.pdf | Table 1; the 73% of the DRC | Head | US public domain |
| USGS Minerals Yearbook 2022, Congo (Kinshasa), Table 2 | https://pubs.usgs.gov/myb/vol3/2022/myb3-2022-congo-kinshasa.pdf | Places, owners and capacity of the DRC sites | Head | US public domain |
| USGS Minerals Yearbook 2023, cobalt, refinery table | https://pubs.usgs.gov/myb/vol1/2023/myb1-2023-cobalt.pdf | Refined cobalt by country, 2023 | Head | US public domain |
| USGS country chapters (Indonesia, Australia, Philippines, Cuba, Papua New Guinea, Türkiye, Russia) | pubs.usgs.gov/myb/vol3 | Places, owners and capacity outside the DRC | Agent | US public domain |
| DRC, CTCPM, Statistiques minières, third quarter of 2026 | https://ctcpm.cd/download/18 | Table 8 (exports by company and month) and Table 14 (destination): our sums only | Head | "Tous droits réservés": sums and cited numbers, no copy of a table (Quality and Risk, 2026-12-22) |
| DRC, CTCPM, year 2025 | https://ctcpm.cd/download/2 | 44,333 t of contained cobalt exported in 2025 | Head | The same |
| Glencore, production report 2025 | https://www.glencore.com/.rest/api/v1/documents/static/a8114247-02e8-4bd8-bc04-81f411ba631c/GLEN_2025-FY-Production-Report.pdf | KCC 22.9 kt, Mutanda 10.6 kt, Murrin Murrin 2.2 kt; cobalt above the quota stays in the country | Head | Cited numbers |
| CMOC, annual report 2025 (HKEX) | https://www1.hkexnews.hk/listedco/listconews/sehk/2026/0401/2026040101682.pdf | 117,549 t of cobalt; CMOC Kisanfu 71.25% | Head | Cited numbers |
| ERG Africa, review 2025 | https://www.ergafrica.com/wp-content/uploads/SD_Review_2025_fin_ENG.pdf | Metalkol 5.7 kt in 2025, 19.0 kt in 2024 | Agent | Cited numbers |
| Jinchuan International, annual report 2025 | https://iis.aastocks.com/20260526/12170005-0.PDF | Ruashi 130 t, Musonoi 955 t | Agent | Cited numbers |
| China Nonferrous Mining, annual report 2025 (HKEX) | https://www1.hkexnews.hk/listedco/listconews/sehk/2026/0325/2026032500043.pdf | Kambove 528 t | Agent | Cited numbers |
| Lygend, Nickel Industries, Huayou, Sherritt, Managem reports | addresses in the agent file; see `sites.csv` | Table 3 | Agent | Cited numbers |
| Cobalt Institute, Cobalt Market Report 2025 | https://www.cobaltinstitute.org/wp-content/uploads/2026/05/Cobalt-Market-Report-2025.pdf | Two cited facts only: China 79% of refined cobalt in 2025; the buying right of EGC | Agent | "No part of the Site may be reproduced in any form without our prior consent": cite only, no table |
| ARECOMS acts | addresses in `events.csv` | Table 7 and Table 8 | Agent; the stop of 2026-11-30 also by the Head at https://acp.cd/economie/la-rdc-suspend-la-commercialisation-du-cobalt-des-le-30-novembre-2026/ | Public acts; copies on third-party sites (the ARECOMS site did not answer) |

## Checks by the Head
- CTCPM Table 8: all 22 operator rows typed from the file text; each row sum (9 months) and each column sum (two provinces and the total) agrees with the printed totals within 0.05 t.
- CTCPM Table 14: 66 lines of cobalt hydroxide; sum 75,894.07 t of product. One line has a damaged destination in the file text (135.88 t); it is read as China.
- The quota of Glencore for 2026: 12 x (1,110 + 460) = 18,840 t; Glencore gives 18.8 kt in its own report.
- The date of the act that ended the first stop: 2025-09-20 (decision 004/ARECOMS/2025); in effect 2025-09-21.

## Access with no key (step 4 of the order of the Head of Staff)
- UN Comtrade: the public preview address answers with no key (one period for each call). Tested for the codes 810520, 260500 and 282200. Rows stay out of this repo (terms: internal use).
- US Census Bureau trade API: a call with no key is sent to a "missing key" page. The US monthly rows are in Comtrade.

## The cost of the pass on the DRC tables (estimates, not measured)
- The pass of this run (Table 8 and Table 14, typed and checked by sums): about 5 to 10 USD of session cost, each quarter.
- A reader of the PDF tables in Rust with a fixture test: about one session (40 to 60 USD), and a repair when the layout of the report changes.
- Reading: the pass costs less than the reader for about 2 years of one commodity. The reader gains value with a second commodity of the same report (copper, zinc, tin).
