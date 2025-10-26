use arb99_common::{now_ms, ComparisonResult, Result, Side, TimestampMs};
use std::sync::atomic::{AtomicU64, Ordering};

static TRADE_ID_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct PaperTrade {
    pub trade_id: u64,
    pub side: Side,
    pub cex_price: f64,
    pub dex_price: f64,
    pub quantity: f64,
    pub ev_bp: i64,
    pub timestamp: TimestampMs,
    pub success: bool,
}

pub struct PaperExecutor {
    enabled: bool,
}

impl PaperExecutor {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub async fn execute_paper_trade(
        &self,
        result: &ComparisonResult,
        cex_price: f64,
        dex_price: f64,
        quantity: f64,
    ) -> Result<Option<PaperTrade>> {
        if !self.enabled || !result.triggered {
            return Ok(None);
        }

        let trade_id = TRADE_ID_COUNTER.fetch_add(1, Ordering::SeqCst);

        let side = if cex_price > dex_price {
            Side::Buy
        } else {
            Side::Sell
        };

        let trade = PaperTrade {
            trade_id,
            side,
            cex_price,
            dex_price,
            quantity,
            ev_bp: result.ev_bp,
            timestamp: now_ms(),
            success: true,
        };

        tracing::info!(
            trade_id = trade.trade_id,
            side = ?trade.side,
            ev_bp = trade.ev_bp,
            "Paper trade executed"
        );

        Ok(Some(trade))
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }
}

impl Default for PaperExecutor {
    fn default() -> Self {
        Self::new(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arb99_common::LatencyMetrics;

    fn create_test_result(triggered: bool, ev_bp: i64) -> ComparisonResult {
        ComparisonResult {
            ev_bp,
            triggered,
            reasons: vec![],
            uncomparable_reason: None,
            latency: LatencyMetrics {
                compare_age_diff_ms: 100,
                quote_to_submit_ms: 150,
            },
        }
    }

    #[tokio::test]
    async fn test_paper_executor_enabled() {
        let executor = PaperExecutor::new(true);
        let result = create_test_result(true, 50);

        let trade = executor
            .execute_paper_trade(&result, 100.0, 99.5, 10.0)
            .await
            .unwrap();

        assert!(trade.is_some());
        let trade = trade.unwrap();
        assert_eq!(trade.ev_bp, 50);
        assert_eq!(trade.side, Side::Buy);
        assert!(trade.success);
    }

    #[tokio::test]
    async fn test_paper_executor_not_triggered() {
        let executor = PaperExecutor::new(true);
        let result = create_test_result(false, 5);

        let trade = executor
            .execute_paper_trade(&result, 100.0, 99.95, 10.0)
            .await
            .unwrap();

        assert!(trade.is_none());
    }

    #[tokio::test]
    async fn test_paper_executor_disabled() {
        let executor = PaperExecutor::new(false);
        let result = create_test_result(true, 50);

        let trade = executor
            .execute_paper_trade(&result, 100.0, 99.5, 10.0)
            .await
            .unwrap();

        assert!(trade.is_none());
    }

    #[tokio::test]
    async fn test_trade_id_increment() {
        let executor = PaperExecutor::new(true);
        let result = create_test_result(true, 50);

        let trade1 = executor
            .execute_paper_trade(&result, 100.0, 99.5, 10.0)
            .await
            .unwrap()
            .unwrap();
        let trade2 = executor
            .execute_paper_trade(&result, 100.0, 99.5, 10.0)
            .await
            .unwrap()
            .unwrap();

        assert!(trade2.trade_id > trade1.trade_id);
    }
}
