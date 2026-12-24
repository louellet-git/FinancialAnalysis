//! The engine: the paper simulator, the risk stops, the journal and the daily summary.
//!
//! Simulator rules (stated, all in memory):
//! - A buy fills at `mid + spread_share * half spread` (1.0 = the ask), a sell at `mid - ...` (1.0 = the bid).
//! - An order fills on the first LATER input whose `read_ms` is at least `decision_ms + latency_ms`, at the bid and
//!   ask of THAT input (never at the input of the decision). A limit that the fill price breaks cancels the order.
//!   No partial fills, no queue, no market impact.
//! - Bar mode: the strategy decides on a bar close (kind `bar`) and the order fills at the open of the next bar
//!   (kind `bar_open`). A bar has no time inside it, so `latency_ms` does not apply: the real latency is the time
//!   from the close to the next open (0 for bars that follow each other). The `bar_open` inputs only fill, mark
//!   and check the stops: the strategy does not see them.
//! - Fee: `fee` USD for each share. P&L is marked at the mid. Cash starts at 0, so equity is the net P&L.
//! - A stop (kill file, end time, max loss, end of input) cancels the pending orders and closes the
//!   position at once at the present input, with no latency.
//!
//! Risk order for each input: kill file, end time, fills that are due, mark and max loss, strategy.

use super::{Input, Intent, Side, Strategy};
use crate::market::alpaca::ny_day;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Config {
    pub max_pos: i64,
    /// Reject an order that would make the position negative (the paper broker is long only in step A).
    pub long_only: bool,
    pub max_loss: f64,
    pub spread_share: f64,
    pub latency_ms: i64,
    pub fee: f64,
    /// Seconds of the New York day.
    pub until_secs: i64,
    pub stop_file: PathBuf,
    /// A second kill file: the committed `trading/algo/KILL` of the repo checkout (a cloud order task). `None` in a replay.
    pub kill_file: Option<PathBuf>,
    /// The name of the data source, printed in the summary (for example `alpaca iex quotes`).
    pub feed: String,
}

impl Config {
    pub fn to_json(&self) -> Value {
        json!({"max_pos": self.max_pos, "long_only": self.long_only, "max_loss": self.max_loss, "spread_share": self.spread_share, "latency_ms": self.latency_ms,
               "fee": self.fee, "until_secs_new_york": self.until_secs, "stop_file": self.stop_file.display().to_string(), "kill_file": self.kill_file.as_ref().map(|p| p.display().to_string()), "feed": self.feed})
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Kill,
    Until,
    MaxLoss,
    /// The order hook asked for a stop (its own loss stop, or three API errors in a row).
    Broker,
    EndOfInput,
}

impl Stop {
    pub fn label(self) -> &'static str {
        match self {
            Stop::Kill => "kill file",
            Stop::Until => "end time",
            Stop::MaxLoss => "max loss",
            Stop::Broker => "broker stop",
            Stop::EndOfInput => "end of input",
        }
    }
}

struct Pending {
    id: usize,
    side: Side,
    qty: i64,
    limit: Option<f64>,
    decision_ms: i64,
    /// The sequence number of the input of the decision: an order never fills on it.
    seq: usize,
}

/// What a replay must reproduce: the decisions, without the measured times.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub decision_ms: i64,
    pub side: Side,
    pub qty: i64,
}

#[derive(Debug, Clone)]
pub struct Summary {
    pub strategy: String,
    pub inputs: usize,
    pub decisions: usize,
    pub rejected: usize,
    pub fills: usize,
    pub pnl_gross: f64,
    pub fees: f64,
    pub pnl_net: f64,
    pub max_drawdown: f64,
    pub final_pos: i64,
    pub compute_median_ms: f64,
    pub compute_p99_ms: f64,
    pub stop: Stop,
    pub config: Value,
    pub feed: String,
}

impl Summary {
    pub fn to_json(&self) -> Value {
        json!({
            "strategy": self.strategy, "inputs": self.inputs, "decisions": self.decisions, "rejected": self.rejected,
            "fills": self.fills, "pnl_gross": self.pnl_gross, "fees": self.fees, "pnl_net": self.pnl_net,
            "max_drawdown": self.max_drawdown, "final_pos": self.final_pos,
            "decision_latency_median_ms": self.compute_median_ms, "decision_latency_p99_ms": self.compute_p99_ms,
            "stop": self.stop.label(), "note": "simulated fills, model prices, a pipe test", "feed": self.feed, "config": self.config,
            "limits": super::LIMITS, "loss_stop": "approximate"
        })
    }
    pub fn text(&self) -> String {
        format!(
            "summary {} (feed: {}): inputs {}, decisions {}, rejected {}, fills {}, P&L gross (simulated) {:.2} USD, fees {:.2} USD, P&L net (simulated) {:.2} USD, max drawdown (simulated) {:.2} USD, final position {}, decision latency median {:.3} ms p99 {:.3} ms, stop: {}\n{}",
            self.strategy, self.feed, self.inputs, self.decisions, self.rejected, self.fills, self.pnl_gross, self.fees, self.pnl_net, self.max_drawdown, self.final_pos, self.compute_median_ms, self.compute_p99_ms, self.stop.label(), super::LIMITS
        )
    }
}

/// One decision of the strategy, after the engine checks (max position, long only). `pos_before` is the simulator position
/// after the pending orders, before this decision.
pub struct DecisionCtx<'a> {
    pub id: usize,
    pub side: Side,
    pub qty: i64,
    pub limit: Option<f64>,
    pub pos_before: i64,
    pub input: &'a Input,
}

/// A receiver of the decisions. The paper broker (`paper/`) is the only one. The engine keeps its own simulator fill: the
/// hook gets the simulator result for each decision, so that the journal can show both next to each other.
pub trait OrderHook {
    /// Called for each valid input before the engine acts (the hook reads the state of its orders).
    fn poll(&mut self, input: &Input);
    fn decision(&mut self, ctx: &DecisionCtx);
    /// The simulator fill, or the cancel of the simulator, of decision `id` (the journal record).
    fn sim_result(&mut self, id: usize, record: &Value);
    /// A stop: cancel the open orders and close the position. `sim` is the simulator close (the journal record).
    fn stop(&mut self, why: Stop, input: &Input, sim: Option<&Value>);
    /// A reason to stop at once (a loss stop of the hook, three API errors in a row).
    fn stop_request(&self) -> Option<String>;
    /// The end of the run: write what is open.
    fn finish(&mut self);
    /// The differences between the broker and the simulator that the hook found since the last call (an order that ended with another filled
    /// quantity than the simulator fill of its decision). The engine moves its own position to follow the broker; it never sends an order for this.
    fn take_syncs(&mut self) -> Vec<BrokerSync> {
        vec![]
    }
}

/// One difference between the broker and the simulator for one decision. The engine position moves by `side.sign() * (broker_qty - sim_qty)`, at
/// `price` (the broker fill price, the simulator fill price that is undone, or the mid of the input when neither is known).
#[derive(Debug, Clone, PartialEq)]
pub struct BrokerSync {
    pub decision_id: Option<usize>,
    pub side: Side,
    pub broker_qty: i64,
    pub sim_qty: i64,
    pub price: Option<f64>,
}

pub struct Engine<S: Strategy> {
    cfg: Config,
    strat: S,
    pos: i64,
    cash: f64,
    fees: f64,
    pending: Vec<Pending>,
    inputs: usize,
    fills: usize,
    rejected: usize,
    decisions: Vec<Decision>,
    compute_ms: Vec<f64>,
    peak: f64,
    max_dd: f64,
    last: Option<Input>,
    pub stopped: Option<Stop>,
    pub journal: Vec<Value>,
    sink: Option<Box<dyn Write>>,
    hook: Option<Box<dyn OrderHook>>,
    next_id: usize,
}

impl<S: Strategy> Engine<S> {
    pub fn new(cfg: Config, strat: S, sink: Option<Box<dyn Write>>) -> Self {
        Engine { cfg, strat, pos: 0, cash: 0.0, fees: 0.0, pending: vec![], inputs: 0, fills: 0, rejected: 0, decisions: vec![], compute_ms: vec![], peak: 0.0, max_dd: 0.0, last: None, stopped: None, journal: vec![], sink, hook: None, next_id: 0 }
    }

    /// Connect an order hook (the paper broker). The simulator stays as it is.
    pub fn with_hook(mut self, hook: Box<dyn OrderHook>) -> Self {
        self.hook = Some(hook);
        self
    }

    /// Start with a position that the broker holds already (a run that continues it): `qty` shares at `entry` USD. The simulator then
    /// can sell it by the rule. Its P&L is the move since the entry price.
    pub fn with_start_position(mut self, qty: i64, entry: f64) -> Self {
        self.pos = qty;
        self.cash = -(qty as f64) * entry;
        self
    }

    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }
    pub fn position(&self) -> i64 {
        self.pos
    }

    fn write(&mut self, v: Value) {
        if let Some(s) = self.sink.as_mut() {
            let _ = writeln!(s, "{v}");
            let _ = s.flush();
        }
        self.journal.push(v);
    }

    fn pnl_at(&self, mid: f64) -> f64 {
        self.cash + self.pos as f64 * mid
    }

    fn mark(&mut self, mid: f64) -> f64 {
        let pnl = self.pnl_at(mid);
        self.peak = self.peak.max(pnl);
        self.max_dd = self.max_dd.max(self.peak - pnl);
        pnl
    }

    /// Returns the journal record of the fill or of the cancel.
    fn fill(&mut self, side: Side, qty: i64, limit: Option<f64>, decision_ms: i64, inp: &Input, why: &str) -> Value {
        let half = (inp.ask - inp.bid) / 2.0;
        let price = inp.mid() + side.sign() as f64 * self.cfg.spread_share * half;
        let broken = limit.is_some_and(|l| (side == Side::Buy && price > l) || (side == Side::Sell && price < l));
        let side_text = format!("{side:?}").to_lowercase();
        if broken {
            let rec = json!({"kind": "cancel", "reason": "limit", "quote_ms": inp.quote_ms, "decision_ms": decision_ms, "side": side_text, "qty": qty, "limit": limit, "fill_price": price});
            self.write(rec.clone());
            return rec;
        }
        let fee = self.cfg.fee * qty as f64;
        self.cash -= side.sign() as f64 * qty as f64 * price + fee;
        self.fees += fee;
        self.pos += side.sign() * qty;
        self.fills += 1;
        let pnl = self.mark(inp.mid());
        let rec = json!({
            "kind": "fill", "why": why, "input_kind": inp.kind, "quote_ms": inp.quote_ms, "decision_ms": decision_ms, "fill_ms": inp.read_ms,
            "latency_ms": inp.read_ms - decision_ms, "side": side_text, "qty": qty, "fill_price": price,
            "bid": inp.bid, "ask": inp.ask, "fee": fee, "pos": self.pos, "cash": self.cash, "pnl": pnl
        });
        self.write(rec.clone());
        rec
    }

    fn fill_due(&mut self, inp: &Input) {
        let (latency, seq) = (self.cfg.latency_ms, self.inputs);
        // A bar close never fills an order. A bar open fills it at once (a bar has no time inside).
        let eligible = |p: &Pending| p.seq < seq && inp.kind != "bar" && (inp.kind == "bar_open" || p.decision_ms + latency <= inp.read_ms);
        let (due, rest): (Vec<Pending>, Vec<Pending>) = std::mem::take(&mut self.pending).into_iter().partition(|p| eligible(p));
        self.pending = rest;
        for p in due {
            let rec = self.fill(p.side, p.qty, p.limit, p.decision_ms, inp, "order");
            if let Some(h) = self.hook.as_mut() {
                h.sim_result(p.id, &rec);
            }
        }
    }

    /// With a paper broker the engine position follows the broker: each difference that the hook reports moves the position and the cash. No order.
    fn follow_broker(&mut self, inp: &Input) {
        let syncs = match self.hook.as_mut() {
            Some(h) => h.take_syncs(),
            None => return,
        };
        for s in syncs {
            let delta = s.side.sign() * (s.broker_qty - s.sim_qty);
            if delta == 0 {
                continue;
            }
            let price = s.price.filter(|p| p.is_finite() && *p > 0.0).unwrap_or(inp.mid());
            let before = self.pos;
            self.pos += delta;
            self.cash -= delta as f64 * price;
            self.write(json!({"kind": "broker_sync", "decision_id": s.decision_id, "broker_qty": s.broker_qty, "simulator_qty": s.sim_qty, "pos_before": before, "pos": self.pos, "price": price, "quote_ms": inp.quote_ms}));
        }
    }

    fn flatten(&mut self, inp: &Input, why: Stop) {
        if !self.pending.is_empty() {
            let n = self.pending.len();
            let gone = std::mem::take(&mut self.pending);
            self.write(json!({"kind": "cancel", "reason": "stop", "cancelled": n, "quote_ms": inp.quote_ms}));
            if let Some(h) = self.hook.as_mut() {
                for p in gone {
                    h.sim_result(p.id, &json!({"kind": "cancel", "reason": "stop", "quote_ms": inp.quote_ms}));
                }
            }
        }
        let mut sim = None;
        if self.pos != 0 {
            let side = if self.pos > 0 { Side::Sell } else { Side::Buy };
            sim = Some(self.fill(side, self.pos.abs(), None, inp.read_ms, inp, why.label()));
        }
        self.mark(inp.mid());
        self.stopped = Some(why);
        self.write(json!({"kind": "stop", "reason": why.label(), "quote_ms": inp.quote_ms, "pos": self.pos, "pnl": self.pnl_at(inp.mid())}));
        if let Some(h) = self.hook.as_mut() {
            h.stop(why, inp, sim.as_ref());
        }
    }

    /// Process one input. Returns `false` when the engine has stopped.
    pub fn on_input(&mut self, inp: &Input) -> bool {
        if self.stopped.is_some() {
            return false;
        }
        if !inp.valid() {
            self.write(json!({"kind": "bad_input", "quote_ms": inp.quote_ms, "bid": inp.bid, "ask": inp.ask}));
            return true;
        }
        self.inputs += 1;
        self.last = Some(inp.clone());
        if let Some(h) = self.hook.as_mut() {
            h.poll(inp);
        }
        if super::marker_present(&self.cfg.stop_file) || self.cfg.kill_file.as_ref().is_some_and(|k| super::marker_present(k)) {
            self.flatten(inp, Stop::Kill);
            return false;
        }
        if ny_day(inp.read_ms.div_euclid(1000)).1 >= self.cfg.until_secs {
            self.flatten(inp, Stop::Until);
            return false;
        }
        self.fill_due(inp);
        self.follow_broker(inp);
        let pnl = self.mark(inp.mid());
        if pnl <= -self.cfg.max_loss {
            self.flatten(inp, Stop::MaxLoss);
            return false;
        }
        if let Some(why) = self.hook.as_ref().and_then(|h| h.stop_request()) {
            self.write(json!({"kind": "broker_stop", "reason": why, "quote_ms": inp.quote_ms}));
            self.flatten(inp, Stop::Broker);
            return false;
        }
        if inp.kind == "bar_open" {
            return true;
        }
        let projected = self.pos + self.pending.iter().map(|p| p.side.sign() * p.qty).sum::<i64>();
        let t0 = Instant::now();
        let intents = self.strat.on_input(inp, projected);
        let compute = t0.elapsed().as_secs_f64() * 1000.0;
        self.compute_ms.push(compute);
        let mut proj = projected;
        for Intent { side, qty, limit } in intents {
            let side_text = format!("{side:?}").to_lowercase();
            if self.cfg.long_only && proj + side.sign() * qty < 0 {
                self.rejected += 1;
                self.write(json!({"kind": "reject", "reason": "long only", "quote_ms": inp.quote_ms, "decision_ms": inp.read_ms, "side": side_text, "qty": qty, "pos": self.pos}));
                continue;
            }
            let after = proj + side.sign() * qty;
            // The max position clips an order that raises the size of the position.
            let allowed = if after.abs() > proj.abs() { qty - (after.abs() - self.cfg.max_pos).max(0) } else { qty };
            if qty <= 0 || allowed <= 0 {
                self.rejected += 1;
                self.write(json!({"kind": "reject", "reason": "max position", "quote_ms": inp.quote_ms, "decision_ms": inp.read_ms, "side": side_text, "qty": qty, "pos": self.pos}));
                continue;
            }
            let (id, pos_before) = (self.next_id, proj);
            self.next_id += 1;
            proj += side.sign() * allowed;
            self.decisions.push(Decision { decision_ms: inp.read_ms, side, qty: allowed });
            self.write(json!({
                "kind": "decision", "quote_ms": inp.quote_ms, "decision_ms": inp.read_ms, "feed_latency_ms": inp.read_ms - inp.quote_ms,
                "compute_ms": compute, "side": side_text, "qty": allowed, "requested_qty": qty, "limit": limit,
                "bid": inp.bid, "ask": inp.ask, "pos": self.pos, "cash": self.cash, "pnl": pnl
            }));
            self.pending.push(Pending { id, side, qty: allowed, limit, decision_ms: inp.read_ms, seq: self.inputs });
            if let Some(h) = self.hook.as_mut() {
                h.decision(&DecisionCtx { id, side, qty: allowed, limit, pos_before, input: inp });
            }
        }
        true
    }

    /// Close at the end of the input (the engine holds nothing overnight) and make the summary.
    pub fn finish(&mut self) -> Summary {
        if self.stopped.is_none() {
            if let Some(last) = self.last.clone() {
                self.flatten(&last, Stop::EndOfInput);
            } else {
                self.stopped = Some(Stop::EndOfInput);
            }
        }
        if let Some(h) = self.hook.as_mut() {
            h.finish();
        }
        let mid = self.last.as_ref().map(|l| l.mid()).unwrap_or(0.0);
        let net = self.pnl_at(mid);
        let mut c = self.compute_ms.clone();
        c.sort_by(|a, b| a.total_cmp(b));
        let pct = |p: f64| if c.is_empty() { 0.0 } else { c[((p * c.len() as f64).ceil() as usize).clamp(1, c.len()) - 1] };
        Summary {
            strategy: self.strat.name().into(),
            inputs: self.inputs,
            decisions: self.decisions.len(),
            rejected: self.rejected,
            fills: self.fills,
            pnl_gross: net + self.fees,
            fees: self.fees,
            pnl_net: net,
            max_drawdown: self.max_dd,
            final_pos: self.pos,
            compute_median_ms: pct(0.5),
            compute_p99_ms: pct(0.99),
            stop: self.stopped.unwrap_or(Stop::EndOfInput),
            config: self.cfg.to_json(),
            feed: self.cfg.feed.clone(),
        }
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
