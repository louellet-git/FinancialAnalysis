# The event test T1: the entry list, state of 2026-12-22

For the design page `analysis/macro/2026-12-22-e7-supply-map-design.md`, section 5, with Amendment 1. Ticket `T-20261222-e7-s6-episodes`. No price is in this file, and no price was read for it.

## How the list was made
- One research agent searched the USGS Minerals Yearbook cobalt chapters of 1994 to 2023 (not 2011, 2014, 2016, 2024) and the operator announcements, by supply words only (ban, suspension, quota, closure, care and maintenance, restart, start, force majeure, strike, stockpile sale). Its brief did not permit a search by price or a report of a price. It said that some pages showed price text; it did not record it.
- The head applied the entry rule to each candidate as it is written. Each decision is in the tables below, so that a reader can check it.
- World mine output: USGS Data Series 140, cobalt, and the Mineral Commodity Summaries.

## What "not seen" means here (a limit that decides the reading)
The head is a language model. It has general knowledge of the path of the cobalt price to about 2025 from its training. It wrote Amendment 1 on 2026-12-22 with that knowledge. Thus no episode before 2026 is "not seen" in the sense of the gate (condition 1 of Quality and Risk on Amendment 1), although no price was read for this work. Only the stop made public on 2026-11-23 is clean.

## Table A: The acts that enter
| Made public | Act | Sign | Tonnes, and how | Share of world mine output | Source class | Seen |
|---|---|---|---|---|---|---|
| 2017-12-11 | Katanga Mining (Glencore) restarts the Kamoto plant (KCC), DRC | Release | 11,000 t: (a) the 2018 output that the announcement gives | 8.6% of 128,000 t (2017) | Copy of the act (newswire; read by the agent, the page refused the head) | Yes (general knowledge) |
| 2019-08-07 | Glencore: Mutanda goes to care and maintenance at the end of 2019, DRC | Cut | 27,300 t: (b) the output of 2018, Glencore reports (read by the agent) | 17.6% of 155,000 t (2019) | Primary: Glencore half-year report 2019 (the act was read by the head) | Yes (general knowledge) |
| 2025-02-22 | ARECOMS stops all cobalt exports of the DRC (one episode with the acts of 2025-06-21 and 2025-09-20) | Cut | 190,171 t: (b) exports of February 2024 to January 2025, CTCPM | 61% of 310,000 t (2025) | Copy of the act | Yes (the USGS text) |
| 2026-11-23 | ARECOMS stops all cobalt exports of the DRC from 2026-11-30 | Cut | 61,849 t for 11 of 12 months: (b) exports of November 2025 to October 2026, CTCPM (October 2026 is not published) | above 5% of 310,000 t (the 2026 world number is not published) | Copy of the act | No. Window: October 2026 to February 2027 |

Count: k = 4 episodes; 1 was not seen.

## Table B: The candidates that do not enter, with the reason
| Date | Candidate | Reason |
|---|---|---|
| 2018-11-06 | Katanga Mining stops the export and sale of KCC cobalt | The act gives a number: 1,472 t (1.0% of the world). Rule (a) applies, so rule (b) does not. Below 5% |
| 1993 to 2003 | Yearly sale plans of the US National Defense Stockpile (about 1,700 to 2,700 t a year; 5% to 12% of the world in those years) | No act was read (USGS text only). Also the rule does not say if a plan for many years is one act or one act for each year. Open |
| 1996-09 | US law that adds a disposal quantity of cobalt | The law was not read. Open |
| 2021-06 | Glencore restarts Mutanda | The announcement was not read (the page refused). A restart with no number is not in rule (b). Open |
| 2022-07 | A court-appointed administrator stops the exports of Tenke Fungurume | The act was not read (press only). Open |
| 2023-04-19 | CMOC and Gécamines agree; the stop of Tenke Fungurume ends | The filing gives no tonnes and does not state the restart. A restart with no number is not in rule (b) |
| 2018 and 2023 | New production: Metalkol (end of 2018), Kisanfu (2023) | No announcement was read. Open |
| Other | US sales stop and restart 2005 to 2006; DRC bans on ore and concentrate exports 2007, 2008, 2013; Falconbridge 2000; Inco 2003; KCC 2015; China reserve purchases 2015, 2020, 2023; Boss Mining 2019 to 2023 | Below 5%, or no tonnes found |

"Open" means: the list is not closed for this candidate. Before a test, each open candidate gets one read of its act, and the rule decides. The list is closed and merged before the price is read around any event.

## What this gives
- T1 cannot give a verdict now, and it cannot give one from the history that we have: a verdict needs 3 or more episodes that were not seen, and the acts before 2026 are seen.
- The first clean outcome (the stop of 2026-11) comes in March 2027. Two more clean episodes are necessary after that.
- Thus the code of the test is not worth its cost now. The map and the events list are the product. The command, when it is built, prints the events with their tonnes and the words "not decided".
