//! arb99 dataplane module

use arb99_common::ping;

pub fn dataplane_ping() -> &'static str {
    ping()
}
