# Free source of estimates, price targets and earnings dates; BEA and BLS keys

Read on 2026-12-23 (UTC). Documentation, price and terms pages only. No data endpoint, no key, no account.

## Answer in 5 lines

1. **Yes, with conditions, for two of the three data kinds.** Consensus EPS and revenue, and the next earnings date: **Business Quant** (first choice) and **Alpha Vantage** (second choice, slow).
2. **Price targets: no free source found.** All sources with a readable plan page put them in a paid plan.
3. **The shared store is the problem.** Business Quant forbids a repository that a person outside the licensed seat can read. Thus: each person has an own account and key, the data stays in a local cache, and nothing goes into the shared store or the public repo.
4. **The owner must:** (a) make a free account at Business Quant (e-mail address; the owner accepts the terms); (b) before use for all S&P 500 companies, ask Business Quant in writing if a local history of about 500 companies on the Free plan is permitted; (c) optional: make a free Alpha Vantage key.
5. **Without an account:** `estimate_next` in the repo already calculates the next earnings date from the 8-K item 2.02 dates. Its error is not measured. The test is below. It gives no estimates and no targets.

## Part A: table

"Est" = EPS and revenue consensus. "PT" = price target. "Date" = next earnings date.

| Candidate | Free plan has | Free limits | Account / key | Storage and sharing | Age of data | Verdict |
|---|---|---|---|---|---|---|
| **Business Quant** | Est: yes (next 8 quarters and 2 years). PT: not found. Date: yes, with the status "confirmed" or "estimated" | 300 calls a day; 0.1 GB a month. Est: 1 ticker and 1 measure a call. Date: 200 tickers a call, or 93 days a call | Account, key | Internal use only. No store that other persons can read. Delete on request after the end | Est: "as new analyst projections are published". Date: field `as_of` | **ONLY-IF**: one account for each person, local cache, no shared store, no public rows, and a written answer on point 4(b) |
| **Alpha Vantage** | Est: yes, with analyst count and revision history. PT: not found in the documentation; Company Overview is "Premium". Date: yes, all companies in 1 call, 3, 6 or 12 months | 25 requests a day | E-mail address, name; the form has a field for an organization | Storage and redistribution: not found. Use must be "private and individual in nature" | Not found | **ONLY-IF**: one key for each person, private use, local cache. About 21 days for the estimates of 503 companies |
| **SEC EDGAR** | Est: no. PT: no. Date: past dates (8-K item 2.02) only | 10 requests a second (from a search snippet) | None; contact text | In use in the repo now | Same day as the filing | **YES** for past dates and for the calculated next date. **NO** for Est and PT |
| **Wikidata** | Est, PT and Date: no data set found (not checked item by item) | - | None | CC0 | - | **NO**: licence is good, data is not there |
| Financial Modeling Prep | Not confirmed for the free plan | 250 requests a day, 500 MB in 30 days (from a search snippet, not read at the source) | Key | Written approval to display or distribute (from a search snippet) | Not read | **NO** for now: the site refused the client (403), terms not read |
| Finnhub | Est: premium. PT: premium. Date: yes ("1 month of historical earnings and new updates") | Free calls a minute: not found at the source; terms name 30 calls a second on top of the plan limit | Key | No sharing of data **or derived results** | Not found | **NO**: the second person could not see a result made with the data |
| Massive (Polygon), Benzinga part | None. Earnings and ratings: $99 a month each | - | Key | Personal use only; no sharing; delete within 30 days after the end | Real time; ratings every 2 hours | **NO**: paid |
| Tiingo | Estimates: not found | 1,000 requests a day; fundamentals only for the DOW 30 (from a search snippet) | Key (the project has one) | Internal and personal use, no redistribution (from a search snippet) | - | **NO**: no data of the three kinds found |
| EODHD | Calendar and trends: "Not included" in Free | 20 calls a day | Key | Personal storage is permitted; no redistribution | - | **NO**: the calendar and the estimates are paid ($59.99 a month, Fundamentals) |
| Twelve Data | Est and PT: Ultra plan. Date: Grow plan | 800 credits a day | Key | Basic: only testing, evaluation or development | - | **NO**: paid |
| API Ninjas | Est: premium. PT: not found. Next date: premium | 3,000 calls a month | Key | "Data caching/storing allowed": No on Free | Daily refresh | **NO**: no next date, no storage |
| Eulerpool | Est and PT: a paid add-on. Date: the site says that calendars are the same on each plan | 1,000 a month, 100 a day | Key (e-mail address) | Caching: "permitted on all paid plans" | PT sample in the documentation is dated 2026-12-18 | **NO**: terms not read (HTTP 410); no caching right on Free found |
| Alpaca corporate actions / news | Corporate actions: no earnings type in the list. News: articles, not a consensus | - | Keys (the project has them) | Personal, noncommercial; no copy to another server (`docs/DATA-SOURCES.md`, read 2026-11-21) | - | **NO**: no data of the three kinds |
| Interactive Brokers | Fundamental data "is not available via the API". Dates: Wall Street Horizon subscription | - | Broker account | Not read | - | **NO**: the date feed costs money (price $49 a month from a search snippet; possibly old) |
| Tradier | Old page of the corporate calendar gives 404; the new API index does not list it | - | Broker account | Not read | - | **NO**: not in the documentation now |
| DoltHub `post-no-preference/earnings` | Dates and EPS estimates (from a search snippet) | - | None found | Licence: not found | Not found | **NO**: origin and licence unknown |
| Hugging Face `edarchimbaud/earnings-forecast-*` | EPS forecasts (from a search snippet, "MIT") | - | - | An MIT label does not prove rights to the data of the origin | - | **NO**: the page that we tried is gone (401/404); origin unknown |
| Company investor-relations calendars | Date: yes, the best source for one company. Est and PT: no | - | None | Each site has own terms; not read | Same day | **ONLY-IF**: a person reads the page by hand for the few companies of a trade. No script for 500 sites |
| Exchange calendars | No free exchange calendar of earnings dates found, other than the Nasdaq page | - | - | - | - | **NO** |
| Yahoo, Nasdaq pages | Not tested | - | - | Automated access forbidden, see quotes | - | **NO** |
| Barchart, Intrinio | Not confirmed as free | - | - | Terms not read | - | **NO** for now: Barchart gave an empty page (HTTP 202); Intrinio labels it "Enterprise" (from a search snippet) |

### Load of the two candidates for 503 companies (calculated)

| Step | Business Quant Free | Alpha Vantage Free |
|---|---|---|
| Estimates, one full read | 503 x 2 measures = 1,006 calls = 4 days | 503 calls = 21 days |
| Next dates, one full read | 3 calls (200 tickers a call) | 1 call |
| Possible rhythm | Estimates once a week; dates each day | Dates each day; estimates once a month, or a short list each week |
| Open point | 0.1 GB a month: the size of an answer is not documented. At 4 full reads a month the mean must stay below about 25 kB | A limit for each minute: not found |

## Part A: quotes

All read 2026-12-23 at the address, unless the text says "snippet". Words from a snippet are as the search tool gave them. They can differ from the page.

**Business Quant.** Terms: https://businessquant.com/terms-of-use ("Last updated 31 July 2026"). Limits: https://businessquant.com/pricing/ . API: https://businessquant.com/docs/api/overview , `/docs/api/estimates`, `/docs/api/earnings-calendar`
- (a) "Programmatic access to the Data is provided through the API, which is included with every plan and is the only authorised means of automated access."
- (b) You must not "store the Data in, or use it to populate, any database, data warehouse, data lake or repository accessible to persons outside your licensed seats".
- (b) End: "cease all use of the Data and, on request, delete or destroy all copies of the Data in your possession or control".
- (b) Documentation: "Store events by ticker and period , not by date , because the date can change."
- (b) Risk: "Extraction or re-utilisation of the whole or a substantial part of the contents of those databases, and repeated extraction of insubstantial parts, are prohibited without our written permission."
- (c) You must not "redistribute, republish, retransmit, resell, sublicense, syndicate, lend or otherwise make the Data available to any person outside the seats covered by your Subscription".
- (c) Permitted: "the incorporation of limited extracts of the Data into your own analytical work product"; "you must attribute it to Business Quant."
- (d) Licence: "during the term of your Subscription, to access the Service and to use the Data for your own internal business, research and analysis purposes." Note: the terms define "Subscription" as a **paid** plan. The Free plan is there so that the Service "can be evaluated before a Subscription is purchased". Thus the right to a permanent use on Free is not clear.
- Keys: "Credentials may be used by one named individual only." No key in a "public code repository". No aggregation of accounts to exceed a limit.
- Free: "Yes, the Analyst Estimates API is free to use." "Yes, the Earnings Calendar API is free to use on every plan, including the Free plan." "Free: the next 8 quarters and 2 years of forward estimates." "300 calls a day on Free (reset at 00:00 UTC)".
- Dates: the field `date_basis` stays after the report "so you can measure how good estimates were". The first origin of the consensus numbers is not named: "Business Quant sources these estimates and updates them as new analyst projections are published."

**Alpha Vantage.** Terms (PDF, no date found in the text): https://www.alphavantage.co/terms_of_service/ . Limits: https://www.alphavantage.co/support/ . API: https://www.alphavantage.co/documentation/
- (a) Not found as a sentence. The service is an API.
- (b) Not found.
- (c) Commercial if "You plan to use or provide information accessed through the Alpha Vantage Platform as part of any type of commercial activity that allows individuals or entities other than User to access information directly or indirectly". A sentence on non-commercial sharing: not found.
- (d) "for personal, non-commercial use, unless you and Alpha Vantage have agreed otherwise in writing". Commercial if the purpose "goes beyond investment analysis, research, testing, monitoring, and any other activities that are private and individual in nature"; if the use is "as or on behalf of a corporation, firm, partnership, trust or any other association and not as an individual"; or if you "are currently employed or have an active affiliation with a financial planning advisor, insurance company, investment advisor, investment bank, money manager" and others. **Each person must check this last point.**
- Limits: "free stock API service covering the majority of our datasets for 25 API requests per day and unlimited API requests for verified open-source or educational projects". The code repo is public, so the owner could ask for the open-source status. The page does not say what "verified" needs.
- Estimates: "This API returns the annual and quarterly EPS and revenue estimates for the company of interest, along with analyst count and revision history." No premium label. Dates: "When no symbol is set, the API endpoint will return the full list of company earnings scheduled." Company Overview: "this is a premium API function".

**SEC EDGAR.** `www.sec.gov` answered 403 to the reader of this search ("Automated access to our sites must comply with SEC.gov's Privacy and Security Policy."). From search snippets, not read at the source: "current max request rate: 10 requests/second"; anyone can "access and download this information for free".
- 8-K item 2.02: results after the fact. Item 7.01: can hold guidance or a date, as free text with no fixed form. NT 10-Q / NT 10-K (Form 12b-25): a late-filing notice, thus a warning flag only. The rule text of these forms was not read; this line is general knowledge.

**Finnhub.** https://finnhub.io/terms-of-service (no date). Plan labels: the API description file https://finnhub.io/static/swagger.json
- "You hereby agree to not redistribute or share access to data or derived results from the data obtained from Finnhub with anyone or any 3rd party without written approval from Finnhub."
- "All plan listed on Finnhub website is strictly for personal use unless explicitly stated otherwise." "All data must be deleted should your subscription to that data ends."
- (a) Not found, other than the call limits.
- Price target: "Premium required." EPS and revenue estimates: "Premium Access Required".

**Financial Modeling Prep.** Site answered 403. From a search snippet, not read at the source: "Customer may not use the Data or Services for any Commercial Use." The repo has a loader with `FMP_API_KEY`. A person must read the terms before a new use.

**Massive.** https://massive.com/legal/market-data-terms-of-service ("Last Updated: November 3, 2026"): licence "to access, download, store and use the Information included in your plan [...] solely for your own personal, non-business and non-commercial use." "This license does not permit you to share Information with anyone else". Price: "$99 /month per dataset" (https://massive.com/pricing).

**EODHD.** https://eodhd.com/financial-apis/terms-conditions (no date): "Non-Professional Users are permitted to store, manipulate, and analyze the data for private, non-commercial purposes." Prohibited: "Selling, reselling, retransmitting, redistributing, displaying, or granting access to the Information or Services". (a) Not found. Plan: "The calendar is part of the Fundamentals Data Feed and All-In-One plans" (calendar page).

**Twelve Data.** https://twelvedata.com/terms ("Last updated: November 28, 2026"): prohibited: "Store or cache Data beyond permitted timeframes specified in the Documentation"; "Use automated tools to exceed API Rate Limits or create excessive load"; "Use Free Tier data for commercial purposes". Pricing page, Basic: "Data may be used internally for testing, evaluation, or development purposes only. The data cannot be displayed to users, shared externally, or used in production systems." Estimates and targets: "available on the Ultra plan (individual)". Earnings calendar: "available on the Grow plan (individual)".

**API Ninjas.** https://api-ninjas.com/tos ("Last Updated: November 4, 2026"): on Free you may NOT "share, distribute, or make available any Output or content from the Services to any third party in any form". (a) Not found. Pricing page: "Data caching/storing allowed", Free: "No". `show_upcoming`: "Premium only".

**Eulerpool.** Plain-language page https://eulerpool.com/financial-data-api/licensing : "Caching to serve your own product (performance, rate-limit efficiency) is permitted on all paid plans." "Building a permanent mirror to avoid API usage, or serving cached data to third parties as a dataset, falls under redistribution." The pricing page sells "Consensus estimates, revisions, and price targets" as an add-on for paid plans. A different page says "All endpoints included" for Free. The two pages disagree.

**Tiingo.** Pages load by script; no text for our reader. From a search snippet, not read at the source: data is for internal and personal use only on Basic and Power accounts, and you may not redistribute the data in any form.

**Interactive Brokers.** https://www.interactivebrokers.com/support/faq/content/obtain-fundamental-data-via-tws-28236450 : "Fundamental data is not available via the API. However, calendar and event data can be retrieved from the Wall Street Horizon Event Calendar. To access this data via the API, it is necessary to have the appropriate API specific subscription."

**Wikidata.** https://www.wikidata.org/wiki/Wikidata:Licensing : "All structured data [...] is released into the public domain under Creative Commons Zero".

**Yahoo.** https://legal.yahoo.com/us/en/yahoo/terms/otos/index.html , section 2(d): you must not "access or collect data, or attempt to access or collect data, from our Services using any automated means, devices, programs, algorithms or methodologies, including but not limited to robots, spiders, scrapers, data mining tools, or data gathering or extraction tools, for any purpose without our express, prior permission."

**Nasdaq.** From search snippets, not read at the source (the site refuses our program; no request made): nasdaq.com/legal bars "any process, whether automated or manual, to capture data or content from the Service"; also "using any robot, spider, or other automatic device, process, or means to access the Nasdaq Company Site". If these words are exact, the old Nasdaq loader was in conflict with them. A person must read the page to confirm.

## Next earnings date without a source

The repo has the method: `estimate_next` in `rust/src/market/earnings_dates.rs`. It takes a past report date plus 364 days and gives no date if the result is more than 100 days away. It labels the result as an estimate.

**Test that measures its error (not run):**
1. Input: `sec_8k_earnings.json` of each S&P 500 company in the store. Use `report_date` and `filed` as two separate runs.
2. Clean first, with fixed rules: keep one event for each fiscal quarter; mark an extra 8-K item 2.02 (a pre-announcement) as noise; count what the rules remove.
3. Walk forward. For each past event E, set "today" to 60, 30, 14 and 7 days before E. Give the method only filings with `filed` before "today". Compare the result with E.
4. Report for each lead time: share with no result; median absolute error; 90th percentile; share exact, within 1, 3 and 7 days; share where the real date is **earlier** than the estimate (the dangerous side for an option trade).
5. Compare three methods: +364 days (now); the same fiscal quarter's lag after quarter end; last lag of any quarter. Select on years before 2024 and report on 2024 and later.
6. Split by fiscal quarter (the fourth is later) and by companies that changed their fiscal year.
7. Use the 90% range, not the point, in each command that asks "is there a report before the option expires?".

A calculated date can never see a date that the company announced. Before a trade, a person reads the investor-relations page.

## Part B: BEA and BLS

### BEA API

| Point | Fact | Address |
|---|---|---|
| Key | Necessary for each use. "Please provide your name (or organization name), a valid email address, and agree to the published terms of service." An organization name is not necessary if a person name is given. A disposable e-mail address is not permitted | https://apps.bea.gov/API/signup/ |
| Limits | "Number of requests per minute (100), and/or Data volume retrieved per minute (100 MB), and/or Errors per minute (30)"; time-out "currently one minute". Without a key: no access | https://apps.bea.gov/api/_pdf/bea_web_service_api_user_guide.pdf (20 April 2026) |
| Use | "You may use the BEA API to develop a service or service to search, display, analyze, retrieve, view and otherwise "get" information from BEA data." | https://apps.bea.gov/API/_pdf/bea_api_tos.pdf |
| Store, republish | No sentence on storage in the API terms. BEA site: "Unless stated otherwise, the information posted on the BEA web site is in the public domain and may be used or reproduced without specific permission." (from a search snippet of the BEA FAQ, not read at the source) | https://bea.gov/help/faq/147 or `/145` (the snippet does not say which) |
| Text to show | "This product uses the Bureau of Economic Analysis (BEA) Data API but is not endorsed or certified by BEA." | API terms, "Attribution" |
| Citation | "Citations are appreciated and appropriate." Form: "Source: U.S. Bureau of Economic Analysis" (snippet) | https://www.bea.gov/help/guidelines-for-citing-bea |
| Change of data | "You may not modify or falsely represent content accessed through the API and still claim the source is the BEA." | API terms |

**Does a key help?** A little. It gives GDP and the PCE prices from the original publisher, with table and line numbers. It gives no payrolls, CPI, real rates, gold or uranium. The API documentation that we read does not show old vintages, so it does not replace ALFRED for a point-in-time test. The FRED path in the repo already covers GDPC1, PCEPI and PCEPILFE. Get the key only if FRED fails or a table is missing there.
**Without a key:** BEA says "Datasets are available to download in CSV, XLS, and/or ZIP Formats." (https://www.bea.gov/open-data). The exact address of the flat file of the national accounts was not found: the page loads by script.

### BLS Public Data API

`www.bls.gov` answered 403 to our reader: "bot activity that doesn't conform to BLS usage policy is prohibited." We stopped there. **All BLS facts below come from search snippets, not read at the source.**

| Point | Version 1, no key | Version 2, free key |
|---|---|---|
| Queries a day | 25 | 500 |
| Series a query | 25 | 50 |
| Years a query | 10 | 20 |
| Needs | Nothing | E-mail address **and** organization name, a captcha; renewal at least once a year |

- Terms (https://www.bls.gov/developers/termsOfService.htm): "Users of the public API should cite the date that data were accessed or retrieved using the API." Users may not "modify or falsely represent content accessed through BLS.gov and still cite the source as BLS.gov".
- Store and republish (https://www.bls.gov/bls/linksite.htm): "You are free to use our public domain material without specific permission, although we do ask that you cite the Bureau of Labor Statistics as the source."
- The full text of the required citation: not found.

**Does a key help?** Hardly. The repo uses version 1 for CPI. Payrolls and CPI are a few series: one or two queries a month, far below 25 a day. The key gives longer history in one query. It gives no GDP, PCE prices, real rates, gold or uranium. Version 1 has a limit for each address, so a shared cloud address can be used up; a key can help with that. A person must know which organization name to give.
**Without a key:** version 1, FRED (PAYEMS, CPIAUCNS), or the bulk files on `download.bls.gov`. A third-party text says that BLS now wants a valid e-mail address in the client name for these files. That needs a decision on which address to send.

### The other macro series
Real rates: Treasury files (no key, in the repo). Gold: World Bank file (no key, in the repo). Uranium: IMF API (no key, in the repo, no copy kept). No BEA or BLS key changes this.

## Refusals (we stopped at each one)

| Who | Answer |
|---|---|
| `site.financialmodelingprep.com` (terms, pricing) | 403 |
| `www.bls.gov` (terms, FAQ) | 403, "Access Denied" |
| `www.sec.gov` (developer, privacy, FAQ, Form 8-K) | 403, "Request Rate Threshold Exceeded" |
| `eulerpool.com/terms-of-service` | 410 |
| `huggingface.co` (data set page) | 401, page text "404" |
| `www.barchart.com` | 202, empty |
| Tiingo, DoltHub, BEA flat-file page, Finnhub pricing | 200, but no text (page loads by script) |

## Not checked
- No real answer of any API: coverage of the 503 companies, quality and age of the numbers, size of an answer, and whether the Free plans give what the pages say.
- The first origin of the Business Quant and Alpha Vantage consensus numbers.
- If Business Quant accepts a permanent use on Free, and if two persons may each hold a Free account for one project.
- Terms at the source of FMP, Tiingo, Eulerpool, SEC, BLS, Nasdaq, Barchart, Intrinio, Tradier, DoltHub, and the market-data terms of Interactive Brokers.
- Terms of the press-release services (Business Wire, PR Newswire, GlobeNewswire), which carry the announced dates.
- Other brokers (Schwab, E*TRADE and others), Zacks, Benzinga direct, Roic.ai, Financial Datasets, StockData.
