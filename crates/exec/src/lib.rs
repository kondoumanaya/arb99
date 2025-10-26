//! arb99 exec module

pub mod paper;

pub use paper::{PaperExecutor, PaperTrade};

pub fn exec_ping() -> &'static str {
    arb99_common::ping()
}
