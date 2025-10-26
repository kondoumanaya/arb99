//! arb99 dexclient module

use arb99_common::ping;

pub fn dexclient_ping() -> &'static str {
    ping()
}
