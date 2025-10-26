use arb99_common::{price_diff_to_bp, BasisPoints, ComparisonInput, ComparisonResult};

pub struct EvConfig {
    pub theta_enter_bp: BasisPoints,
    pub fee_bp: BasisPoints,
    pub gas_bp: BasisPoints,
    pub slip_bp: BasisPoints,
    pub fail_cost_bp: BasisPoints,
    pub min_qfill: f64,
    pub min_route_health: f64,
}

impl Default for EvConfig {
    fn default() -> Self {
        Self {
            theta_enter_bp: 8,
            fee_bp: 5,
            gas_bp: 2,
            slip_bp: 3,
            fail_cost_bp: 1,
            min_qfill: 0.5,
            min_route_health: 0.75,
        }
    }
}

pub struct EvCalculator {
    config: EvConfig,
}

impl EvCalculator {
    pub fn new(config: EvConfig) -> Self {
        Self { config }
    }

    pub fn calculate_ev(
        &self,
        input: &ComparisonInput,
        mut result: ComparisonResult,
    ) -> ComparisonResult {
        if result.uncomparable_reason.is_some() {
            return result;
        }

        let price_diff_bp = price_diff_to_bp(input.cex.vwap, input.dex.quote_price);

        let fx_basis_bp = input.fx.as_ref().map(|fx| fx.basis_bp).unwrap_or(0);

        let total_cost_bp = self.config.fee_bp
            + self.config.gas_bp
            + self.config.slip_bp
            + self.config.fail_cost_bp
            + fx_basis_bp.abs();

        let ev_bp = price_diff_bp - total_cost_bp;

        let triggered = ev_bp >= self.config.theta_enter_bp;

        result.ev_bp = ev_bp;
        result.triggered = triggered;

        if !triggered {
            result.reasons.push(format!(
                "EV {} bp below threshold {} bp",
                ev_bp, self.config.theta_enter_bp
            ));
        }

        result
    }

    pub fn calculate_ev_with_prediction(
        &self,
        input: &ComparisonInput,
        mut result: ComparisonResult,
        drift_bp: BasisPoints,
        qfill: f64,
        route_health: f64,
    ) -> ComparisonResult {
        if result.uncomparable_reason.is_some() {
            return result;
        }

        let price_diff_bp = price_diff_to_bp(input.cex.vwap, input.dex.quote_price);
        let predicted_price_diff_bp = price_diff_bp + drift_bp;

        let fx_basis_bp = input.fx.as_ref().map(|fx| fx.basis_bp).unwrap_or(0);

        let total_cost_bp = self.config.fee_bp
            + self.config.gas_bp
            + self.config.slip_bp
            + self.config.fail_cost_bp
            + fx_basis_bp.abs();

        let ev_pred_bp = predicted_price_diff_bp - total_cost_bp;

        let mut theta_enter = self.config.theta_enter_bp;
        match drift_bp.cmp(&0) {
            std::cmp::Ordering::Greater => theta_enter -= 1,
            std::cmp::Ordering::Less => theta_enter += 1,
            std::cmp::Ordering::Equal => {}
        }

        let triggered = ev_pred_bp >= theta_enter
            && qfill >= self.config.min_qfill
            && route_health >= self.config.min_route_health;

        result.ev_bp = ev_pred_bp;
        result.triggered = triggered;

        if !triggered {
            if ev_pred_bp < theta_enter {
                result.reasons.push(format!(
                    "Predicted EV {} bp below threshold {} bp",
                    ev_pred_bp, theta_enter
                ));
            }
            if qfill < self.config.min_qfill {
                result.reasons.push(format!(
                    "Fill rate {} below minimum {}",
                    qfill, self.config.min_qfill
                ));
            }
            if route_health < self.config.min_route_health {
                result.reasons.push(format!(
                    "Route health {} below minimum {}",
                    route_health, self.config.min_route_health
                ));
            }
        }

        result
    }
}

impl Default for EvCalculator {
    fn default() -> Self {
        Self::new(EvConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arb99_common::{now_ms, CexQuote, DexQuote, LatencyMetrics};

    fn create_test_input(cex_price: f64, dex_price: f64) -> ComparisonInput {
        let ts = now_ms();
        ComparisonInput {
            cex: CexQuote {
                vwap: cex_price,
                qty: 10.0,
                ts_ms: ts,
            },
            dex: DexQuote {
                quote_price: dex_price,
                route_id: "test".to_string(),
                ts_ms: ts,
                age_ms: 50,
            },
            fx: None,
        }
    }

    fn create_empty_result() -> ComparisonResult {
        ComparisonResult {
            ev_bp: 0,
            triggered: false,
            reasons: vec![],
            uncomparable_reason: None,
            latency: LatencyMetrics {
                compare_age_diff_ms: 0,
                quote_to_submit_ms: 0,
            },
        }
    }

    #[test]
    fn test_ev_calculation_profitable() {
        let calculator = EvCalculator::default();
        let input = create_test_input(100.0, 99.0);
        let result = create_empty_result();

        let result = calculator.calculate_ev(&input, result);

        assert!(result.ev_bp > 0);
        assert!(result.triggered);
    }

    #[test]
    fn test_ev_calculation_unprofitable() {
        let calculator = EvCalculator::default();
        let input = create_test_input(100.0, 99.95);
        let result = create_empty_result();

        let result = calculator.calculate_ev(&input, result);

        assert!(result.ev_bp < 8);
        assert!(!result.triggered);
    }

    #[test]
    fn test_ev_with_prediction_positive_drift() {
        let calculator = EvCalculator::default();
        let input = create_test_input(100.0, 99.9);
        let result = create_empty_result();

        let result = calculator.calculate_ev_with_prediction(&input, result, 5, 0.8, 0.9);

        assert!(result.ev_bp > 0);
    }

    #[test]
    fn test_ev_with_prediction_low_qfill() {
        let calculator = EvCalculator::default();
        let input = create_test_input(100.0, 99.0);
        let result = create_empty_result();

        let result = calculator.calculate_ev_with_prediction(&input, result, 0, 0.3, 0.9);

        assert!(!result.triggered);
        assert!(result.reasons.iter().any(|r| r.contains("Fill rate")));
    }

    #[test]
    fn test_ev_with_prediction_low_route_health() {
        let calculator = EvCalculator::default();
        let input = create_test_input(100.0, 99.0);
        let result = create_empty_result();

        let result = calculator.calculate_ev_with_prediction(&input, result, 0, 0.8, 0.5);

        assert!(!result.triggered);
        assert!(result.reasons.iter().any(|r| r.contains("Route health")));
    }
}
