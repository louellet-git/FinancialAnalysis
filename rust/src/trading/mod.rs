//! Backtester and paper trader for the SPY/QQQ option bots (moved from the Python package `trading/`).
//!
//! The bars are stored files in a CSV cache (format: `fetch`; no download since 2026-12-23). The backtester reads the
//! cache, runs each bot on its own account, and prints a leaderboard. `paper` runs the bots forward
//! on the cache and prices the new signals on the Alpaca indicative chain (`--no-live`: with the model). All option prices are MODEL prices (see `pricing`). The code sends no order
//! to a broker.

// The code keeps the shape of the Python expressions (float operation order, NaN behavior), so a
// few style lints are off on purpose.
#![allow(
    clippy::manual_range_contains,
    clippy::manual_clamp,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::too_many_arguments,
    clippy::manual_is_multiple_of
)]

pub mod algo;
pub mod base_sleeve;
pub mod bots;
pub mod calendar;
pub mod chain;
pub mod cli;
pub mod data;
pub mod engine;
pub mod fetch;
pub mod grids;
pub mod insurer;
pub mod insurer_blind;
pub mod metrics;
pub mod paper;
pub mod premium;
pub mod pricecheck;
pub mod pricing;
pub mod stats;
pub mod strategy;
pub mod structures;
