# Design: paper orders from a scheduled cloud task (2026-11-30)

Decision of the Head of Staff (2026-11-30, owner word in `chiefs/louellet-git/staff/RECORD.md`): `--send` may run in
a scheduled cloud task, Alpaca PAPER account only. Section 8 of `docs/QUALITY-STANDARDS.md` does not change. Step A
(1 SPY share, limit, day, long only) before step B. A dry-run firing before the first `--send` firing.

## (a) The approved task, not any session
- A committed file `trading/algo/order-tasks.toml` holds one entry: name `paper-spy-step-a`, the owner word date
  2026-11-30, an end date 2026-12-31 (a new review renews it), and the exact arguments it permits (strategy demo,
  symbol SPY, broker alpaca-paper, the --until time).
- In a Claude Code or cloud session (CLAUDECODE or CCR_* set), `--send` is refused unless the command also has
  `--order-task paper-spy-step-a`, the entry is in date, and the other arguments equal the entry. A session that
  passes `--send` by error, with no task name or other arguments, is refused as today. The laptop and the host keep
  the order-host file rule. This is a guard against a mistake, not against a person (as control 2 says today).
- The marker of a scheduled firing, checked in addition to the order-task file: in a session, the order task sends only when
  `CLAUDE_CODE_ENTRYPOINT` equals `remote_trigger` (a test firing on 2026-11-30 showed this value and `CLAUDE_CODE_SESSION_ATTENDED=0`).
  Other values (an interactive session) are refused before any key is read. A dry run is allowed in any session.

## (b) Keys
- The task sets `ALPACA_PAPER_KEY_ID="$APCA_API_KEY_ID"`, `ALPACA_PAPER_SECRET_KEY=proxy-injected` and, for the data host, `APCA_API_SECRET_KEY=proxy-injected`; the proxy
  adds the real secret. The code still reads only `ALPACA_PAPER_*` and the paper host constant. The account check
  stays (status ACTIVE, no block flag, USD). The environment holds no key for the live host (Head of Staff, checked
  2026-11-30). No key in a file or a log (no change).

## (c) State between firings (each firing is a new container)
- From the broker at the start of each firing: the positions; the open orders with our client id prefix; the
  orders of the day with our prefix and their fills (the 2% daily stop, the 10-a-day cap, the next client id); the
  sleeve peak from the account equity history (the 10% sleeve stop). No local state is needed for a control.
- A position in SPY that equals the net fills of our own orders is ours: the run continues it (the demo exits at
  z crossing 0). Any other position, or any difference, refuses the start (control 4 unchanged: no close at a stop).
- Kill: a committed file `trading/algo/KILL` on main stops every firing at its start. The checkout of a firing is fixed when the firing
  starts, so the run reads it from origin: at the start of each chunk it runs `git fetch origin main` and `git cat-file -e
  origin/main:trading/algo/KILL`. The file exists, or the fetch or the read fails: the run stops (fail closed). Only a clean "does not exist"
  lets it go. A commit to main goes through a pull request, so this is the SLOW stop. A running chunk lasts at most 9 minutes.
- Log (control 7): the firing prints its journal lines and the summary (no account number) in its own transcript;
  the broker keeps each order and fill by client id. The data store is public now, so no log goes there. Decision
  for the Head of Staff: a private journal repo, or the store set private, or the transcript as the log for now.

## (d) How the person stops it
The fast stop: 1. Pause or delete the scheduled task (Claude app), then 2. disable trading in the Alpaca dashboard. The slow stop: 3. commit
`trading/algo/KILL` to main through a pull request. A chunk that runs lasts at most 9 minutes; the task, once paused, starts no new chunk.

## (e) Runs
- One firing on each market day at 10:00 New York (15:00 UTC in winter), one run until 11:55 New York in the
  background of the firing session, then the firing reads the summary and ends. The 20-minute window of the demo
  warms up from the last 20 one-minute bars of the data host at the start (no 20-minute wait).
- Why one firing: each firing is a new session with its own model cost; one a day keeps the cost small. More
  firings (hourly) give a shorter loss of control, at about six times the cost. Decision for the Head of Staff.

## Code changes (one agent, one gate "Order code (paper only)")
1. `--order-task` and `trading/algo/order-tasks.toml`, with tests (refused without it, with other arguments, after
   the end date). 2. State from the broker (positions, the day's orders and fills, the equity peak), with mock tests;
   the journal stays for the laptop and the host. 3. The committed `trading/algo/KILL` check. 4. The warm-up from
   bars. 5. Docs: `docs/models/algo-engine.md`, the plan, `docs/guides/algo-host-gcp.md` (the host becomes an option).

## Decisions of the Head of Staff (2026-11-30) and facts of Technology
- Log: the firing transcript plus the broker records for now (every journal line is also printed; no key, no
  account number); Quality and Risk says if this meets control 7 for the interim. When `fa-data` is private, the log
  goes there.
- One firing a day at 10:00 New York, until 11:55. Technology could not confirm that a firing keeps a 2-hour
  command alive while the turn is idle, and a fresh firing had no push access to the store. So the firing runs the
  command in chunks of at most 9 minutes (`--until` now + 9 minutes, up to 11:55), one after the other in one turn;
  each chunk reads its state from the broker again. No push is needed: the state is at the broker, KILL is read
  from the checkout of main.
- A position at the start that is not equal to the net fills of our own orders: the run stops (control 4) and the
  head tells the Head of Staff.
- The prompt of the task is fixed text: it runs the command of the order-task file in chunks and reports; it takes
  no other order action and no decision. The task id goes to the Head of Staff. Fast stop: pause the task (the Head
  of Staff, Technology or this head). Slow stop: `trading/algo/KILL` on main (through a pull request).
- Before the first dry-run firing: one test firing with no order (`env | cut -d= -f1 | sort`, the repo state, one
  9-minute chunk timing) to see the firing environment.

## Corrections after the gate (2026-11-30)
- Key and account. `$APCA_API_KEY_ID` in this cloud environment is the paper account key of the person `louellet-git` (Luc). He set it in the
  environment (Head of Technology, 2026-11-25: "the cloud proxy key is Luc's"). The Head of Staff checked on 2026-11-30 that `GET /v2/account` on the paper
  host answers status ACTIVE. `merlan1996` uses an own account and own keys and is not part of this task.
- Control 0 (terms). A scheduled cloud task of this repo counts as the person's own use: own account, own code. The key passes through the session proxy of the
  cloud environment, which is a third party that holds the secret (the task sets only `proxy-injected` as the secret). The terms read are in
  `docs/DATA-SOURCES.md`, section "Alpaca paper trading".
- Two processes at the same time. The run reads the open orders and our orders of today from the broker before each send. An order that this process did not send
  stops the run, and a refused client id is not adopted.
- The firing environment also needs `APCA_API_SECRET_KEY=proxy-injected`: the data client reads the `APCA_` pair.
- All other options are pinned in a task run: `--stale-secs`, `--max-pos`, `--max-loss`, `--spread-share`, `--latency-ms`, `--fee` and `--date` are refused.
- The file `order-tasks.toml` is read from the working tree, so a session can edit it. It is a guard against a mistake, not against a person.
