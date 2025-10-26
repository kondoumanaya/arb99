//! arb99 dataplane module

use arb99_common::ping;

pub mod fx;
pub mod orderbook;
pub mod vwap;

pub use fx::FxManager;
pub use orderbook::OrderBook;
pub use vwap::VwapCalculator;

pub fn dataplane_ping() -> &'static str {
    ping()
}
