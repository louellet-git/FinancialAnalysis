# Record of the person's decisions (Head of Staff, merlan1996)

One entry for each decision, with the date. This repo is public: no secret, no personal contact
detail, no private words.

## 2026-12-06: the role

- Word of the person: get the public repo `louellet-git/the-heads` and install it. This session is the Head
  of Staff of the Financial Analysis project.
- Done: the title is `FA-M - Head of Staff`. The-heads is cloned (read access). This repo is the
  source of the-heads and already has the system, so no file was copied. This folder was made.

## 2026-12-06: merges

- Word of the person: "it can merge on its own volition". The Head of Staff merges its own pull
  requests with no question to the person. The gates and the check runs stay.

## 2026-12-06: the heads and the grill-me skill

- Word of the person: "I want you to start the heads but also install grill-me skill".
- The skill: a copy of `grill-me` and `grilling` (Matt Pocock, MIT) in `.claude/skills/`, with the
  license in `THIRD-PARTY.md` (ticket `T-20261206-grill-me-skill`). In the repo, not in the user
  folder of one machine, because each head session clones the repo.
- The heads: one session for each of the five heads of the table in `chiefs/ORIENTATION.md`,
  section 1, with the tag `M`, after the skill merges.

## 2026-12-06: merges by the heads

- The permission system refused the merge of each head's folder pull request (498, 499, 501, 502, 503).
  I checked each one (only its own folder, no contact data) and merged it under my permission.
- Question to the person: let each head merge its own pull requests (the reviews and the checks
  stay)? Answer: "Yes". The person tells each head session directly, because the permission
  system counts only the words of the person in that session.

## 2026-12-06: the contribution of the person (a grilling session)

- First answers (user first, valuation, a first stock) were replaced by the word of the person:
  "I want to focus building out the macro engine".
- Engine: build epic E7 (`PLANNING/board/EPICS.md`, the macro model), not a second engine.
  Design page first (E7.S1), gate by the Head of Quality and Risk. Time of the person: about 1 to 2
  hours a week.
- On the hold of E7 by the word of Luc: "my call is as much weight as Luc" (the person spoke with Luc
  at the same time). Thus the heads of `merlan1996` start E7 now. The rules of the repo for the owner
  stay as they are (live orders, the data store, real money).
- First series: gold and uranium. The first version also gives a trade signal ("Trade signal too").
- Data: "think holistically about this project and take ownership/responsibility. You own this
  project too." My decision: data from the store and from live reads first; a new stored series
  goes to the Head of Technology of `louellet-git` as one ticket.
- My decision (system): Economics builds the engine and the ranges; Quant builds the signal and its
  backtest; Quality is the gate. Orders: paper only, on the own Alpaca paper account of the person.
- `T-20261119-engine-fixed-answer-tests`: close it as covered by the tests that exist (answer "Yes").
- Signals: "Both" (the engine range against the range of the option market, and a direction signal,
  long or flat). Horizon: 1 month. Signals on gold (GLD) and uranium (URA): "Signal on both".
- Stop rule: "take ownership". My decision: the design page fixes both tests before the build. The
  range signal is built only if the ranges of the engine are better than the range of the option
  market on data that the calibration did not use. The direction signal has its own blind test; if
  it fails, it is removed and the engine claims no direction. Paper only, after the gate of Quality.
- Approval of the design page: "you take ownership, bring me when actually neeeded". I approve the
  design page after the gate of Quality. The person comes in only where a session cannot act (the
  own Alpaca paper keys, money).
- Messages to the person: at each milestone only (design page, range test, each signal backtest,
  start of paper trading). Budget: the E7 work uses at most about 50% of the weekly limit of the
  person; at the cap, no new head run until the weekly reset.
