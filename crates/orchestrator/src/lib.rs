//! arb99 orchestrator module

pub mod compare;
pub mod degrade;
pub mod ev;

pub use compare::Comparator;
pub use degrade::SloMonitor;
pub use ev::{EvCalculator, EvConfig};

pub fn orchestrator_ping() -> &'static str {
    arb99_common::ping()
}
