//! The DCF engines in Rust: the classic engine (`classic`), the driver engine (`driver`),
//! the scenario presets (`scenarios`), the verdict (`verdict`) and the driver models as
//! data (`model`).
//!
//! The random numbers are the same as those of numpy (`nprandom`), so each number that
//! the Python engines published is the same here (tests: `tests.rs`, fixtures in
//! `rust/tests/fixtures/dcf/`).

use std::fmt;

pub mod analysis;
pub mod auto;
pub mod auto_attribute;
pub mod auto_baserate;
pub mod auto_cli;
pub mod auto_cmd;
pub mod blind;
pub mod bridge;
pub mod auto_implied;
pub mod auto_price;
pub mod auto_bank;
pub mod auto_bank_cli;
pub mod auto_insurer;
pub mod auto_insurer_cli;
pub mod auto_utility;
pub mod auto_utility_cli;
pub mod auto_reit;
pub mod auto_reit_cli;
pub mod auto_pit;
pub mod auto_roll;
pub mod outside_check;
pub mod outside_owners;
pub mod auto_roll_score;
pub mod auto_premium;
pub mod assumptions;
pub mod auto_reality;
pub mod auto_returns;
pub mod backtest;
pub mod calib_bands;
pub mod calib_report;
pub mod calibrate;
pub mod classic;
pub mod cli;
pub mod debt_check;
pub mod debt_market;
pub mod driver;
pub mod excess_return;
pub mod float_level_rank;
pub mod float_persist;
pub mod float_proxy;
pub mod float_proxy_check;
pub mod fund_value;
pub mod market;
pub mod market_jst;
pub mod market_jst_score;
pub mod market_score;
pub mod miner;
pub mod model;
pub mod nprandom;
pub mod pathrate;
pub mod paths;
pub mod paths_cli;
pub mod process;
pub mod panel;
pub mod scenarios;
pub mod share_basis;
pub mod share_check;
pub mod sleeve;
pub mod stats;
pub mod verdict;
pub mod walkforward;
pub mod wf_float;
pub mod wf_seen;
pub mod wf_v6;
pub mod wf_power;
pub mod wf_stats;
mod ziggurat_tables;

#[cfg(test)]
mod debt_market_tests;
#[cfg(test)]
mod auto_utility_tests;
#[cfg(test)]
mod auto_bank_tests;
#[cfg(test)]
mod auto_insurer_tests;
#[cfg(test)]
mod auto_reit_tests;
#[cfg(test)]
mod bridge_tests;
#[cfg(test)]
mod paths_tests;
#[cfg(test)]
mod sleeve_tests;
#[cfg(test)]
mod miner_tests;
#[cfg(test)]
mod calibrate_tests;
#[cfg(test)]
mod runner_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wf_v6_tests;

/// An error of an engine: the input is not valid, or a result is not defined.
#[derive(Debug, Clone, PartialEq)]
pub struct DcfError(pub String);

impl fmt::Display for DcfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DcfError {}

/// A seed from the clock, for runs without a seed.
pub(crate) fn clock_seed() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    (n as u64 ^ (n >> 64) as u64) & 0xFFFF_FFFF
}
