# Companies with no model: one decision for each class

Head of Fundamental Research, 2026-12-23. Ticket `T-20261119-evaluator-other-classes`. Count: `mapcheck check --as-of 2026-12-22` on the store 385e6c48e (2,484 tickers with facts).

**Answer.** 197 of the 2,484 tickers have no judgement (status N/A or ERROR). 106 of them are in our three lists (S&P 500, next 500, next 1,000). No class gets a new model now. `fa dcf auto` refuses the N/A tickers with a reason, and that is the
correct result. One class has a working model for a part of its companies: a mine developer with a published mine plan (`fa dcf miner`, NexGen; no backtest).

| Class (template) | Tickers | In our lists | Decision | Reason | Open it again when |
|---|---|---|---|---|---|
| New registrant, no 10-K with values (`new`) | 71 | 68 | No model. Wait for the first 10-K | A history of at least 3 fiscal years is necessary. The prospectus gives 2 or 3 years, and a person must type them. For one company a hand model is possible (ANT) | The owner asks for one name |
| No revenue (`no-revenue`) | 59 | 37 | No model for a drug developer or another company before its first sales | The value is the chance of success of a project. The SEC facts do not have it, and a chance that we choose decides the value | A free source gives project data with dates |
| - of these: mines before production | not counted | - | `fa dcf miner`, one name at a time, with a typed plan | The model exists; a technical report is necessary | The owner asks for one name |
| Foreign filer with IFRS facts (`foreign`) | 23 | 0 | No model | A currency rule is missing, and no name is in our lists. The mapping reads IFRS facts (Cameco, pull request 237) | A name of our lists or of a fund that we study needs it |
| Not in USD (`non-usd`) | 1 | 1 (IMO) | No model | One name. A currency rule for one name does not pay for its test | The same rule as for foreign filers |
| No statement facts (ERROR) | 43 | 0 | No model | The file has no `us-gaap` facts. Many of these are closed-end funds; some are foreign companies | - |
| Regulated utilities (`utility`) | 51, judged | - | The model exists as a labelled screen (`fa dcf utility`). It failed test U3 | `docs/models/utility-excess-return.md` | New years of data |

**Closed-end funds are in the class `new`.** By their names, 15 tickers there are funds (for example PDI, PTY, DNP, HYT). They do not file a 10-K with these values, so to wait does not help. Their decision is the one of the class `fund`: no value from cash flows. The model
refuses them already; only the text of the reason is not exact ("new"). No code change now.

**What I did not check.** I did not look at each of the 197 companies. The three-list count uses the lists of today. No value was calculated.
