# A-253: rule parameters of the option bots

Updated: 2026-12-23. Commit: 867d30c3.

## Choice
Each bot has its own constants: entry signal and limits, delta or strike offset, spread width, sessions to
expiry, take profit, stop loss, hold time, start date, warm-up and symbol. They are `const` lines at the
top of each file in `rust/src/trading/bots/`. No option or file changes them. Examples of shared choices:
strikes on a $1 grid; spread widths of $1 or $2 (s21 tries $5 to $1); s13 has a table of FOMC dates;
s20 has a model (horizon 5 days, penalty 300, refit each 21 sessions, at least 750 rows, P 0.62 or 0.38).
The bots s11 and s14 test the budget with 0.65 for each contract in their own code. s11 also uses 3% of equity.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Option bot backtest, paper trader | `rust/src/trading/bots/*.rs` | the `const` lines |
| Notes of each bot | `trading/research/<name>.md` | rule, variants tried, results |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| The other variants of each note | See "Variants tried" in the note of the bot |
| A parameter file (TOML) | Not in the code |

## Why this choice
The notes give the reasons for some choices, bot by bot. They say that the authors chose on all bars or on
in-sample bars, and that some ran more variants than the budget of about 6 (s02; s05 about 14).
The notes are older than the price changes of A-140 and A-146. For a constant that a note does not name,
no reason is recorded.

## Effect on the result
Large: the constants decide the trades. The leaderboard is a result of choices made on the same data
(A-147). No sensitivity number is stored for the parameters. `--cut-scan` and `--price-grid` do not move them.

## Who decided and when
The bot authors (agents), leaderboard of 2026-10-11. No review.

## When to examine it again
Before a new bot test (none is planned: the bots are not a profit path), or before a use of a bot result.
