//! The paper broker of `fa algo`: LIMIT orders to the Alpaca PAPER account, and nothing else.
//!
//! Only this folder and `targets_run.rs` hold order code (the tripwire `no_order_code_in_the_repo` checks it). The rules
//! are the controls 0 to 8 of `docs/QUALITY-STANDARDS.md` section 8:
//!
//! 1. Endpoint: `PAPER_HOST` is a constant. `paper_url` builds each URL from it, `host_is_paper` compares the parsed
//!    host exactly, and `RealTransport` follows no redirect. No variable and no option changes the host.
//! 2. Keys: only `ALPACA_PAPER_KEY_ID` and `ALPACA_PAPER_SECRET_KEY`. The account check runs before the first order.
//!    The Alpaca documentation (account object, read 2026-11-25) has no field that says "paper". The check is the
//!    host constant (a live key does not work on the paper host) plus a successful account call whose status is
//!    `ACTIVE` or `PAPER_ONLY`, with no block. No key, token or account number goes to a file or the output.
//! 3. Limits: `LIMITS`. A limit that cannot be read or checked refuses the order (`check_order`).
//! 4. Stops: the kill file, the loss stops and the end time cancel all open orders, KEEP the position, write the log line and send no new order.
//!    A person closes a position. The simulator flattens its own position for its P&L only.
//! 5. `client_order_id`: unique, at most 128 characters, kept in the journal; an id of the journal is never sent again.
//! 6. Caps: day orders, limit orders, no margin, no option, at most `LIMITS.orders_per_min` orders a minute.
//! 7. The order journal holds the order, the broker reply and the simulator fill of the same decision.
//! 8. Long only in step A: a sell that would make the position negative is refused.
//!
//! Without `--send` the hook has NO transport (`Mode::DryRun`): it cannot make a request.

use super::engine::{DecisionCtx, OrderHook, Stop};
use super::option::{self, Instrument, OptionFeed};
use super::report_form::{ReportForm, VerdictResult};
use super::scorecard;
use super::{Input, Side};
use crate::market::keys::{read_key, scrub_all};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
// The exact host of a URL (no user part, no port, no backslash, no white space): one function, in the data module.
use crate::market::alpaca::exact_host;
use super::{cli, engine, marker_present, source, targets};

mod account;
pub use account::*;
mod broker_read;
pub use broker_read::*;
mod broker_state;
pub use broker_state::*;
mod envelope;
pub use envelope::*;
mod gate;
pub use gate::*;
mod helpers;
pub use helpers::*;
mod history;
pub use history::*;
mod hook;
pub use hook::*;
mod hook_close;
mod hook_option;
mod hook_orders;
mod hook_start;
mod host;
pub use host::*;
mod ledger;
pub use ledger::*;
mod limits;
pub use limits::*;
mod report;
pub use report::*;
mod report_data;
pub use report_data::*;
mod running;
pub use running::*;
mod sleeves;
pub use sleeves::*;
mod stops;
pub use stops::*;
mod tasks;
pub use tasks::*;
mod transport;
pub use transport::*;

#[cfg(test)]
mod account_tests;
#[cfg(test)]
mod broker_state_tests;
#[cfg(test)]
mod envelope_tests;
#[cfg(test)]
mod gate_tests;
#[cfg(test)]
mod helpers_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod hook_close_tests;
#[cfg(test)]
mod hook_option_tests;
#[cfg(test)]
mod hook_start_tests;
#[cfg(test)]
mod hook_sync_tests;
#[cfg(test)]
mod hook_tests;
#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod ledger_tests;
#[cfg(test)]
mod limits_tests;
/// The stop markers of a test broker (`/v2/watchlists`): the list, a failed read, a failed write. A write of a name that exists gets HTTP 422 (the
/// reply of the broker for a used name, documentation of `POST /v2/watchlists`). `created_at` is the date of the name at `time` UTC.
#[cfg(test)]
pub mod marker_mock;
#[cfg(test)]
mod report_admission_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod running_tests;
#[cfg(test)]
mod stops_tests;
#[cfg(test)]
mod tasks_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod transport_tests;
