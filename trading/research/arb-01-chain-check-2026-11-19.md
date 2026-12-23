# Chain check of IBM and JNJ, 2026-11-19

Ticket: `PLANNING/board/T-20261120-arb-1-chain-check.md`.
This file gives the result of the first no-arbitrage check of stored option chains.
A model price is not a market price. A quote break is not a profit.

2026-12-23: the numbers from Alpaca and Cboe data are removed (rulings of Quality and Risk, 2026-11-30 and 2026-12-23). The method and the conclusions stay.

## Question

Do the stored Cboe chains of IBM and JNJ break a no-arbitrage rule at executable prices?
A break at mid prices only is not a finding.

## Command

```
rust/target/release/fa options check IBM --date 2026-11-19
rust/target/release/fa options check JNJ --date 2026-11-19
```

The command reads `data/raw/<T>/options/2026-11-19.json`. Without `--rate`, the rate is the Treasury par curve of the date (4.10 % to 4.81 %) and it can be downloaded (one file). Give `--rate R` for no network.

## Checks

- The checks (intrinsic, monotony, slope, butterfly, calendar, parity bound) are in `fa options check --help`. The intrinsic check is a buy at the ask and an exercise at once. A quote that breaks the intrinsic check leaves them. The header counts these quotes.

## Data limits

- The IBM and JNJ files have no `source` field and no time of the quotes. They are Cboe delayed quotes.
- 2026-12-22: the two files are no longer in the data store (rule: no Cboe file there), so these runs cannot be repeated from it. The last
  store commit that holds them is `be4b858fd` (SHA-256 `62f32c32...` for IBM, `168d0bf2...` for JNJ).
- The spot is a last price. A stock price has no bid and no ask. The result is one day of one source.

## Results

Both chains break the rules at executable prices, also after the removal of the quotes that fail the intrinsic check.

- In each ticker, the largest of these breaks come from one bad quote (stale or wide, with very low volume and open interest). The other breaks were not judged. No break is shown to be tradable.
- The quotes below intrinsic value are deep in-the-money, long-dated contracts with low open interest. The ask is stale or wrong.
- The implied dividend of a 1-day expiry is noise. q is an approximation for American options.
- The parity check is the upper bound only (the lower bound needs the dividends). Monotony and slope use all strike pairs.
- No finding here is arbitrage. The costs, the borrow, the early exercise and the time of the quotes are not known.

## After arb-1b

Ticket: `PLANNING/board/T-20261120-arb-1b-chain-check-depth.md`. Run: `fa options check T --date 2026-11-19 --rate 0.04 --top 5` (flat rate, no network). The command has new options and a new rule for bid 0.

What changed:
- A quote with bid 0 and an ask above 0 is a buy leg. It is never a sell leg. Quotes with bid 0 and ask 0 are dropped.
- New check "bound": bid of a call above S, or bid of a put above K. IBM and JNJ do not break it.
- European indexes are a list (SPX, XSP, NDX, RUT, VIX). `--min-size USD` removes small breaks. The output gives four size bands.
- A quote is marked when its Black-76 implied volatility is more than 10 points from the median of its 2 neighbours on each side.
  The default is 10 points. 10 points is a convention: the clean count depends strongly on it. I chose it before I saw the counts.
  `--iv-mark POINTS` changes it. A marked quote stays in the checks. The output counts the breaks with and without a marked leg.
- `--compare D2` gives the breaks of day D that stay on day D2 (same check, same legs). The store has one day only. The command was not run on two days.

Result of the checks 1 to 5 after the removal of the intrinsic breaks:

- Most breaks have a marked leg.
- The largest breaks with no marked leg are in deep in-the-money series where many quotes are scattered. Judgment: stale or wide quotes. No break is shown to be tradable.
- The marker finds a single bad quote but not a series where many quotes are bad. Open: a bid check against neighbours.

Limits:
- No second day is stored, so `--compare` is tested on fixtures only. I did not judge the other breaks.
- The implied volatility of a deep in-the-money American quote is distorted by early exercise. The marker compares quotes of one type only. It also marks liquid penny quotes.

## SPX 2026-11-20

Command: `fa options check SPX --date 2026-11-20 --rate 0.04 --top 5` (default) and the same with `--all-strikes`.
The file is the Alpaca indicative feed (SPX and SPXW, 57 series). The spot is the forward of the nearest series.
The indicative feed gives modified quotes, not executable prices (trap #280). SPX options are European: no calendar, parity, intrinsic or bound test.
No SPX break can be a finding until a feed with real quotes exists.
For a European index the strike filter is the default: a call with K >= 0.99 F and a put with K <= 1.01 F (F is the parity forward of the series).

Data: 32,046 quotes in the file, 28,784 used (1,071 are buy legs; 3,262 dropped). The strike filter removes 12,996 of them.

Result:

- The strike filter removes almost all the breaks. The breaks that stay are small, and almost none has a marked leg.
- With `--all-strikes`, the largest breaks are deep in-the-money quotes. Judgment: modified quotes of the indicative feed. Not a finding.
- With the default, the largest breaks are call butterflies and put monotony breaks. Their sizes are near the bid-ask spreads of their legs. Judgment: wide and modified quotes.

No break is shown to be tradable. Limits: one day, one feed, no time of the quotes; the breaks that are not the largest were not judged.
