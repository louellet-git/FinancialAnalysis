# E7.S6 supply map (cobalt): the sources that were read

Read on 2026-12-22 by three research agents of the Head of Economics (`louellet-git`), for the design page `analysis/macro/2026-12-22-e7-supply-map-design.md`. "Fetch" means read through a fetch tool: check a quote again before a build uses it. No data file is in the repo.

## Price
| Source | Address | What was read | Terms (quote) |
|---|---|---|---|
| IMF PCPS, data API | https://api.imf.org/external/sdmx/2.1/data/PCPS/G001.PCOBA.USD.M | One request: 1992-M01 to 2026-M11, 419 months, no gap | "Users may download, extract, copy, create derivative works, publish, distribute, and use Data obtained from IMF Sites subject to these conditions:" the Data must show the IMF as the source (form: "Source: International Monetary Fund, Database Name, <link to the dataset>"), and a material change of the Data must be stated with the source. Uses that need written permission include "Copying or downloading IMF Content in any systematic way." "The IMF prohibits bulk download of information by automated technology without explicit permission". Third-party material: "For material not attributed to the IMF, users should obtain permission directly from the respective third-party copyright holder." (https://www.imf.org/en/about/copyright-and-terms; read again 2026-12-22 after the gate of Quality and Risk). Our use: one request for one series at each run and no stored copy; this is not a bulk download and not a systematic copy. The cobalt price is LME material and the LME terms were not read (HTTP 403). Thus the class is stricter than for uranium: read at each run for our own analysis, no copy, and no price level and no price series on a public page; a public page shows only test statistics (counts, p values, the sign and the size of a mean change in percent). More than this needs a read of the LME terms first |
| IMF PCPS, Excel | https://www.imf.org/-/media/files/research/commodityprices/monthly/external-data.xlsx | Column PCOBA: "Cobalt, minimum 99.80% purity, LME spot price, USD/ton"; 1981M1 to 2026M8 | The same |
| World Bank Pink Sheet | https://www.worldbank.org/en/research/commodity-markets | No cobalt series | Not read |
| FRED | https://fred.stlouisfed.org/searchresults/?st=cobalt | No cobalt series | - |
| Fastmarkets | https://www.fastmarkets.com/metals-and-mining/battery-raw-materials/cobalt/cobalt-prices/ | Paid ("Get a subscription quote") | No copy |
| LME | https://www.lme.com/en/metals/ev/lme-cobalt | Blocked (HTTP 403); not read | Not read |

## Trade flows
| Source | Address | What was read | Terms (quote) |
|---|---|---|---|
| UN Comtrade | https://uncomtrade.org/docs/policy-on-comtrade-data-use/ ; /docs/re-dissemination-of-data/ ; /docs/subscriptions/ ; https://comtradeapi.un.org/public/v1/getDA/C/M/HS | Monthly, reporter by partner, HS6, net weight kg. DRC months 2015-01 to 2022-12; China months to 2024-12. Probe: China imports from the DRC, 810520, 2024-12 = 53,222,989 kg | "UN Comtrade data are provided for internal use only and may not be re-disseminated in any form without UNSD's permission." Limited amounts in a few tables or graphs need no permission; a free extraction of "up to 100,000" records; cite "Source: UN Comtrade" |
| Eurostat Comext DS-045409 | https://ec.europa.eu/eurostat/help/copyright-notice ; https://ec.europa.eu/eurostat/cache/metadata/en/ext_go_detail_sims.htm | Monthly from January 1988; HS2-4-6 and CN8; QUANTITY_IN_100KG; about 46 days | Reuse "for commercial or non-commercial purposes is authorised provided the source is acknowledged." |
| US Census trade API | https://www.census.gov/data/developers/data-sets/international-trade.html ; https://www.census.gov/data/developers/about/terms-of-service.html | Monthly from January 2010; HS10 by country and district; port at HS6; a free key | Notice: "This product uses the Census Bureau Data API but is not endorsed or certified by the Census Bureau." US government work (17 USC 105) |
| China Customs | http://stats.customs.gov.cn/indexEn | HTTP 412 with a script challenge; not read | Terms not read |
| Japan Customs | https://www.customs.go.jp/copyright_e.htm ; https://www.customs.go.jp/toukei/srch/indexe.htm | Monthly by commodity and country | "Public Data License (Version 1.0:PDL1.0) applies unless any rights are indicated." |
| South Africa SARS | https://tools.sars.gov.za/tradestatsportal/data_download.aspx ; https://www.sars.gov.za/terms-and-conditions/ | Monthly by tariff, origin, destination, office | "No further reproduction or any form of distribution of the material and content is allowed." |
| Codes | WCO HS 2022 (chapters 28, 81); https://hts.usitc.gov ; the CN8 labels of the Comext API | 2605.00, 8105.20/.30/.90, 2822.00 specific; 2827.39, 2833.29, 2836.99, 2915.29, 7501.20 not specific at 6 digits | - |

## Production, sites, events
| Source | Address | What was read | Terms (quote) |
|---|---|---|---|
| USGS Mineral Commodity Summaries 2026, cobalt | https://pubs.usgs.gov/periodicals/mcs2026/mcs2026-cobalt.pdf | Mine output 2024 and 2025e by country (DRC 226,000 and 230,000 t; Indonesia 35,000 and 44,000 t; world 302,000 and 310,000 t); the DRC ban and the quotas of 18,125 t and 96,600 t; US imports | "USGS-authored or produced data and information are considered to be in the U.S. Public Domain." |
| USGS Data Series 140, cobalt | https://www.usgs.gov/media/files/cobalt-historical-statistics-data-series-140 | World mine output from 1901 | Public domain |
| USGS Minerals Yearbook 2023, cobalt; country chapters 2024 | https://pubs.usgs.gov/myb/vol1/2023/myb1-2023-cobalt.pdf ; https://pubs.usgs.gov/myb/vol3/2024/myb3-2024-congo-kinshasa.pdf ; .../myb3-2024-indonesia.pdf | Refinery output by country; the table of facilities (company, owners, location, capacity) | Mostly public domain; "it also may contain copyrighted materials" |
| BGS World Mineral Statistics | https://ogcapi.bgs.ac.uk/collections/world-mineral-statistics | Cobalt mine 1970 to 2024, refined 1972 to 2024 | "You may adapt and use these tables for non-commercial academic and research purposes" |
| DRC, CTCPM, Statistiques minières | https://ctcpm.cd/statistique/pdf ; https://ctcpm.cd/download/18 (third quarter of 2026) ; https://ctcpm.cd/download/2 (year 2025) | Table 8: cobalt hydroxide exports by company and month, product and contained metal (grade 28.54% to 43.27%); Table 14: exporter, product, destination; January to September 2026: 61,440.86 t contained cobalt; 2025: 44,333 t | Footer "Tous droits réservés" |
| DRC, CTCPM data warehouse | https://datawarehouse.ctcpm.cd/exportation/statistique | Exports by operator and year 2010 to 2026; the API needs a token | "L'accès à la plateforme est gratuit"; redistribution not addressed |
| EITI, DRC | https://eiti.org/countries/democratic-republic-congo | Production and exports by commodity; no company production | No licence on the page |
| Cobalt Institute, Cobalt Market Report 2025 (May 2026) | https://www.cobaltinstitute.org/wp-content/uploads/2026/05/Cobalt-Market-Report-2025.pdf | Shares by country and company; China 79% of refined; demand by use | "No part of the Site may be reproduced in any form without our prior consent" |
| Company reports | CMOC annual report 2025 (p. 23, p. 61) and third-quarter report 2026 (HKEX); Glencore production report, third quarter of 2026; ERG Africa annual report 2024; CNMC, Jinchuan, MMG quarterly reports (HKEX) | Cobalt output by company (Glencore by asset); the dates of the DRC measures | Cite only |
| Route | EITI report on the Lobito corridor, 2026 (French, p. 23 and 36); Trafigura release of 2024-08-22 | Durban, Dar es Salaam, Walvis Bay, Beira, Lobito | Cite only |
| Events of 2026 | Reuters by Kitco (2026-03-31, 2026-06-29); the state agency ACP (acp.cd), 2026-11-24 | Quota rules; the suspension from 2026-11-30 | Secondary |

## Paid sources (not used)
ImportGenius (https://www.importgenius.com/pricing : "We do not offer free trials"; from 229 USD a month); S&P Panjiva (https://panjiva.com/); Descartes Datamyne (https://www.datamyne.com/); the US Customs manifest data, 19 CFR 103.31(e) ("may be purchased at the government's production cost"); MarineTraffic and VesselFinder (the history of positions is paid); Benchmark, CRU, Project Blue, Fastmarkets (subscriptions).
