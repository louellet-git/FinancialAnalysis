# A-146: variance clock and calendar of the option bots

Updated: 2026-11-30. Commit: not yet made.

## Choice
Time to expiry T is a variance time in years, not calendar time (`rust/src/trading/pricing.rs`):
- 1 trading year = 252 sessions of 390 minutes (09:30 to 16:00, New York time) (`SESSION_MINUTES`, `TRADING_DAYS`, `pricing.rs`).
- One overnight (also a weekend or a holiday weekend) has a weight of 0.25 of a session of 390 minutes
  (`OVERNIGHT_WEIGHT`, `pricing.rs`). So the overnight is 20% of a close-to-close day (0.25 / 1.25).
- The session has a U shape. The first 30 minutes have a weight of 2.0. The last 30 minutes have a weight of 1.5.
  The middle weight is lower. The weights add up to 390 (`OPEN_W`, `CLOSE_W`, `EDGE`, `cum_weight` in `pricing.rs`).
- A close-to-close day is exactly 1/252 (test `variance_clock` in `pricing.rs`).
Calendar (`rust/src/trading/calendar.rs`):
- Sessions are the NYSE sessions: Monday to Friday and not a holiday (`is_holiday`, `session_count`, `session_offset`; finding B3, 2026-11-30).
  The holidays are computed from the NYSE rule for 2005 to 2026: New Year's Day (a Saturday is not observed on the Friday before), Martin Luther King Jr.
  Day, Washington's Birthday, Good Friday, Memorial Day, Juneteenth (from 2022), Independence Day, Labor Day, Thanksgiving, Christmas (a Saturday holiday is
  observed on the Friday, a Sunday holiday on the Monday), and the one-time closes 2007-01-02, 2012-10-29, 2012-10-30, 2018-12-05, 2025-01-09.
  Source: the NYSE page nyse.com/markets/hours-calendars (read 2026-11-30; it lists 2026 to 2028; the 2026 dates are a test). Check: the test
  `holidays_match_the_spy_bar_dates` compares each weekday of 2005 to 2026 with the SPY daily bars of the cache: a day with no bar is a holiday, a day with a bar is not (no difference).
  The function `busday_*` (Monday to Friday only) stays for the dates of test fixtures. The early closes (13:00) are not modelled.
- An option exists only on a listed expiry (`is_listed_expiry`, `Ctx::expiry`, `engine.rs`): before 2018-01-01 the Friday only (the Thursday when the Friday is a
  holiday); from 2018-01-01 Monday, Wednesday and Friday; from 2022-11-14 each session (the SPY and QQQ start, later than the SPX start of 2022-05-11). The two dates are approximate and were NOT confirmed from a page in this session
  (the two memories differ: the agent that wrote the code recalls April and May 2022 for the Tuesday and Thursday expiries of SPY and QQQ, and the
  head recalls 2022-11 for SPY and QQQ, with April and May 2022 for SPX; the Monday and Wednesday weeklies of SPY came in 2016 to 2017). The code uses the
  later date on purpose: before it, a bot can use only the Monday, Wednesday and Friday expiries, so it never trades an expiry that was perhaps not listed.
  If the earlier date is right, the bots miss some expiries from May to November 2022 (a small cost, not a look-ahead). The owner or Technology should
  confirm both dates from a page (B9). The effect is small: the bots with 5 or more sessions to expiry roll to the next listed day, and the 0DTE bots start in 2023.
- The wall time is New York time with a US daylight saving rule (`calendar.rs`).

## Where used
| Model | File | Parameter name |
|---|---|---|
| Option bot backtest (`docs/models/option-bot-backtest.md`) | `rust/src/trading/pricing.rs` | `year_fraction`, `cum_weight` |
| Option bot backtest | `rust/src/trading/calendar.rs`, `engine.rs` | `busday_count`, `busday_offset`, `Ctx::expiry` |
| Paper trader | `rust/src/trading/paper.rs` | `Now`, `ny_offset` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Calendar time (days / 365) | The leaderboard says the options did not decay overnight. It also says the volatility of 0DTE after the morning was too high |
| No holiday calendar (the first version) | A holiday counted as a session: the variance clock was too long over a holiday and an expiry could fall on a holiday |

## Why this choice
The variance clock was added after the first leaderboard of 2026-10-11 (`trading/research/LEADERBOARD.md`,
"Harness changes"), with "overnight about 20% of daily variance". The source of the 20% and of the weights 2.0
and 1.5: author choice, no study.

## Effect on the result
The change from calendar time to the variance clock cut the backtest return of s05 and s18 by about half
(`LEADERBOARD.md`; s05 from +168% to +84%). B3 (2026-11-30), the same data, this step only: s14b from +483.2% to +264.5% for all bars; s13 from -16.8% to -10.4% (118 trades, not 110); s10 from 108 to 75 trades.
No number for the weights.

## Who decided and when
Not known by name. Commit ec78ccf (2026-10-11), "variance-clock pricing". Rust port: e692700 (2026-11-19).

## When to examine it again
When a bot is a candidate for a trade (0DTE bots depend most on it). When the two dates of the listed expiries are confirmed. When the early closes matter.
