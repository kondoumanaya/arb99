use arb99_common::{
    now_ms, BasisPoints, ComparisonInput, ComparisonResult, FxBasis, LatencyMetrics,
    UncomparableReason,
};

const TIME_DIFF_GATE_MS: i64 = 250;

pub struct Comparator {
    time_diff_gate_ms: i64,
}

impl Comparator {
    pub fn new(time_diff_gate_ms: i64) -> Self {
        Self { time_diff_gate_ms }
    }

    pub fn compare(&self, input: &ComparisonInput) -> ComparisonResult {
        let compare_ts = now_ms();

        let age_diff = (input.cex.ts_ms - input.dex.ts_ms).abs();

        if age_diff > self.time_diff_gate_ms {
            return ComparisonResult {
                ev_bp: 0,
                triggered: false,
                reasons: vec![format!(
                    "Time diff {} ms exceeds gate {} ms",
                    age_diff, self.time_diff_gate_ms
                )],
                uncomparable_reason: Some(UncomparableReason::AgeDiff),
                latency: LatencyMetrics {
                    compare_age_diff_ms: age_diff,
                    quote_to_submit_ms: 0,
                },
            };
        }

        if let Some(ref fx) = input.fx {
            if !Self::is_fx_valid(fx) {
                return ComparisonResult {
                    ev_bp: 0,
                    triggered: false,
                    reasons: vec![format!(
                        "FX basis invalid: {} bp, age {} ms",
                        fx.basis_bp, fx.age_ms
                    )],
                    uncomparable_reason: Some(UncomparableReason::FxMissing),
                    latency: LatencyMetrics {
                        compare_age_diff_ms: age_diff,
                        quote_to_submit_ms: 0,
                    },
                };
            }
        }

        let quote_to_submit_ms = compare_ts - input.dex.ts_ms;

        ComparisonResult {
            ev_bp: 0,
            triggered: false,
            reasons: vec![],
            uncomparable_reason: None,
            latency: LatencyMetrics {
                compare_age_diff_ms: age_diff,
                quote_to_submit_ms,
            },
        }
    }

    fn is_fx_valid(fx: &FxBasis) -> bool {
        const FX_MAX_AGE_MS: i64 = 1000;
        const FX_ADOPT_THRESHOLD_BP: BasisPoints = 10;

        fx.age_ms <= FX_MAX_AGE_MS && fx.basis_bp.abs() <= FX_ADOPT_THRESHOLD_BP
    }
}

impl Default for Comparator {
    fn default() -> Self {
        Self::new(TIME_DIFF_GATE_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arb99_common::Venue;
    use arb99_common::{CexQuote, DexQuote};

    fn create_test_input(cex_ts: i64, dex_ts: i64, fx: Option<FxBasis>) -> ComparisonInput {
        ComparisonInput {
            cex: CexQuote {
                vwap: 100.0,
                qty: 10.0,
                ts_ms: cex_ts,
            },
            dex: DexQuote {
                quote_price: 99.5,
                route_id: "test".to_string(),
                ts_ms: dex_ts,
                age_ms: 50,
            },
            fx,
        }
    }

    #[test]
    fn test_time_diff_gate_pass() {
        let comparator = Comparator::default();
        let base_ts = now_ms();
        let input = create_test_input(base_ts, base_ts + 100, None);

        let result = comparator.compare(&input);
        assert!(result.uncomparable_reason.is_none());
        assert_eq!(result.latency.compare_age_diff_ms, 100);
    }

    #[test]
    fn test_time_diff_gate_fail() {
        let comparator = Comparator::default();
        let base_ts = now_ms();
        let input = create_test_input(base_ts, base_ts + 300, None);

        let result = comparator.compare(&input);
        assert_eq!(
            result.uncomparable_reason,
            Some(UncomparableReason::AgeDiff)
        );
        assert!(!result.triggered);
    }

    #[test]
    fn test_fx_valid() {
        let comparator = Comparator::default();
        let base_ts = now_ms();
        let fx = FxBasis {
            basis_bp: 5,
            source: Venue::Bybit,
            age_ms: 500,
        };
        let input = create_test_input(base_ts, base_ts + 100, Some(fx));

        let result = comparator.compare(&input);
        assert!(result.uncomparable_reason.is_none());
    }

    #[test]
    fn test_fx_invalid_basis() {
        let comparator = Comparator::default();
        let base_ts = now_ms();
        let fx = FxBasis {
            basis_bp: 15,
            source: Venue::Bybit,
            age_ms: 500,
        };
        let input = create_test_input(base_ts, base_ts + 100, Some(fx));

        let result = comparator.compare(&input);
        assert_eq!(
            result.uncomparable_reason,
            Some(UncomparableReason::FxMissing)
        );
    }

    #[test]
    fn test_fx_invalid_age() {
        let comparator = Comparator::default();
        let base_ts = now_ms();
        let fx = FxBasis {
            basis_bp: 5,
            source: Venue::Bybit,
            age_ms: 1500,
        };
        let input = create_test_input(base_ts, base_ts + 100, Some(fx));

        let result = comparator.compare(&input);
        assert_eq!(
            result.uncomparable_reason,
            Some(UncomparableReason::FxMissing)
        );
    }
}
