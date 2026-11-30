# The Margin of an Option Seller by Line

*Can the option insurer get diversification when it sells protection on lines other than the S&P 500? The X3 measure, applied to each line that has a permitted implied-volatility index.*

The answer: only one line had data that the terms permit, the Nasdaq 100. Its margin moved closely with the S&P 500 margin, and its worst months were mostly the same months. Thus a second equity index gives the book little diversification. Five lines have no result, because Cboe does not offer their index file. Gold, oil and emerging markets have an offered file, but no stored copy and no public number are permitted; a local run from a personal copy is possible, with the numbers in messages only. This page gives no number of the Nasdaq 100 line: the index is a Cboe index, and the Cboe and Yahoo terms do not permit a public copy (decision of Quality and Risk, 2026-11-30). The numbers stay in a local run and in the messages to Quant Research and the Head of Staff.

## The lines

**Table 1: Each line asked for, and its status.** See the column "Status": one line has a result.

| Line | Implied index | Fund | Status |
|---|---|---|---|
| S&P 500 | VIX | SPY | The reference: X3, `2026-11-30-variance-margin.md` (words only; numbers in a local run) |
| Nasdaq 100 | VXN | QQQ | Result in words only (below); numbers in a local run |
| Small companies | RVX | IWM | Out: Cboe does not offer the history file |
| Long Treasury bonds | VXTLT | TLT | Out: Cboe does not offer the history file |
| Energy sector | VXXLE | XLE | Out: Cboe does not offer the history file |
| Silver | VXSLV | SLV | Out: Cboe does not offer the history file |
| Gold miners | VXGDX | GDX | Out: Cboe does not offer the history file |
| Gold | GVZ | GLD | Store copy and public number not permitted; a local run from a personal copy of the offered file is possible (numbers in messages only) |
| Oil | OVX | USO | The same as gold |
| Emerging markets | VXEEM | EEM | The same as gold |

**The Nasdaq 100 line, in words.** The share of months in which the implied volatility was above the realised volatility, the median margin and the worst month were all near the S&P 500 values of X3. The monthly margins of the two lines moved closely together. Most of the worst months of the S&P 500 were also among the worst months of the Nasdaq 100, and in those months the Nasdaq 100 margin was also negative in most cases.

**What this means for the book.** A line is worth more when its bad months are different months. The Nasdaq 100 does not do this: its bad months are the bad months of the index. Bonds and the sectors have no offered index file. Gold and oil, the lines that could diversify the book, can be run locally from a personal copy (next step, for the design page I2).

## Method

The same method as X3 for each line: for each month, the index close of the trading day before the first trading day of the month, less the realised volatility of the fund over the next 21 trading days (zero-mean form, close to close). For the timing against the S&P 500, the script uses the months that the two lines have in common. It gives the correlation of the monthly margins, the share of the worst 10% of S&P 500 months that are also among the worst 10% of the line, and the margin of the line in those months.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) No public number for the Nasdaq 100 (Cboe and Yahoo terms) | The reader cannot check the words without a local run | Quality and Risk | if Cboe gives consent |
| (b) Only one line besides the S&P 500 | No result on the lines that could diversify | Economics | with permitted data |
| (c) All limits of X3 apply (a margin in volatility points is not a profit and loss; the worst months use dates known only later) | See `2026-11-30-variance-margin.md` | Economics | stated |

Sources: the Yahoo bars of VXN and QQQ in the private data store (run time only); the X3 monthly table (run time only). The calculation: `analysis/macro/data/margin-by-line-2026-11-30/run.sh` and `line.awk`. These write `line_monthly.csv` and `margin_by_line.csv` to a local folder only; neither file is committed.
