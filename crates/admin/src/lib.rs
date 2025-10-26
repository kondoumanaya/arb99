//! arb99 admin module

pub mod api;

pub use api::{AdminApi, AdminState};

pub fn admin_ping() -> &'static str {
    arb99_common::ping()
}
