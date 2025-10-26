use arb99_common::{now_ms, ComparisonInput, DexQuote, Side};
use arb99_dataplane::{OrderBook, VwapCalculator};
use arb99_dexclient::SwrCache;
use arb99_exec::PaperExecutor;
use arb99_orchestrator::{Comparator, EvCalculator};
use std::time::Duration;
use tokio::time::sleep;
use tracing::info;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    info!("arb99 burn-in test starting");

    let mut orderbook = OrderBook::new();
    let cache = SwrCache::default();
    let comparator = Comparator::default();
    let ev_calculator = EvCalculator::default();
    let paper_executor = PaperExecutor::new(true);

    let mut total_comparisons = 0;
    let mut triggered_count = 0;
    let mut uncomparable_count = 0;

    info!("Running burn-in test for 30 seconds...");

    let start = std::time::Instant::now();
    let duration = Duration::from_secs(30);

    let mut rng = RandomGenerator::new();

    while start.elapsed() < duration {
        orderbook.update_bid(100.0 + (rng.random::<f64>() - 0.5) * 2.0, 10.0);
        orderbook.update_ask(100.5 + (rng.random::<f64>() - 0.5) * 2.0, 10.0);

        let cex_quote = match VwapCalculator::calculate(&orderbook, Side::Buy, 10.0) {
            Ok(q) => q,
            Err(_) => {
                sleep(Duration::from_millis(500)).await;
                continue;
            }
        };

        let dex_quote = DexQuote {
            quote_price: 100.0 + (rng.random::<f64>() - 0.5) * 2.0,
            route_id: "MOCK:JUP".to_string(),
            ts_ms: now_ms(),
            age_ms: 50,
        };

        let input = ComparisonInput {
            cex: cex_quote.clone(),
            dex: dex_quote.clone(),
            fx: None,
        };

        let comparison_result = comparator.compare(&input);
        total_comparisons += 1;

        if comparison_result.uncomparable_reason.is_some() {
            uncomparable_count += 1;
        } else {
            let final_result = ev_calculator.calculate_ev(&input, comparison_result);

            if final_result.triggered {
                triggered_count += 1;
                let _ = paper_executor
                    .execute_paper_trade(&final_result, cex_quote.vwap, dex_quote.quote_price, 10.0)
                    .await;
            }
        }

        sleep(Duration::from_millis(500)).await;
    }

    info!("Burn-in test completed");
    info!("Total comparisons: {}", total_comparisons);
    info!("Triggered trades: {}", triggered_count);
    info!("Uncomparable: {}", uncomparable_count);
    info!(
        "Trigger rate: {:.2}%",
        (triggered_count as f64 / total_comparisons as f64) * 100.0
    );
    info!(
        "Uncomparable rate: {:.2}%",
        (uncomparable_count as f64 / total_comparisons as f64) * 100.0
    );
    info!("Cache stats: {:?}", cache.stats());
}

struct RandomGenerator {
    state: u64,
}

impl RandomGenerator {
    fn new() -> Self {
        Self {
            state: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64,
        }
    }

    fn random<T: From<f64>>(&mut self) -> T {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let value = ((self.state >> 32) as f64) / (u32::MAX as f64);
        T::from(value)
    }
}
