# Closing note: the two old SPY sleeves (`spy-a` and `spy-opt-b`)

Head of Quant Research (louellet-git), 2026-12-31. Rule: `docs/QUALITY-STANDARDS.md` section 8, "reads". Source: `fa algo report --date 2026-12-31` (build f2f85695, GET only), verdict RISK PASS.

**Result: the two sleeves end today, with a small loss and no conclusion about their strategy.** Their order tasks end on 2026-12-31 and nobody renews them. The firings are off since 2026-12-22. The sleeves hold no position.

| | `spy-a` (one SPY share, long or flat) | `spy-opt-b` (one SPY call) |
|---|---|---|
| Start | 2026-11-30 | 2026-12-03 |
| Start capital | 15,000.25 USD | 5,000.85 USD |
| Profit or loss | -9.26 USD (-0.06%) | -92.00 USD (-1.84%) |
| Largest fall from the peak, daily values | 0.09% | 2.09% |
| Fills, closed trades | 42, 21 | 14, 7 |
| Market days since the start | 23 | 20 |
| Of these, days with no order and no fill | 16 | 16 |

## Reads
- **`spy-a`, safety read (due at 15 closed trades): no reason to stop.** The excess return against SPY is above the limit of -10%, and the record has no stop of control 4. The page does not give the difference, because it would give the SPY return from Alpaca data.
- **`spy-opt-b`, safety read: not due** (7 closed trades of 15; 20 market days of 60).
- **Decision read: not due for the two** (120 market days and 30 closed trades). So no statement "better" or "not better" is permitted. The sleeves were most of the time in cash, so a comparison with SPY says little.

## What the record shows
- The order path works on the paper account: order, fill, ledger, daily report. The faults that it showed became tickets, and the corrections are on main (for example PR 562, 679 and 681).
- It does not show the spread that the sleeves paid (the journals were in the containers of the firings), a live fill, or an edge.

## Open point
The program still counts the two sleeves as sleeves that run: ticket `T-20261231-ended-sleeves-in-limits`.
