//! arb99 common module - shared types and utilities

use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

pub fn ping() -> &'static str {
    "pong"
}

pub type TimestampMs = i64;

pub type BasisPoints = i64;

pub type Price = f64;

pub type Quantity = f64;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TradingPair {
    pub base: String,
    pub quote: String,
}

impl fmt::Display for TradingPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.base, self.quote)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Venue {
    Bybit,
    Binance,
    Jupiter,
}

impl fmt::Display for Venue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Venue::Bybit => write!(f, "bybit"),
            Venue::Binance => write!(f, "binance"),
            Venue::Jupiter => write!(f, "jupiter"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BotMode {
    Active,
    Monitoring,
    Canary,
}

impl fmt::Display for BotMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BotMode::Active => write!(f, "active"),
            BotMode::Monitoring => write!(f, "monitoring"),
            BotMode::Canary => write!(f, "canary"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UncomparableReason {
    RateLimit,
    AgeDiff,
    DexTimeout,
    FxMissing,
    BookEmpty,
    Incomplete,
    Exception,
}

impl fmt::Display for UncomparableReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UncomparableReason::RateLimit => write!(f, "rate_limit"),
            UncomparableReason::AgeDiff => write!(f, "age_diff"),
            UncomparableReason::DexTimeout => write!(f, "dex_timeout"),
            UncomparableReason::FxMissing => write!(f, "fx_missing"),
            UncomparableReason::BookEmpty => write!(f, "book_empty"),
            UncomparableReason::Incomplete => write!(f, "incomplete"),
            UncomparableReason::Exception => write!(f, "exception"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CexQuote {
    pub vwap: Price,
    pub qty: Quantity,
    pub ts_ms: TimestampMs,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DexQuote {
    pub quote_price: Price,
    pub route_id: String,
    pub ts_ms: TimestampMs,
    pub age_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FxBasis {
    pub basis_bp: BasisPoints,
    pub source: Venue,
    pub age_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonInput {
    pub cex: CexQuote,
    pub dex: DexQuote,
    pub fx: Option<FxBasis>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyMetrics {
    pub compare_age_diff_ms: i64,
    pub quote_to_submit_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonResult {
    pub ev_bp: BasisPoints,
    pub triggered: bool,
    pub reasons: Vec<String>,
    pub uncomparable_reason: Option<UncomparableReason>,
    pub latency: LatencyMetrics,
}

#[derive(Error, Debug)]
pub enum Arb99Error {
    #[error("Network error: {0}")]
    Network(String),

    #[error("Parse error: {0}")]
    Parse(String),

    #[error("Timeout: {0}")]
    Timeout(String),

    #[error("Rate limit exceeded")]
    RateLimit,

    #[error("Invalid configuration: {0}")]
    Config(String),

    #[error("Orderbook error: {0}")]
    Orderbook(String),

    #[error("Execution error: {0}")]
    Execution(String),

    #[error("Internal error: {0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, Arb99Error>;

pub fn now_ms() -> TimestampMs {
    chrono::Utc::now().timestamp_millis()
}

pub fn price_diff_to_bp(price1: Price, price2: Price) -> BasisPoints {
    ((price1 - price2) / price2 * 10000.0) as BasisPoints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ping() {
        assert_eq!(ping(), "pong");
    }

    #[test]
    fn test_price_diff_to_bp() {
        assert_eq!(price_diff_to_bp(101.0, 100.0), 100);
        assert_eq!(price_diff_to_bp(100.5, 100.0), 50);
        assert_eq!(price_diff_to_bp(99.0, 100.0), -100);
    }

    #[test]
    fn test_trading_pair_display() {
        let pair = TradingPair {
            base: "SOL".to_string(),
            quote: "USDC".to_string(),
        };
        assert_eq!(pair.to_string(), "SOL/USDC");
    }
}
