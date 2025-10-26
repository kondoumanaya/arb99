//! arb99 dexclient module

use arb99_common::ping;

pub mod h2_client;
pub mod singleflight;
pub mod swr_cache;

pub use h2_client::{H2Client, JupiterQuoteParams};
pub use singleflight::Singleflight;
pub use swr_cache::{CacheStats, SwrCache};

pub fn dexclient_ping() -> &'static str {
    ping()
}
