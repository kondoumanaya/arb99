use arb99_admin::AdminApi;
use arb99_common::{now_ms, BotMode, ComparisonInput, DexQuote};
use arb99_dataplane::{FxManager, OrderBook, VwapCalculator};
use arb99_dexclient::{H2Client, SwrCache};
use arb99_exec::PaperExecutor;
use arb99_orchestrator::{Comparator, EvCalculator, EvConfig, SloMonitor};
use arb99_predict::{PredictionConfig, Predictor};
use std::time::Duration;
use tokio::time::sleep;
use tracing::{info, warn};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    info!("arb99 bootstrap - P0 vertical slice");

    let admin_api = AdminApi::new();
    admin_api.set_mode(BotMode::Monitoring).unwrap();

    let mut orderbook = OrderBook::new();
    orderbook.update_bid(100.0, 10.0);
    orderbook.update_bid(99.5, 15.0);
    orderbook.update_ask(100.5, 10.0);
    orderbook.update_ask(101.0, 15.0);

    let fx_manager = FxManager::default();
    fx_manager.update_rate(arb99_common::Venue::Bybit, 1.0005);

    let _h2_client = H2Client::new().expect("Failed to create H2 client");
    let cache = SwrCache::default();

    let comparator = Comparator::default();
    let ev_config = EvConfig::default();
    let ev_calculator = EvCalculator::new(ev_config);

    let prediction_config = PredictionConfig {
        enabled: false,
        ..Default::default()
    };
    let predictor = Predictor::new(prediction_config);

    let paper_executor = PaperExecutor::new(true);

    let mut slo_monitor = SloMonitor::new();
    slo_monitor.set_mode(BotMode::Active);

    info!("All components initialized");

    info!("Running P0 vertical slice demonstration...");

    for cycle in 1..=5 {
        info!("Cycle {}/5", cycle);

        let cex_quote = VwapCalculator::calculate(&orderbook, arb99_common::Side::Buy, 10.0)
            .expect("Failed to calculate VWAP");

        info!("CEX VWAP: {:.4}", cex_quote.vwap);

        let dex_quote = DexQuote {
            quote_price: 99.8,
            route_id: "MOCK:JUP".to_string(),
            ts_ms: now_ms(),
            age_ms: 50,
        };

        info!("DEX quote: {:.4}", dex_quote.quote_price);

        let fx_basis = fx_manager.get_basis().ok();

        let input = ComparisonInput {
            cex: cex_quote.clone(),
            dex: dex_quote.clone(),
            fx: fx_basis,
        };

        let comparison_result = comparator.compare(&input);

        if comparison_result.uncomparable_reason.is_some() {
            warn!(
                "Comparison uncomparable: {:?}",
                comparison_result.uncomparable_reason
            );
            slo_monitor.record_comparison(true);
        } else {
            slo_monitor.record_comparison(false);
            slo_monitor
                .record_compare_age_diff(comparison_result.latency.compare_age_diff_ms as f64);
            slo_monitor.record_quote_to_submit(comparison_result.latency.quote_to_submit_ms as f64);

            let final_result = if predictor.is_enabled() {
                let prediction = predictor.predict(0.1, 0.05, 1.0, 5, 50, 2, 0.1, 0.05, 5, 150.0);
                ev_calculator.calculate_ev_with_prediction(
                    &input,
                    comparison_result,
                    prediction.drift_bp,
                    prediction.qfill,
                    prediction.route_health,
                )
            } else {
                ev_calculator.calculate_ev(&input, comparison_result)
            };

            info!(
                "EV: {} bp, Triggered: {}, Reasons: {:?}",
                final_result.ev_bp, final_result.triggered, final_result.reasons
            );

            if final_result.triggered {
                let trade = paper_executor
                    .execute_paper_trade(&final_result, cex_quote.vwap, dex_quote.quote_price, 10.0)
                    .await
                    .expect("Failed to execute paper trade");

                if let Some(trade) = trade {
                    info!(
                        "Paper trade executed: ID={}, Side={:?}, EV={} bp",
                        trade.trade_id, trade.side, trade.ev_bp
                    );
                }
            }
        }

        if let Some(new_mode) = slo_monitor.check_and_update_mode() {
            warn!("Mode changed to: {:?}", new_mode);
            admin_api.set_mode(new_mode).unwrap();
        }

        sleep(Duration::from_secs(1)).await;
    }

    info!("P0 vertical slice demonstration completed");
    info!("Current mode: {:?}", admin_api.get_mode());
    info!("Cache stats: {:?}", cache.stats());
}
