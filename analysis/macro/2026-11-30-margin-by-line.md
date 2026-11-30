# The Margin of an Option Seller by Line

*Can the option insurer get diversification when it sells protection on lines other than the S&P 500? The X3 measure, applied to each line that has a permitted implied-volatility index.*

The answer: of four lines with data, only gold had bad months that were mostly different from the bad months of the S&P 500. The Nasdaq 100 and emerging markets moved closely with the index. Oil had its own very deep worst month, in the same crash month as the index. Five lines have no result, because Cboe does not offer their index file. This page gives no number: the index is a Cboe index, and the Cboe and Yahoo terms do not permit a public copy (decision of Quality and Risk, 2026-11-30). The numbers stay in a local run and in the messages to Quant Research and the Head of Staff.

## The lines

**Table 1: Each line asked for, and its status.** See the column "Status": four lines have a result in words.

| Line | Implied index | Fund | Status |
|---|---|---|---|
| S&P 500 | VIX | SPY | The reference: X3, `2026-11-30-variance-margin.md` (words only; numbers in a local run) |
| Nasdaq 100 | VXN | QQQ | Result in words only (below); numbers in a local run |
| Small companies | RVX | IWM | Out: Cboe does not offer the history file |
| Long Treasury bonds | VXTLT | TLT | Out: Cboe does not offer the history file |
| Energy sector | VXXLE | XLE | Out: Cboe does not offer the history file |
| Silver | VXSLV | SLV | Out: Cboe does not offer the history file |
| Gold miners | VXGDX | GDX | Out: Cboe does not offer the history file |
| Gold | GVZ | GLD | Result in words only (below); local run from a personal copy, reproduced by Quality and Risk |
| Oil | OVX | USO | The same as gold |
| Emerging markets | VXEEM | EEM | The same as gold |

**The Nasdaq 100 line, in words.** The share of months in which the implied volatility was above the realised volatility, the median margin and the worst month were all near the S&P 500 values of X3. The monthly margins of the two lines moved closely together. Most of the worst months of the S&P 500 were also among the worst months of the Nasdaq 100, and in those months the Nasdaq 100 margin was also negative in most cases.

**Gold, oil and emerging markets, in words** (10 years only, 2016-12 to 2026-10, because the fund closes in the store start in 2016-11; Quality and Risk reproduced the run from its own copies, 2026-11-30).

- **Gold.** The margin was positive in about 3 of 4 months. It was only weakly tied to the S&P 500 margin. In the worst S&P 500 months, its median margin stayed near zero, not negative. Its own worst month (2026-01) came from an event of its own. But the gold fund fell with stocks in 4 of 6 crashes (X2, `2026-11-30-crash-lines.md`). So gold is a candidate for partial credit, not a proven hedge.
- **Oil.** The median margin was the largest of the lines. But its worst month was the crash month of the S&P 500 (2020-03, the oil price war and then the negative oil price), and it was far deeper than the index loss. No credit.
- **Emerging markets.** The margin was closely tied to the S&P 500 margin and was negative in most of the worst S&P 500 months. No credit: it is an equity line.

**What this means for the book.** A line is worth more when its bad months are different months. The Nasdaq 100 does not do this: its bad months are the bad months of the index. Of the lines with data, only gold has bad months that are mostly different months, and only weakly; its crash moves (X2) limit that credit. Bonds and the sectors have no offered index file. A second way to prove a line is its own option implied volatility from broker prices (Quant Research, from 2024-02; Quality and Risk decision, 2026-11-30).

## Method

The same method as X3 for each line: for each month, the index close of the trading day before the first trading day of the month, less the realised volatility of the fund over the next 21 trading days (zero-mean form, close to close). For the timing against the S&P 500, the script uses the months that the two lines have in common. It gives the correlation of the monthly margins, the share of the worst 10% of S&P 500 months that are also among the worst 10% of the line, and the margin of the line in those months.

## Limits

| Limit | What it does | Who | When |
|---|---|---|---|
| (a) No public number for any line (Cboe terms, owner decision 2026-11-30, no consent; Yahoo terms for VXN) | The reader cannot check the words without a local run | Quality and Risk | permanent |
| (b) Four lines besides the S&P 500; gold, oil and emerging markets cover 10 years only (no 2008) | Few bad index months in the common period; no result on bonds or sectors | Economics | with a longer fund history or option data |
| (c) All limits of X3 apply (a margin in volatility points is not a profit and loss; the worst months use dates known only later) | See `2026-11-30-variance-margin.md` | Economics | stated |

Sources: the Yahoo bars of VXN and QQQ and the Nasdaq closes of GLD, USO and EEM in the private data store; personal copies of the Cboe GVZ, OVX and VXEEM history files (run time only); the X3 monthly table (run time only). The calculation: `analysis/macro/data/margin-by-line-2026-11-30/run.sh` and `line.awk`. These write `line_monthly.csv` and `margin_by_line.csv` to a local folder only; neither file is committed.
