use arb99_common::BasisPoints;

#[derive(Debug, Clone)]
pub struct PredictionConfig {
    pub enabled: bool,
    pub k1: f64,
    pub lambda_max: f64,
    pub k2: f64,
    pub bp_scale: f64,
}

impl Default for PredictionConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            k1: 0.25,
            lambda_max: 0.8,
            k2: 0.15,
            bp_scale: 5.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PredictionOutput {
    pub drift_bp: BasisPoints,
    pub qfill: f64,
    pub route_health: f64,
}

impl Default for PredictionOutput {
    fn default() -> Self {
        Self {
            drift_bp: 0,
            qfill: 1.0,
            route_health: 1.0,
        }
    }
}

pub struct Predictor {
    config: PredictionConfig,
}

impl Predictor {
    pub fn new(config: PredictionConfig) -> Self {
        Self { config }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn predict(
        &self,
        tob_imbalance: f64,
        short_vol: f64,
        recent_direction: f64,
        vwap_diff_bp: BasisPoints,
        quote_age_ms: i64,
        route_length: usize,
        recent_stale_rate: f64,
        recent_timeout_rate: f64,
        _fx_basis_bp: BasisPoints,
        _recent_send_ack_p50: f64,
    ) -> PredictionOutput {
        if !self.config.enabled {
            return PredictionOutput::default();
        }

        let drift_bp = self.predict_drift(tob_imbalance, short_vol, recent_direction, vwap_diff_bp);

        let qfill = self.predict_qfill(quote_age_ms, route_length, recent_stale_rate);

        let route_health =
            self.predict_route_health(recent_timeout_rate, recent_stale_rate, route_length);

        PredictionOutput {
            drift_bp,
            qfill,
            route_health,
        }
    }

    fn predict_drift(
        &self,
        tob_imbalance: f64,
        short_vol: f64,
        recent_direction: f64,
        vwap_diff_bp: BasisPoints,
    ) -> BasisPoints {
        let base_drift = self.config.k1 * tob_imbalance
            + self.config.k2 * recent_direction
            + (vwap_diff_bp as f64 / self.config.bp_scale);

        let volatility_factor = 1.0 + short_vol.min(self.config.lambda_max);

        (base_drift * volatility_factor) as BasisPoints
    }

    fn predict_qfill(&self, quote_age_ms: i64, route_length: usize, recent_stale_rate: f64) -> f64 {
        let age_factor = 1.0 - (quote_age_ms as f64 / 1000.0).min(1.0);
        let route_factor = 1.0 - (route_length as f64 / 10.0).min(0.5);
        let stale_factor = 1.0 - recent_stale_rate;

        (age_factor * 0.4 + route_factor * 0.3 + stale_factor * 0.3).clamp(0.0, 1.0)
    }

    fn predict_route_health(
        &self,
        recent_timeout_rate: f64,
        recent_stale_rate: f64,
        route_length: usize,
    ) -> f64 {
        let timeout_factor = 1.0 - recent_timeout_rate;
        let stale_factor = 1.0 - recent_stale_rate;
        let route_factor = 1.0 - (route_length as f64 / 10.0).min(0.3);

        (timeout_factor * 0.5 + stale_factor * 0.3 + route_factor * 0.2).clamp(0.0, 1.0)
    }

    pub fn is_enabled(&self) -> bool {
        self.config.enabled
    }
}

impl Default for Predictor {
    fn default() -> Self {
        Self::new(PredictionConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predictor_disabled() {
        let predictor = Predictor::default();
        let output = predictor.predict(0.5, 0.1, 1.0, 10, 100, 2, 0.1, 0.05, 5, 150.0);

        assert_eq!(output.drift_bp, 0);
        assert_eq!(output.qfill, 1.0);
        assert_eq!(output.route_health, 1.0);
    }

    #[test]
    fn test_predictor_enabled() {
        let config = PredictionConfig {
            enabled: true,
            ..Default::default()
        };
        let predictor = Predictor::new(config);

        let output = predictor.predict(0.5, 0.1, 1.0, 10, 100, 2, 0.1, 0.05, 5, 150.0);

        assert!(output.qfill > 0.0 && output.qfill <= 1.0);
        assert!(output.route_health > 0.0 && output.route_health <= 1.0);
    }

    #[test]
    fn test_qfill_calculation() {
        let config = PredictionConfig {
            enabled: true,
            ..Default::default()
        };
        let predictor = Predictor::new(config);

        let qfill_fresh = predictor.predict_qfill(50, 2, 0.1);
        let qfill_stale = predictor.predict_qfill(500, 5, 0.5);

        assert!(qfill_fresh > qfill_stale);
    }

    #[test]
    fn test_route_health_calculation() {
        let config = PredictionConfig {
            enabled: true,
            ..Default::default()
        };
        let predictor = Predictor::new(config);

        let health_good = predictor.predict_route_health(0.05, 0.1, 2);
        let health_bad = predictor.predict_route_health(0.5, 0.5, 8);

        assert!(health_good > health_bad);
    }
}
