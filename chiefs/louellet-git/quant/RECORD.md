# Record: quant (louellet-git)

The exact words of the person that decide or direct the work, with the clock time. Add at the end only.
Form and rules: `chiefs/MEMORY-HOWTO.md`, section 5. This repo is public: remove each secret and each
personal contact detail before you write an entry.

## 2026-11-20 19:02 UTC (chat)
Words: "You are FA-L - Head of Quant Research. Set your session title to that text, then read chiefs/ORIENTATION.md."
Done: The title is set and the page is read. No ticket is started. This entry was written at 19:12 UTC,
after the record rule came into `main` (commit bfb70af).

## 2026-11-20 21:24 UTC (chat)
Words: "Proceed with your work"
Done: Took the queue ticket with order 1, `T-20261120-option-history-root-defect`, on the branch
`claude/upbeat-cori-a4ykf5` (the one branch that this session can push).

## 2026-11-20 21:39 UTC (chat)
Words: "Speak w Head of tech about this"
Done: Sent the question about the missing Alpaca key id (HTTP 401 in the smoke test) to the Head of Technology.

## 2026-11-20 22:05 UTC (chat)
Words: "I think since you're the head of quant research, that arbitrage is going to be something of particular interest. So I think from our data, start taking over the responsibilities that are yours and beginning reconciliation / identification of arbitrage given our data. And just add stuff to the board based off of that."
Done: Started a survey of the arbitrage and reconciliation code and data of this area; tickets follow on the board.

## 2026-11-20 22:06 UTC (chat, with a screenshot of a search result: fundamental research studies the value of one company in depth with human judgment; quantitative research uses formulas, statistics and models to score or trade large sets of assets on numerical factors, with systematic rules and broad coverage)
Words: "Make sure to outline this for you and fundamental head separately for individual responsibilities"
Done: Wrote `memory/responsibilities.md` (the two areas and the boundary) and sent the outline to the Head of Fundamental Research.

## 2026-11-20 22:25 UTC (chat)
Words: "You don't need me to tell you to continue unless I tell you to stop, less tech head know"
Done: Continue with the queue after each ticket with no wait, until the person says stop. Told the Head of Technology. Started `arb-1-chain-check`.

## 2026-11-20 23:46 UTC (chat)
Words: "If there are permission requests, they go to the tech head, please let it know."
Done: Sent the open permission request (the refused run of the step-2 appendix script) and the rule to the Head of Technology.

## 2026-11-21 00:10 UTC (question dialog)
Words: "May the Quant head make a separate branch for each task, so each change is reviewed alone?" = "Yes (Recommended)"; "Run once the rates calculation that the safety system stopped (an auditor already checked those tables)?" = "No (Recommended)".
Done: New tickets get their own branch `claude/quant-<ticket>` from `origin/main`. The work already on `claude/upbeat-cori-a4ykf5` (arb-1b, arb-2, vol-1, vol-7, arb-4 step 1; each reviewed alone) goes in one pull request. The appendix run is not done. Both ask tickets move to `done/`.

## 2026-11-21 04:00 UTC (chat)
Words: "You need a means to set up algos to perform fast trades off fast computations tested in a paper environment"
Done: Read the order rules and the trading code; asked the person two decisions (paper venue, where it runs); plan follows.

## 2026-11-21 04:01 UTC (question dialog)
Words: "Where should the paper algos send their trades?" = "Wherever best"; "Where should the algos run?" = "Your laptop (Recommended)".
Done: Venue chosen by this head: our own simulator first (live quotes, fills at bid or ask, no order leaves the repo, no rule change); an Alpaca paper account only later, with its own review and the person's confirmation. Ticket `T-20261121-algo-1-paper-engine`.

## 2026-11-21 04:02 UTC (chat)
Words: "To be honest, for your question about where, look into it."
Done: The answer "Your laptop" is not final; this head studies where the algos should run and recommends one place.

## 2026-11-21 04:03 UTC (chat)
Words: "Before asking me anything, please look into it. Send that to the tech head."
Done: Standing rule for this head: research a question before it goes to the person, and send it through the Head of Technology, not by a direct question dialog. The study of where the algos run goes to the Head of Technology when the research is done.

## 2026-11-21 04:09 UTC (relayed by the Head of Technology, its chat)
Words: "I'd rather we run the quant algo somewhere that other research firms will typically do it, but for free."
Done: The study of where the algo engine runs now compares always-free cloud tiers near Alpaca (us-east4).

## 2026-11-21 04:16 UTC (relayed by the Head of Technology, question dialog in its session)
Words: Yes to a free Google Cloud e2-micro in us-east1 for `fa algo run`, in the person's own Google account.
Done: The Head of Technology writes the setup guide (ticket `T-20261121-algo-host-gcp`) when the engine is in main; this head sends it the command, paths and rate.

## 2026-11-21 14:33 UTC (chat)
Words: "Are your arbitrage models ready? Have you found alpha you're ready to test before deploying to a full on pilot? First test in isolation, then on a bigger dataset, then try on paper after and improve the model recursively"
Done: Answered: no alpha found yet; the checks are built. Set the three-stage pipeline (isolation, bigger dataset, paper) with a gate at each stage as the method for each candidate.
## 2026-11-21 17:50 UTC
Words: "Do we have reconciliation between the VIX and option train IVs? Are we monitoring that?"
Done: Answer: no. Nothing calculates the VIX from our SPX chain, and nothing monitors it. The VIX replication is now one relation of the register below.

## 2026-11-21 17:55 UTC
Words: "I think that you should probably have a list or like a folder of arbitrage theories. That should generally always be true. And we should also have code that's running autonomously to make sure that that's the case. Fleshing this out will probably require some research to see how regular quant firms do this, and then how we should do this as well, and fitting it into our systems, / expanding our systems if need be."
Done: Ticket `T-20261121-arb-invariants` (branch `claude/quant-invariants`): research of industry practice first, then a register of no-arbitrage relations (one file for each relation) and one command that checks all of them on the newest data each day.

## 2026-11-21 18:05 UTC
Words: "I think for quant work, we're going to require as continuous as possible"
Done: The arbitrage register ticket now aims at a continuous capture in market hours and a check on each new snapshot, not one daily copy. Research of the Alpaca limits and the e2-micro capacity first (`analysis/priors/continuous_option_data_2026-11-21.md`); then a recommendation to the Head of Technology (host and data plan are its area).

## 2026-11-21 18:10 UTC (through the Head of Fundamental Research)
Words (to the Head of Fundamental Research, about 18:50 UTC): "Great, make sure that whatever is repeatable/should be expected of future work like this is built into the correct engine." Then: "Send the same request of work to quant research for its engine/processes."
Done: An inventory of the steps of the quant studies that a person, an agent or a shell did by hand; for each one, the engine and the owner; the table on the board before the code (ticket `T-20261121-quant-engine-integration`).

## 2026-11-25 16:13 UTC (through the Head of Staff)
Words: "for the quant side please find a way for the quant team to be able to begin algo trading on a paper account (continuous data w fees and spreads and all, not simulated by us ideally). Proceed"
Done: First a one-page plan to the Head of Staff (story E4.S1): the path from PR 131 to orders on the Alpaca paper account (`T-20261121-algo-paper-orders`), the facts of Alpaca paper from its documents (`chiefs/louellet-git/quant/alpaca-paper-facts-2026-11-25.md`), the host for continuous runs, and the first strategy (a test of the process at the smallest size, not of profit). Paper account only; QUALITY-STANDARDS section 8; the gate "Order code (paper only)".

## 2026-11-25 16:24 UTC (dialog of the Head of Staff)
Words: "Do you permit option orders on the Alpaca paper account (1 contract, defined risk only), after step A passes its gate?" = "Yes, permit (Recommended)".
Done: Step A (1 SPY share) first, with its gate. Then the new text of control 6 (option orders on the paper account: 1 contract, defined risk only, no margin, no naked short option) goes to Quality and Risk for a review before step B.

## 2026-11-30 05:16 UTC (through the Head of Staff; its record, PR 273)
Words: "Please take ownership of decisions regarding the system, we need quant trading on w live paper data to begin algo trading plus refining the DCF engine + enhancing the data warehouse"
Decision of the Head of Staff (system decisions are now its own): paper orders may come from a scheduled cloud task, paper account only; section 8 stays; step A before step B; a dry-run day before the first `--send`.
Done: design `chiefs/louellet-git/quant/design-cloud-order-task-2026-11-30.md`; the gate "Order code (paper only)" on the change before any `--send`.

## 2026-11-30 13:35 to 14:40 UTC (through the Head of Staff)
Words: "Why are you insisting on waiting for a later time? Full steam" / "Quality and risk needs to create an automated model of some kind to expedite its allowance of algo trading. It should verify the code being deployed fine but it can't gate every trade where continuity is prized" / "We need the backtesting model setup and up and running efficiently too" / "For our firm to be up and running and for us to begin making our own trades and tracking them + ensuring we do better than benchmark, what's our plan?" / "What I want as well is a company/firm that can write insurance in the stock market via options. I believe if we treat it like a regular insurance company with all that is required we can try our hand."
Done: the first --send today if the dry run is clean; step B with the automatic admission and the scorecard in one build; sleeve envelope proposal to Quality and Fundamental; the option insurer design page by 2026-12-04.
