# A fund run of today loses each holding whose price file is older than 10 days

*Trap:* The price files of the store do not all end on the same day. On 2026-12-23 the files of the US lines of URA
ended 2026-11-24 (store commit 385e6c48e), so `fa dcf fund URA` of that day had no model for any line.

*What to do:* Read the reason "no close on the as-of date" first. Update the prices of the holdings, or give an
`--as-of` that the price files cover, and write that date.

*Evidence:* `fa dcf fund URA --as-of 2026-12-23` (covered share 0.0%) against `--as-of 2026-12-01` (6.5%).
