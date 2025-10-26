use arb99_common::{now_ms, Arb99Error, BasisPoints, FxBasis, Price, Result, TimestampMs, Venue};
use std::sync::{Arc, RwLock};

const FX_MAX_AGE_MS: i64 = 1000;
const FX_ADOPT_THRESHOLD_BP: BasisPoints = 10;

#[derive(Debug, Clone)]
struct FxData {
    price: Price,
    ts_ms: TimestampMs,
    source: Venue,
}

pub struct FxManager {
    usdt_usdc_rate: Arc<RwLock<Option<FxData>>>,
    priority: Vec<Venue>,
}

impl FxManager {
    pub fn new(priority: Vec<Venue>) -> Self {
        Self {
            usdt_usdc_rate: Arc::new(RwLock::new(None)),
            priority,
        }
    }

    pub fn update_rate(&self, source: Venue, price: Price) {
        let data = FxData {
            price,
            ts_ms: now_ms(),
            source,
        };

        if let Ok(mut rate) = self.usdt_usdc_rate.write() {
            match &*rate {
                Some(existing) => {
                    let source_priority = self.get_priority(source);
                    let existing_priority = self.get_priority(existing.source);

                    if source_priority <= existing_priority {
                        *rate = Some(data);
                    }
                }
                None => {
                    *rate = Some(data);
                }
            }
        }
    }

    pub fn get_basis(&self) -> Result<FxBasis> {
        let rate_guard = self
            .usdt_usdc_rate
            .read()
            .map_err(|e| Arb99Error::Internal(format!("Lock error: {}", e)))?;

        let data = rate_guard
            .as_ref()
            .ok_or_else(|| Arb99Error::Internal("FX rate not available".to_string()))?;

        let age_ms = now_ms() - data.ts_ms;

        if age_ms > FX_MAX_AGE_MS {
            return Err(Arb99Error::Internal(format!(
                "FX rate too old: {} ms",
                age_ms
            )));
        }

        let basis_bp = ((data.price - 1.0) / 1.0 * 10000.0) as BasisPoints;

        if basis_bp.abs() > FX_ADOPT_THRESHOLD_BP {
            return Err(Arb99Error::Internal(format!(
                "FX basis too large: {} bp",
                basis_bp
            )));
        }

        Ok(FxBasis {
            basis_bp,
            source: data.source,
            age_ms,
        })
    }

    pub fn is_valid(&self) -> bool {
        self.get_basis().is_ok()
    }

    fn get_priority(&self, venue: Venue) -> usize {
        self.priority
            .iter()
            .position(|&v| v == venue)
            .unwrap_or(999)
    }
}

impl Default for FxManager {
    fn default() -> Self {
        Self::new(vec![Venue::Bybit, Venue::Binance])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fx_manager_update_and_get() {
        let manager = FxManager::default();
        manager.update_rate(Venue::Bybit, 1.0005);

        let basis = manager.get_basis().unwrap();
        assert!(basis.basis_bp >= 4 && basis.basis_bp <= 5);
        assert_eq!(basis.source, Venue::Bybit);
        assert!(basis.age_ms < 100);
    }

    #[test]
    fn test_fx_manager_priority() {
        let manager = FxManager::new(vec![Venue::Bybit, Venue::Binance]);

        manager.update_rate(Venue::Binance, 1.0003);
        let basis1 = manager.get_basis().unwrap();
        assert_eq!(basis1.source, Venue::Binance);

        manager.update_rate(Venue::Bybit, 1.0005);
        let basis2 = manager.get_basis().unwrap();
        assert_eq!(basis2.source, Venue::Bybit);
    }

    #[test]
    fn test_fx_manager_threshold() {
        let manager = FxManager::default();
        manager.update_rate(Venue::Bybit, 1.0015);

        let result = manager.get_basis();
        assert!(result.is_err());
    }

    #[test]
    fn test_fx_manager_is_valid() {
        let manager = FxManager::default();
        assert!(!manager.is_valid());

        manager.update_rate(Venue::Bybit, 1.0005);
        assert!(manager.is_valid());
    }
}
