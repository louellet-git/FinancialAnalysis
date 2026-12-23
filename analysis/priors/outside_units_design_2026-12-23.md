# Outside owners, second method: the design before the code

2026-12-23. Ticket `T-20261223-outside-units`. No engine code exists. No value and no error number of this method was calculated.
Status: FAIL on the build set (section 13). The code is not on main: branch `claude/f-outside-units-1223`, commit e4a61458. Agreed by the Head of Fundamental Research on 2026-12-23, with the additions of section 9, before the code.

## 1. The rule in one line

Value for each share = equity value / (A + B + d - U).

| Symbol | Meaning | Source |
|---|---|---|
| A | Listed shares of all classes with economic rights, at the balance date of the 10-K | 10-K |
| B | Units (or vote-only shares with units) of the outside owners that can become listed shares one for one, at the same date | 10-K |
| d | Dilution of the fiscal year: diluted count less basic count, not below 0 | 10-K |
| U | Units that d already holds | section 4 |

A, B and d come from one 10-K. So the count is an identity at one date: a change of one unit into one share after that date does not change A + B.

## 2. The facts (store commit 385e6c48e, screen date 2026-12-15, seed 7)

**Company facts cannot give B.** A fact with a class or a unit member is not in `company_facts.json.gz`. No ownership-percentage tag with a value for 2025 or later is there for the companies with a warning.
The only unit counts are totals of partnership units (28 companies, 5 of them with a warning: ET, GEL, HESM, IEP, SUNC).

**The 10-K folders can give B.** The store has 214 readable folders. Each folder has one 10-K, the latest one.

**The program cannot read B now.** `rust/mapcheck/src/filing.rs` keeps only facts of the tags of the registry, with a period that ends on a fiscal year end, and with one member at most.
It does not keep the cover counts (their date is after the year end), the class counts or the ownership tags.

**Warnings of the three lists** (`sp500.txt`, `next500.txt`, `next1000.txt`):

| List | Warnings | of which `outside part not known` | with a 10-K folder | with units that the folder gives |
|---|---|---|---|---|
| sp500 | 25 | 1 | 7 | 2 (ARES, TKO) |
| next500 | 36 | 4 | 12 | 10 (FPS, HESM, HLNE, PJT, RPRX, RYAN, SEI, SYM, VNOM, YOU) |
| next1000 | 56 | 18 | 7 | 4 (ANDG, LGN, WBI, WHD) |
| Total | 117 | 23 | 26 | **16** |

Five more folders have units and no warning: HGTY, KRP, MC, PLNT, WTTR. So the store has 21 companies with units.
The other 10 folders with a warning are not clear cases: AAMI, APA, APO, BELFA, FCX, INTC, KKR, PAA, PAGP, CRGY. PAGP has units that change and public units of a subsidiary that do not. CRGY changed all its units in 2025.

**The ten names of the list of 2026-12-08:**

| Name | Kind of outside owner | How this is known | B from the store |
|---|---|---|---|
| RYAN | Units of the operating company, with vote-only class B shares | 10-K tags | Yes |
| VNOM | Units of the operating company, with vote-only class B shares | 10-K tags | Yes |
| HESM | Class B units of a partnership | 10-K tags | Yes |
| KNTK | Units with vote-only shares (expected) | Not checked: no folder | No |
| VIRT | Units with vote-only shares (expected) | Not checked: no folder | No |
| PR | Had units with vote-only shares. A count with no class now exists, so B can be 0 | Not checked: no folder | No |
| FNF | Other owners of the listed shares of a subsidiary (F&G, about 70% owned by FNF). Not units | 10-K text | Not applicable |
| DVA | Partners in dialysis centres. Not units (expected) | Not checked: no folder | Not applicable |
| CF | A partner in a subsidiary. Not units (expected) | Not checked: no folder | Not applicable |
| MGM | Other owners of subsidiaries, for example MGM China. Not units (expected) | Not checked: no folder | Not applicable |

## 3. The rule from the facts (no list of names)

A class or a unit kind counts in B only when all four are true:

1. The balance sheet or the cover page has its count with a class or unit member, above 0.
2. The 10-K gives no earnings per share and no dividend for it. So it has no economic right in the listed company.
3. The 10-K says that a unit (with its vote-only share) can be changed into or redeemed for one listed share. A different ratio or no sentence: not counted.
4. The company has a noncontrolling interest or a profit of outside owners at that date.

- **Source of the count, in this order:** the units of the operating company at the balance date; else the vote-only shares at the balance date. The cover count has a later date and is not used.
- **A second class with economic rights** (it has earnings per share or dividends) is part of A, never of B. A dual-class company with no units does not change.
- **Vote-only shares with no right to change** (for example the class C of PAGP) are not in B.
- **B is not clear, or a condition fails:** the value does not change and the warning of A-053 stays.
- **Other outside owners beside the units:** if the outside part of the profit of the last year less B / (A + B) is 0.10 or more, the warning stays. This changes no value. The limit 0.10 is the limit of A-053, a judgement.
- **A new data variable is necessary** (the units of the outside owners, and the listed shares at the same date). `CLAUDE.md` rule 5 puts it in `standard_variables.toml` and `rust/mapcheck`. The head must agree.

## 4. No double count

The diluted count of HESM already holds the class B units. The diluted count of RYAN does not.

- Units in the diluted count make d at least as large as the units. So: with Bm = the mean of B at the start and at the end of the year, **if d is 0.9 x Bm or more, then U = Bm; else U = 0.**
- The 0.9 is a judgement: the diluted count is a mean over the time of the year, and Bm is a mean of two dates.
- **Limit:** when the units are not in the count and the options and share awards are more than 0.9 x Bm, the rule takes them as units. The error is not larger than Bm. It occurs only when B is small.
- No price is an input.

## 5. Point in time

- A, B and d are used only when the filing date of the 10-K is on or before the date of the value.
- The store has one 10-K for each company. So an earlier date has no B, and the value and the warning stay. No past result (S3b, `fa dcf pit`) changes.
- The registered frozen rules keep the method off. A corrected version of a rule is a new id.
- Tests: a poison test (a 10-K filed after the date, with an absurd B, changes nothing) and a truncation test.

## 6. The test (written before an error number)

**Number that is compared:** B / (A + B) from the program, against the ownership part of the outside owners that the 10-K states at the same balance date (tag, else text). Units: percentage points.
A person writes the stated part, with its sentence or tag, in a table before the program reads the company. An average of the year is not used.

**Independence.** The filer calculates the stated part from the same counts. So the test shows that the rule reads and selects the correct classes. It cannot show that the division by A + B is complete (section 8).

**The set, and what was seen.**
- The store has 21 companies with units. An ownership tag at the year end exists for 16: ARES, FPS, HESM, HGTY, HLNE, LGN, MC, PJT, PLNT, RPRX, RYAN, SYM, TKO, VNOM, WHD, YOU.
  ANDG, KRP, SEI, WBI and WTTR have no such tag; the text was not examined.
- **These 21 are not blind.** The search for facts printed their class counts and their ownership tags. So they are the set to build the rule, not the set that proves it.
- The proof needs new 10-K documents. Nothing was downloaded.

**Documents for the proof (20):** LB, BROS, BWIN, EE, CWEN, RSI, APAM, UWMC, UTZ, MRVI, INR, MDLN, RKT, TW, OWL, VIRT, ASTS, KNTK, CNM, IBKR.
Each has a warning, no 10-K folder and no recent cover count without a class. That they have units is an expectation and is not checked. To classify the ten names, DVA, CF, MGM and PR are also necessary (4).

**Pass rule, all five, on the proof set:**
1. At least 15 companies have units, a stated part and a number of the program.
2. The program gives a number for at least 80% of the companies that have units and a stated part. Without this rule, a program that gives no number can pass.
3. The median absolute difference is 1.0 point or less.
4. Not more than 1 company in 10 has a difference above 3 points (15 to 19 companies: 1; 20: 2).
5. **No false units:** B = 0 for each control. Controls in the store: BELFA, GEF, WMG, VERX, V, BRK-B, ERIE (two classes with economic rights), APA, FCX, INTC, FNF (other kinds of owners). One false B fails the test.

**Why 15.** With 15 companies and no failure, the failure rate can still be up to about 20% (95% limit). A smaller set says too little. The limits of rules 3 and 4 are the proposal of the order, with rules 2 and 5 added.

A fail: no value changes, and the warning stays. A pass: the rule acts in `fa dcf auto`, and A-056 records the judgements (0.9, 0.10, the one-for-one condition).

## 7. What changes after a pass

Only a company that satisfies section 3 changes. IBM has no units: its numbers ($83.84 / $151.84 / $258.03, `fa dcf drivers`) do not use this path.

## 8. Limits

- A tax receivable agreement (payments to the old owners) is a claim that the value does not take out.
- Buybacks and new shares after the balance date are not in A + B.
- Incentive units and preferred units can make a difference of some points.
- One 10-K for each company: no test across years.
- The lists are the companies of today (survivor bias).

## 9. Additions of the head (2026-12-23, before the code and before a new document)
1. **The order of the proof.** The rule is built on the 21 companies of the store. Then the commit is fixed. Only after that are the new 10-K documents downloaded, into a scratch folder, not into the store.
2. **Who writes the stated part.** An agent that did not build the rule reads the new documents and writes the table (stated part, sentence or tag, units yes or no). It does not see the output of the program.
3. **More documents.** If fewer than 15 of the 20 companies have units and a stated part, the next companies of this list come in, in this order, until 15: SHAK, PWP, EVR, DKNG, GDRX, STEP, BRBR, HLI, RPAY, FLNC. No other company comes in.
4. **One run.** The program reads the proof set one time. A fail is a fail: no change of the rule and a second run on the same set.
5. **No value before the pass.** No person prints the value for each share with the new count before the proof passes. The effect on the lists comes after it.
6. **The variables** come from `rust/mapcheck` (the outside units, the listed shares at the same date, and their source text). The engine reads the variables only.

**Additions of Quality and Risk (2026-12-23, before the proof run; no limit changes):**
- Each step is a pushed commit, in this order: the program (then it is fixed), the download, the table of the other agent with its SHA-256, the one run.
- The agent that writes the table gets the 10-K documents and the definitions of the columns only: not this page and not the program.
- Rule 3 of section 6 is the median of the absolute differences, in points of the ownership part.
- The result page gives the number of SEC requests. The documents stay in the scratch folder, not in the store and not in the repo.
- A run that stops before a result is not the one run. A second stop ends the try, and Quality and Risk gets a message.

## 10. The build set: corrections and result (2026-12-23, after the code, no value for each share)

Code: `rust/mapcheck/src/units.rs` (reader), `mapcheck units`, `rust/src/dcf/outside_units.rs` (count), rule `outside_units`, off.

**Corrections to section 3 and 4.** Each one was made after a look at the build set, so the build set proves nothing.

| # | Correction | Reason |
|---|---|---|
| 1 | The one-for-one sentence: the verb can also be `convert`; the ratio can be `into an equal number of ... Class A` or `one Class A share for each`. Share-award units are removed before the match | HESM, SYM and WBI say it in these words. A share award is not a unit of the operating company |
| 2 | A full stop after `Inc`, `Corp`, `Co`, `Ltd`, `L.P`, `L.L.C`, `No`, `U.S` does not end a sentence. A sentence above 1,500 bytes is not read | The split cut "Inc. Class A" in two. A long "sentence" is a table |
| 3 | **A new condition:** one sentence must name the vote-only class and units (or interests) and say how they go together (an equal, equivalent or corresponding number, `together with`, `for each`, one for one) | PJT gives one class B share to each holder, with votes for all of his units. The count of the shares (125) is not the count of the units |
| 4 | The listed class can also come from the title of the listed security (`Security12bTitle`). A group member ("class A and non-voting stock") gives its right to each class that it names | Some filings give the trading symbol with no class member |
| 5 | When no listed class is identified, a count with no class is used only if no vote-only class can be it | Else class A can be counted as units |
| 6 | Section 3, "source of the count": the program reads only the vote-only shares (or class B partnership units), not the unit counts of the operating company | The unit tags differ for each filer. It was not built |

**How the sentence is found.** The text facts of the instance document, without HTML, split at full stops. It must have a word of change (exchange, redeem, redemption, convert), `unit` or `interest`, and the ratio.
It is found for 19 of the 21 (not ANDG: no ratio is written; not WTTR: no such sentence).

**Result on the 21** (part of B in A + B, percent; the stated part was read by the builder of the rule, so it is not the table of section 9.2):

| Company | Program | Stated | Source of the stated part | Difference, or why no number |
|---|---|---|---|---|
| ANDG | none | 88.6 | text (11.4% owned) | no one-for-one sentence |
| ARES | none | 32.1 | tag | no sentence pairs class C with units (votes per unit) |
| FPS | 14.6 | 14.6 | tag | 0.0 |
| HESM | 37.7 | 37.7 | tag, text | 0.0 |
| HGTY | 70.6 | 70.9 | tag (1 - 29.1) | 0.3 |
| HLNE | 21.3 | 22.7 | tag (1 - 77.3) | 1.4 |
| KRP | 13.4 | none | | |
| LGN | 39.4 | 39.4 | tag | 0.0 |
| MC | none | 8.0 | tag | no sentence pairs the class with units (class B is not the units) |
| PJT | none | 38.0 | tag | the same (one share for each holder) |
| PLNT | 0.4 | 0.4 | tag | 0.0 |
| RPRX | 25.7 | 26.0 | two tags, 22 + 4 (a sum of the builder) | 0.3 |
| RYAN | 50.9 | 50.9 | tag | 0.0 |
| SEI | 22.5 | none | | |
| SYM | 80.9 | 80.9 | tag | 0.0 |
| TKO | 59.9 | 59.9 | tag | 0.0 |
| VNOM | 52.2 | 53.5 | text (100 - 46.5) | 1.3 |
| WBI | 65.0 | none | | |
| WHD | 13.7 | 13.7 | tag (1 - 86.3) | 0.0 |
| WTTR | none | none | | no vote-only class (class B has dividends) |
| YOU | 26.2 | 26.2 | tag | 0.0 |

**Controls:** 11 of 11 give no units (BELFA, GEF, WMG, VERX, V, BRK-B, ERIE, APA, FCX, INTC, FNF).

**Against the pass rule, on the build set.**

| Rule | Build set | Result |
|---|---|---|
| 1. 15 companies with units, a stated part and a number | 13 | not met |
| 2. A number for 80% of the companies with a stated part | 13 of 17 (76%) | **not met** |
| 3. Median difference 1.0 point or less | 0.0 | met |
| 4. Not more than 1 in 10 above 3 points | 0 of 13 | met |
| 5. No false units | 0 of 11 | met |

**Conclusion: the proof is not worth a run with this reader.** The coverage is below 80% on the set that the rule was built on. A new set will usually be lower. The numbers that the program gives agree well.
The four misses with a stated part (ANDG, ARES, MC, PJT) need the unit counts of the operating company (correction 6) or a ratio that is not written.

**Faults found in the design.**
- Section 4 said that the diluted count of HESM holds the units. The 10-K does not: the diluted and basic class A counts are equal, so d = 0 and U = 0.
- **The rule for U can be wrong.** For MC (no number now) and KRP, d is large for a reason that may not be the units (share awards, other instruments). Then U = the mean of B is taken off in error. The error is not larger than the mean of B.
- A class with dividends and no right of its own (WTTR) is read as economic.
- Not examined: companies with two kinds of outside owners (PAGP).

## 11. The proof run (only after a better coverage and an agreement of the head)

The new documents go to a scratch folder `<DIR>/<TICKER>/filings/<accession>/` (instance `*_htm.xml`). One command:

```
rust/mapcheck/target/release/mapcheck units --filings <DIR> LB BROS BWIN EE CWEN RSI APAM UWMC UTZ MRVI INR MDLN RKT TW OWL VIRT ASTS KNTK CNM IBKR
```

The companies of section 9.3 are added to the same command, in that order, only when fewer than 15 have units and a stated part.

## 12. The last try on the build set: the unit counts (plan written 2026-12-23 10:12 UTC, before its code)

This plan and its code go into one commit. So the history does not show the order; this time does.
**Seen before the plan:** the stated parts of section 10, and some unit facts of the build set from the first search (for example of LGN, ARES, HESM, KRP).

**A unit fact.** A numeric fact of the instance document with all of these:
- an instant at the balance date, in a unit of shares or units;
- a concept with `Unit` or `Interest` in its name, or a share-count concept with a member that has one of these words;
- no word of a share award, preferred, authorized or weighted in the concept and in the members;
- a member on a class, ownership, legal-entity or partner axis. A fact with no member is not a unit fact of an owner.

**Which count is that of the outside owners.** A is the listed shares. The parent holds units equal to A.
- A count within 1% of A is that of the parent. A count within 1% of A plus another count is a total. Both are removed.
- The structure must be shown: the facts have the count of the parent or a total, or the member says `Noncontrolling`. A count alone can be the total.
- Exactly one different value must stay (values within 0.5% are one value). Zero or two or more: no number.
- The conditions of section 3 stay: the one-for-one sentence and the noncontrolling interest.
- The stated ownership percentage is not read.

**Order of the sources.** Units first. Vote-only shares (with their pairing sentence) second. When both give a number and the two parts differ by more than 1 point: no number.

**U, the units in the diluted count.** U is above 0 only when a line of the 10-K for the year shows units in the diluted count: an incremental or adjustment count of the earnings per share
(not an antidilutive count), with units, exchange, noncontrolling or the vote-only class in its concept or member, and no share-award word. A line under the concept of share-based payment counts only when it is 0.9 x Bm or more.
U is the smaller of that line and d. With no such line U = 0; when d is then 0.9 x Bm or more, the output says that the diluted count can hold units, and the warning of A-053 stays.

**Stop rule (of the head).** After this try: coverage below 80% of the companies with a stated part, or more than 1 in 10 numbers more than 3 points off, or a control with units, is a FAIL of the method on its build set. Then nothing more changes.

## 13. Result of the last try: FAIL of the method on its build set (2026-12-23 10:27 UTC)

**The coverage is 13 of 17 (76%). The limit is 80%. The method fails on its build set.** There is no proof run, and no new document is necessary.
The rule `outside_units` stays off. The warning of A-053 stays. Nothing more changes.

| Rule | Build set | Result |
|---|---|---|
| 15 companies with units, a stated part and a number | 13 | not met |
| A number for 80% of the companies with a stated part | 13 of 17 | **not met** |
| Median difference 1.0 point or less | 0.0 | met |
| Not more than 1 in 10 above 3 points | 0 of 13 | met |
| No false units | 0 of 11 | met |

**The fact that was taken** (the parts are the same as in section 10; the stated parts are there):

| Company | Part, % | Source of B | Fact |
|---|---|---|---|
| LGN | 39.4 | unit counts | `CommonUnitOutstanding`, class LGN B units, entity Legence Parent, 41,479,954 |
| KRP | 13.4 | unit counts | `LimitedPartnersCapitalAccountUnitsOutstanding`, class B common units, 14,492,000 |
| FPS, HESM, HLNE, PLNT, RPRX, RYAN, SEI, SYM, VNOM, WBI, WHD, YOU, HGTY, TKO | as in section 10 | vote-only shares | the count of the vote-only class at the balance date |
| ANDG, ARES, MC, PJT, WTTR | none | | section 10; MC: one count of units with no count of the parent and no total |

**The unit counts added no company.** Two companies have their number from a unit count, and both had a number before. ARES and PJT have no count with a unit word and an owner. MC has no count that the structure shows as that of the outside owners.
**PAGP** (two kinds of outside owners): no number, "no count of the listed shares". Its counts are on the partner axis, which the step for the listed shares does not read. So this run does not test how the reader handles two kinds.

**U, the units in the diluted count.** A line shows the units for 2 companies (HLNE, RPRX). The filings do not permit the step for all others:

| Company | d, M | Mean B, M | Count with U = 0, M | Count if d holds the units, M | Value per share with U = 0, if it does |
|---|---|---|---|---|---|
| HGTY | 252.6 | 246.3 | 594.8 | 348.5 | 41% too low |
| TKO | 113.2 | 102.9 | 307.1 | 204.2 | 34% too low |
| KRP | 30.5 | 14.5 | 138.4 | 123.9 | 10% too low |
| MC | no number | | | | under the rule of 0.9 of section 4: about 5% off the count, direction not known |

So a second reason not to turn the rule on: U = 0 with a warning still changes the value, and for HGTY and TKO the value is then far too low.
A later method must give no number when the diluted count can hold units and no line shows them.
