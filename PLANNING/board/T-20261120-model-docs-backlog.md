---
id: T-20261120-model-docs-backlog
title: Write the model documents and the assumption records of the other models
area: docs
status: backlog
owner: louellet-git
head: quant
order: 2
story: E6.S1
branch:
created: 2026-11-20
acceptance: Each model of the list has a model document (at most 120 lines) and each assumption of it has a record (at most 60 lines), and the table of the model document names each record.
---
Owner request, 2026-11-20: each model has one short model document, and each assumption
is a choice with one record. Templates: `docs/models/TEMPLATE.md` and
`docs/assumptions/TEMPLATE.md`. The first examples are `docs/models/auto-path-model.md`
and `docs/assumptions/A-001-terminal-growth.md`.

Models, one at a time, with the agent `model-documenter`:
1. The automatic path model: the other records of its table (equity risk premium,
   risk-free rate, horizon, beta, SBC).
2. The driver engine (`rust/src/dcf/driver.rs`) and the IBM driver model. Point to
   `analysis/IBM/REVIEW.md` and `DRIVER-REVIEW.md`.
3. The classic engine (`rust/src/dcf/classic.rs`).
4. The path engine (`rust/src/dcf/paths.rs`).
5. The bond reconciliation (`fa recon`).
6. The rate models (`fa models`).
7. The option backtester (`fa trade backtest`).

A person or a review decides each choice. The agent writes the record and does not make
the choice.

**2026-12-23 (Head of Fundamental Research, by order of the Head of Staff).** The work of parts 1 to 4 starts. Quality and Risk stays the gate.
State before the work: `docs/models/driver-and-classic-engines.md` has parts 2 and 3. A-022 to A-026 have the five records that part 1 names.
Open: the path engine (part 4) has no document, and the choices inside the four engines that have no record are not listed.
Parts 5 to 7 belong to Quantitative Research. Documents of them exist: `treasury-fit-rich-cheap.md`, `short-rate-models.md`,
`option-bot-backtest.md`. That head decides if they are complete.

## Gap list of parts 1 to 4 (2026-12-23, agent `model-documenter`)

Done: `docs/models/path-engine.md`; records A-057 to A-062; the table of `driver-and-classic-engines.md`.
Part 1 (the five records), part 2 and part 3 had documents before. No value and no code changed.
The rows A-057, A-060 and A-061 are in the table of `auto-path-model.md`. The register of the code (`fa dcf assumptions`) names the records A-023 to A-026.

| Engine | Choice (code) | Record |
|---|---|---|
| Path, driver | Limits of the terminal growth (`paths.rs:969-983`, `driver.rs:18`) | A-057 |
| All | Paths, seed, cut after correlation, matrix refusal | A-058 |
| Path | Process form, shocks, terminal base, file defaults | A-059 |
| Automatic | Independence of the draws (`auto.rs:1856`) | A-060 |
| Automatic | Limits and short-history constants (`auto.rs:39` and others) | A-061 |
| Classic | History rules, defaults, guards, net debt (`classic.rs`, `scenarios.rs:141`) | A-062 |
| Automatic | Other choices of the builder | A-001 to A-003, A-010, A-011, A-020, A-022 to A-026, A-038, A-039, A-047 |
| Classic | Presets and verdict | A-018, A-019 |
| Driver, IBM | Drivers, correlations, mix, SBC, E/V, one WACC, one draw for each path | `analysis/IBM/REVIEW.md`, `DRIVER-REVIEW.md` (closed; no record) |

Choices that stay without a record (no review of these files):
1. `analysis/JNJ/driver_model.toml` and `analysis/ANT/driver_model.toml`: all drivers and correlations (first passes).
2. `analysis/ANT/driver_model_paths.toml`: all parameters and correlations.
3. `analysis/IBM/driver_model_paths.toml` (a comparison file): the smaller drawn std, the shock sizes,
   persistence 0.15, `half_life = inf`, the shock correlations.
4. `analysis/NVDA/driver_model_paths.toml`: the parts that A-004 to A-008 do not cover (for example beta 1.681,
   the failure hazard, the start of the margin). Not compared line by line.
5. DUOL presets and net debt (`scenarios.rs:78-124`): A-019 names them as a first pass; no reason.
6. Small: `--implied-param` search range of 5 std (`paths_cli.rs:144`, `cli.rs:281`); CIR scheme constant 1.5
   (`pathrate.rs:22`, no file uses CIR); the backtest constants (`backtest.rs:30-35`, not one of the four engines).

No source, with a large effect: the terminal limit by the growth target (A-057), the independence of the draws
(A-060, the P10), the derived margin of the classic engine (A-062, not measured).

**2026-12-23: parts 1 to 4 are done** (pull requests 660 and 662; Quality and Risk passed both). The ticket goes to Quantitative Research for parts 5 to 7:
that head decides if the three documents above are complete. The choices without a record in the list above are no work of this ticket.
