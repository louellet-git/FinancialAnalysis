# E7.S6, the supply map: design page (pilot: cobalt)

Head of Economics (`louellet-git`), 2026-12-22. Ticket `T-20261222-e7-supply-map-design` (epic E7, story S6). Status: design for the gate of Quality and Risk. No reader is built before the gate. No price return was computed for this page; one agent read the IMF price series to count its months, and it reported the dates of the extremes (section 5 says what this does to the test).

Owner word, 2026-12-22: "So do we know what drives the price of say cobalt? I wan to know which countries, which cities within which countries, which mines, ideally we trace kg's moving. Across commodities and items in general".

**The answer.** Yes for the map, in part for the kilograms, and only weakly for "what drives the price".
- From free sources we can show cobalt from the mine to the importing country: the country, the province and the town of each mine site, the operator and its owners, the kilograms that each operator of the Democratic Republic of the Congo (DRC) exports each month, the country of destination, and the kilograms between each pair of countries each month for the trade codes of cobalt.
- The free map stops before one shipment: no ship, no container, no buyer company, no port for a cargo outside the USA. That data is sold, and the owner word "no purchase of data" stands.
- A test of what moved the price can find only a very large effect, because the large supply events are few. The map is an explanation with sources and with shares of world supply. It is not a forecast.

All source facts were read on 2026-12-22 by three research agents at the addresses in the tables; the Head of Economics checked the two facts in bold in the files. A fact that was not read at its primary source is marked "secondary".

## 1. The levels of the map and their sources

**Table 1: One row for each level.** See the column "Copy in a public repo": it decides where a value can be stored.

| Level | Source (free) | What it gives for cobalt | Period, delay | Copy in a public repo |
|---|---|---|---|---|
| Country, mine output | USGS Mineral Commodity Summaries 2026 (cobalt chapter); USGS Data Series 140; USGS Minerals Yearbook | Mine output and reserves by country, tonnes of contained cobalt. 2025 estimate: **DRC 230,000 t of a world total of 310,000 t (73%)**, Indonesia 44,000 t (14%). World series from 1901. Refinery output by country in the Yearbook | Yearly; 2 months (Summaries), 2 years or more (Yearbook) | Yes (US public domain) |
| DRC operator and month | DRC Ministry of Mines, CTCPM, "Statistiques minières" (ctcpm.cd) | **Table 8: exports of cobalt hydroxide by company and month, in tonnes of product and of contained metal**; Table 14: exporter, product, country of destination; production by company (partial) | Quarterly, cumulative; latest: January to September 2026; yearly files 2003 to 2025 | Unclear ("Tous droits réservés"): numbers with the citation, no copy of the file |
| Country pair and month | UN Comtrade | Monthly, reporter by partner, 6-digit code, net weight in kg. The DRC reports months only for 2015 to 2022; China to 2024-12 on the read date | From 2010 or earlier by reporter; delay 2 to 24 months | Limited: "internal use only"; a public copy only as a small table or as a computed indicator |
| Country pair and month, Europe | Eurostat Comext (DS-045409) | Monthly, EU country by partner, 8-digit code, quantity in 100 kg | From 1988; about 46 days | Yes, with the source named |
| Country pair, month and port, USA | US Census Bureau trade API | Monthly, 10-digit code, by country, by customs district and port; kg | From 2010; 35 to 40 days | Yes (a notice is required) |
| Other importers | Japan Customs (permitted with the source); Korea (terms not read); South Africa SARS (no redistribution) | Monthly by code and country | - | Japan yes; the others no or not read |
| Mine site and operator | USGS country chapters 2024 (DRC, Indonesia): the table of facilities | Company, owners and shares, mine, location, capacity | Yearly; about 20 months | Yes (mostly public domain) |
| Operator output | Company reports: CMOC (Tenke Fungurume, Kisanfu), Glencore (KCC, Mutanda, by asset), CNMC, Jinchuan, MMG (quarterly); ERG (yearly) | Tonnes of cobalt produced, and sold for some | Quarterly | Numbers with the citation |
| Refining and demand | USGS Yearbook (refinery by country and form); Cobalt Institute market report 2025 | China 79% of refined output in 2025; demand by use (the report's numbers) | Yearly | USGS yes; Cobalt Institute no (cite only) |
| Export route | EITI report on the Lobito corridor (2026) | The ports of the copper belt: Durban, Dar es Salaam, Walvis Bay, Beira, Lobito (text, no tonnes by port) | - | Cite only |
| Events | The regulator ARECOMS, CTCPM, USGS, company reports | A dated list (section 4) | As they occur | Our own list, each row with its source |
| Price | IMF Primary Commodity Prices, series `G001.PCOBA.USD.M` (LME, metal of 99.8%) | Monthly average, 1992-01 to 2026-11, 419 months, no gap | Monthly | Stricter than uranium (the price is LME material; the LME terms were not read): read at each run for our own analysis, no copy, and no price level and no price series on a public page |

**The trade codes** (WCO HS 2022; US and EU lines read). Specific to cobalt at 6 digits: 2605.00 (ores and concentrates), 8105.20 (mattes and other intermediates, unwrought metal, powders; the hydroxide of the DRC moves under this heading in China's data, secondary), 8105.30, 8105.90, 2822.00 (oxides and hydroxides). Not specific at 6 digits, so a national 8-digit or 10-digit line is needed: chlorides (2827.39), sulphates (2833.29), carbonates (2836.99), acetates (2915.29). The nickel-cobalt product of Indonesia (mixed hydroxide precipitate) is in 7501.20 or in other codes by country, with the nickel.

## 2. Where the free map stops

**Table 2: What the owner asked and what a free source cannot give.** See the last column.

| Asked | Free answer | What is missing, and why |
|---|---|---|
| Which countries | Complete: output, exports and imports by country | - |
| Which cities | The town of each mine site and plant (for example Kolwezi, Fungurume, Lubumbashi, Kakanda), and the corridor ports | The city of one cargo. Only the USA gives a port, and the USA imports about 14,000 t of a world output of 310,000 t (USGS) |
| Which mines | The site, the operator and the owners; exports by operator and month for the DRC | Output by mine where an operator reports only a group total (CMOC); artisanal supply (not in company reports) |
| Kilograms that move | By operator and month out of the DRC; by country pair and month for each reporter | One shipment, its ship and its buyer: bills of lading are sold (for example ImportGenius from 229 USD a month; S&P Panjiva; the US manifest data is sold by US Customs). The history of ship positions is sold (MarineTraffic, VesselFinder) |
| The newest months into China | To 2024-12 from Comtrade | The site of China Customs refused a program (HTTP 412), and its terms were not read. The DRC tables give the same flow from the exporter side, to 2026-09 |
| The price that the DRC gets | The LME metal price (IMF) | The price of hydroxide is sold (Fastmarkets) |
| Contained cobalt in each flow | Given by the DRC tables and by one US line | Customs give the weight of the product. Hydroxide holds about 29% to 43% cobalt (DRC Table 8). Each other code needs an assumed grade, with an assumption record |

## 3. The design: three tables, and one file for each commodity

The map is three tables with the same columns for each commodity. A new commodity then needs a small file, not a new reader.

| Table | Columns | Filled by |
|---|---|---|
| `flows` | month, reporter, partner, direction, code, kg, kg of contained metal (with its grade), source, read date | The trade readers by code (Comtrade, Eurostat, US Census): the same code for each commodity. The DRC tables: one reader for all DRC minerals (copper, cobalt, zinc, tin, lithium, gold are in the same report) |
| `sites` | commodity, country, province, town, site, operator, owners, capacity, product, source, date | A pass of an agent on the USGS country chapters and the company reports, once a year |
| `events` | date, commodity, country, type (ban, quota, tax, closure, start, strike, accident), tonnes affected, share of world output, text, source, primary or secondary | A pass of an agent each month; each row needs a source |

The file of a commodity names: its codes with a grade for each, its price series, its main countries, and its site and event rows. One command (working name `fa macro supply cobalt`) prints: the shares of world output by country and by operator, the flows of the last months, the events beside the price, and the date of each source. Storage follows Table 1: public-domain data in the store; Comtrade rows in the private store only; the DRC report read at each run or kept as cited numbers; the IMF price read at each run (one request for one series, which is not a bulk download), with no copy.

The rule for the price on a public page (gate of Quality and Risk, 2026-12-22): the cobalt price is LME material, and the IMF terms send the user to the third-party owner for permission. The LME terms were not read. Thus the command can print the price on the terminal for our own analysis, but a page, a commit or a ticket of this repo shows no price level and no price series. A public page shows only test statistics: counts, p values, and the sign and the size of a mean change in percent. More than this needs a read of the LME terms first.

The same design can serve uranium and gold (story E7.S4 of the heads of `merlan1996`), if they want it.

## 4. The events that we have now (the start of the list)

Each row was read on 2026-12-22. The list is not complete before 2025. The list with each act read at its source is on the page `2026-12-22-cobalt-supply-map.md` (Table 7) and in `data/e7-cobalt-map-2026-12-22/events.csv`; that list is correct where the two differ.

| Date | Event | Source |
|---|---|---|
| 2025-02-22 | The DRC suspends cobalt exports for four months | CTCPM yearly report 2025; CMOC annual report 2025 (it gives 21 February) |
| 2025-06-21 | The suspension is extended by three months | CMOC annual report 2025 |
| 2025-09-20 (in effect 2025-09-21; corrected) | Quotas from 16 October: 18,125 t for the rest of 2025, and up to 96,600 t a year for 2026 and 2027 | USGS Mineral Commodity Summaries 2026 (checked); the regulator's own text: not read |
| 2025-10-16 | The ban ends. Exports of 2025: 44,333 t of contained cobalt | CTCPM yearly report 2025 |
| 2026-03 and 2026-06 | Rules on the use and the loss of quotas that were not shipped | Reuters by Kitco: secondary |
| 2026, January to September | Exports: 61,440.86 t of contained cobalt (checked) | CTCPM report of the third quarter, Table 7 |
| 2026-11-30 | All cobalt exports are suspended again until a new decision | The state news agency ACP, 2026-11-24, which quotes the notice: secondary |

## 5. The test, fixed before any build

This is a test of an explanation. It is not a trading idea, so it has no edge and nobody "pays". The fields of the entry form of row A1 are given where they apply.

**T1, the events (the main test).** Question: after an act that cuts or frees supply, does the price move in the expected direction more than in other months?
- An event enters only if a government or an operator announced it, a primary source dates it, and the source gives the tonnes, which must be 5% or more of the world mine output of that year. Events within 6 months of each other are one episode; the first date counts. The list is closed and merged before the price is read around any event.
- Outcome: the log change of the IMF monthly price from the month before the event to 3 months after it, with a plus sign for a cut and a minus sign for a release.
- Test: the mean of the signed outcomes against the same statistic for 10,000 draws of random months (seed 20261222). The test is one-sided, because the event sets the sign of the effect (a cut of supply, a rise of price). Words: "consistent with an effect of the events" only if the one-sided p is below 0.05.
- Power, before the data. Let k be the count of episodes and s the standard deviation of a 4-month log change. The smallest mean effect that the test finds with 80% power is about 2.49 x s / sqrt(k) (2.49 = 1.645 + 0.842: one-sided at 5%, power 0.8). We assume s = 0.20 (not measured; the run prints the measured value from the months before the first episode). Then k = 3 finds only 0.29 (a price move of about 33%), k = 5 finds 0.22, k = 8 finds 0.18. We know 2 episodes from 2025 and 2026 now. The build looks for the earlier ones (1992 to 2024) in the USGS yearly chapters.
- The limit that decides the reading: the episode of 2025 is seen. The USGS text itself links the ban to a sharp price rise, and the agent that counted the months reported the date of the largest monthly changes. So T1 is not blind. A pass is a description with a placebo value. If k is below 3, the verdict is "not decided", and the page shows the events with their tonnes and no test (and no price, by the rule of section 3).

**Amendment 1 of the entry rule of T1 (2026-12-22, after the events list was known).**
- Why. The acts were read at their sources for the page `2026-12-22-cobalt-supply-map.md` (Table 7). No act of the DRC regulator that stops exports gives tonnes. The rule as written ("the source gives the tonnes") excludes the two stops of all exports (2025-02-22 and 2026-11-30) and keeps only the quota act of 2025-09-20 (18,125 t), which is a release. A test of supply acts that excludes the two largest acts does not answer the question.
- What is known at the time of this change. The dates and the content of the acts of 2025 and 2026 are known. The episode of 2025 was already seen (the limit below). The head did not read the price around the two stops, and no return was computed. The change is in the rule that gives tonnes to an act; it does not move a date, a window or a threshold.
- The changed rule. An event enters only if (1) a government or an operator announced it; (2) the act or a copy of the act (the signed text or its scan) dates it; a press report alone is not sufficient; (3) its tonnes are 5% or more of the world mine output of that year (USGS). The tonnes of an event are (a) the number in the act; or (b) for an act that stops all exports of a country or all output of a site and gives no number: the contained cobalt that the country exported, or that the site produced, in the 12 months before the month of the act.
- The one source for (b), fixed now. For a country: the export statistics of its ministry (for the DRC: CTCPM, "Statistiques minières", the monthly table of exports of contained cobalt). For a site: the reports of its operator. If no monthly numbers exist: the calendar year before the act. No other source is used for (b). An act with no number that is not a stop of all exports or of all output (an extension, a change of the validity of a quota) does not enter by itself.
- A missing month in (b). A month that the source has not published is named and is not filled. The sum says how many months it has ("11 of 12 months"). The event counts only if the sum of the months that exist is above the threshold. Thus a missing month can make an event smaller, but it cannot add an event. The same rule applies to each later event.
- An episode that was seen. T1 is reported two ways: with the episode of 2025 and without it. The price direction of that episode was seen before its entry (the USGS text links the ban to a price rise). An episode of that type cannot be the third episode that changes "not decided" into a verdict: the verdict needs 3 or more episodes whose price direction was not seen before their entry.
- The month of an event is the month in which the act was made public. The other parts of T1 do not change: episodes of 6 months, the first date and its sign count, the window, the seed, the threshold, "not decided" below 3 episodes.
- What the changed rule gives now. The stop of 2025-02-22: the DRC exported 190,171 t in February 2024 to January 2025 (CTCPM yearly report 2025, Table 6; our sum), which is 61% of the world mine output of 2025. The acts of 2025-06-21 and 2025-09-20 are in the same episode. The stop made public on 2026-11-23: the exports of the 12 months before (November 2025 to October 2026) are 61,849 t for 11 of 12 months (October 2026 is not published); that is above 5% of the world. So k = 2, and 1 of the 2 episodes was seen. The verdict stays "not decided" unless the search of 1992 to 2024 finds episodes that were not seen. The second episode is clean: its month is November 2026, its window is October 2026 to February 2027, and the price of February 2027 comes in March 2027.

**State of the entry list of T1 (2026-12-22).** The acts of 1992 to 2024 were searched by supply words, with no price. The list with each decision is in `data/e7-cobalt-map-2026-12-22/t1-episodes.md`. Four episodes enter: the restart of KCC (made public 2017-12-11, release, 8.6% of world output), the stop of Mutanda (2019-08-07, cut, 17.6%), the stop of DRC exports of 2025-02-22 (cut) and the stop made public on 2026-11-23 (cut). Six candidates are open, because their act was not read. Only the episode of 2026-11 is "not seen": the head is a language model with general knowledge of the cobalt price path to about 2025, and it wrote Amendment 1 with that knowledge. Thus T1 cannot give a verdict from this history. It stays a description, and the code of the test is not built now. The first clean outcome comes in March 2027.

**T2, the flows (reported, it decides nothing).** The 3-month log change of the DRC exports in contained cobalt (CTCPM, monthly) against the price change of the next 3 months, on quarters that do not overlap. Expected sign: negative. With n quarters, the smallest correlation that is found with 80% power is about 2.49 / sqrt(n): 0.39 for 40 quarters, 0.47 for 28. Exports also answer to the price, so a link in either direction is not a cause. T2 runs only if n is 28 or more.

**Entry fields (row A1).** Why a link can exist: the DRC has 73% of mine output and three operators have most of it, so one act moves a large share of supply. Target effect: section T1. Power: above; low. Cost of the test: one run after the tables exist. Trial count: 2 (T1, T2). Prior variants: none run.

**What the map is good for if the tests do not decide.** For each event, the map gives the tonnes and the share of world supply that it touches (for example: a stop of DRC exports touches about 73% of mine output; one operator, CMOC, reported 117,549 t for 2025, which is 38% of the USGS world total). That is a measured size of the cause, with its source. It says nothing about the direction of the price after the event.

## 6. Cost and order of the build

Estimates from the cost of the sessions of this month; they are not measured.

| Step | Who | Build | Upkeep |
|---|---|---|---|
| 1. The DRC tables (Table 8 and Table 14 into `flows`), cobalt first | Technology (a reader of the PDF tables), with a check by hand of one quarter | 1 session | Each quarter: one run, no agent if the layout is stable |
| 2. The trade readers by code: Eurostat (no key), US Census (free key), Comtrade (free key) | Technology | 1 to 2 sessions | The store run, no agent |
| 3. `sites` and `events` for cobalt, with sources; the grades and their assumption records | Economics; Fundamental Research for the operator reports | 1 to 2 sessions | One short pass of an agent each month (events) and each year (sites) |
| 4. The command, tests T1 and T2, the results page | Economics; Quality and Risk is the gate | 1 session | - |
| Total | | About 5 sessions; about 200 to 300 USD at list price | About 10 to 20 USD a month |

A second commodity needs step 3 and a small file only.

**Asks for the owner (no purchase):** two free registrations with an e-mail address, one key each: UN Comtrade and the US Census Bureau. The keys go through the secure form, not a file. Without them, steps 1 and the Eurostat reader still run.

## 7. Limits

| Limit | Effect | Owner |
|---|---|---|
| The newest flows into China come only from the DRC side | No second source for 2025 and 2026 until China's months reach Comtrade | Technology |
| Customs give product weight; the grade is assumed outside the DRC tables | The contained cobalt of a flow has an error of the grade | Economics (assumption records) |
| An exporter can name the transit country as the partner; an importer names the origin | The two sides of one flow do not match; the map shows both and does not net them | Economics |
| The DRC production table is partial (the report says so); artisanal supply is in no company report | Use the export tables; state the gap | Economics |
| Sources disagree: world mine output of 2025 is 310,000 t (USGS) and 270,000 t (Cobalt Institute) | Each share names its source | Economics |
| The price is the metal on the LME; it has runs of flat months (secondary: the agent's count) and a probable change of source before 2003 | A flat month weakens the event test; the run prints the flat months | Economics |
| Terms: Comtrade is for internal use; the DRC report has all rights reserved; the Cobalt Institute report cannot be copied | Private store or cited numbers only; Quality and Risk confirms the class of each source before the first read | Quality and Risk |
| Facts marked secondary (the events of 2026, China's code for hydroxide) | Each is read at its source before the build uses it | Economics |
| The history is seen | T1 is a description; no direction is claimed (the limit of E7 after JST and M6) | Quality and Risk |

Sources: each address, its read date and the quote of its terms are in `analysis/macro/data/e7-supply-map-2026-12-22/sources.md`. USGS Mineral Commodity Summaries 2026, cobalt; CTCPM, Statistiques minières, third quarter of 2026 and year 2025; UN Comtrade policy on data use; Eurostat copyright notice; US Census Bureau international trade API terms; IMF Primary Commodity Prices; Cobalt Institute, Cobalt Market Report 2025; CMOC annual report 2025; EITI Lobito corridor report 2026.
