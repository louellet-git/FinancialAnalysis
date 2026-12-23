# A-109: HQM against Treasury zero plus the default spread of the A bucket

Updated: 2026-12-23. Commit: 867d30c3 (checked).

## Choice
The curve-level test of `fa recon bonds` compares two rates for each tenor (1, 2, 3, 5, 7, 10, 20, 30 years).
The first is the HQM spot rate. The second is the Treasury zero rate (semi-annual) of our curve plus one spread.
The spread is the default spread of the HQM reference bucket A: 0.78 percentage points (Damodaran, January 2026).
The same spread is added at all tenors. The HQM value is a monthly average. Our zero rate is for one day.

## Where used
| Model | File | Parameter name |
|---|---|---|
| Recon bonds (`docs/models/treasury-fit-rich-cheap.md`) | `rust/src/recon.rs` (`hqm_rows`) | `mean_oas` (the variable name is old) |
| Spread table | `rust/src/bonds.rs` | `DEFAULT_SPREAD`, `REFERENCE_BUCKET`, `HQM_MATURITIES` |

## Alternatives considered
| Alternative | Why not chosen |
|---|---|
| Mean of the ICE BofA OAS of AAA, AA and A (the first version) | The ICE terms do not permit a stored copy (`docs/DATA-SOURCES.md`, A-200) |
| A spread that depends on the tenor | Not in the code. Not known |

## Why this choice
Code comment in `recon.rs`: one rule with A-201. The HQM curve is the reference bucket (A).
No study supports one flat spread for all tenors.

## Effect on the result
On 2026-11-18 (HQM of October 2026), HQM minus (zero plus spread) goes from -60 bp at 1 year to +56 bp at
30 years (`fa recon bonds --date 2026-11-18`). A flat spread does not fit the term structure. So the
difference is a convention gap. It is not a price error.

## Who decided and when
Not known.

## When to examine it again
When the table of A-200 changes (new January table), or when a spread for each tenor is in the store.
