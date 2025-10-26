use arb99_common::{now_ms, DexQuote, Result, TimestampMs};
use lru::LruCache;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};

const DEFAULT_CACHE_SIZE: usize = 1000;
const TTL_MS: i64 = 300;

#[derive(Debug, Clone)]
struct CacheEntry {
    quote: DexQuote,
    inserted_at: TimestampMs,
}

pub struct SwrCache {
    cache: Arc<Mutex<LruCache<String, CacheEntry>>>,
    ttl_ms: i64,
}

impl SwrCache {
    pub fn new(capacity: usize, ttl_ms: i64) -> Self {
        let capacity =
            NonZeroUsize::new(capacity).unwrap_or(NonZeroUsize::new(DEFAULT_CACHE_SIZE).unwrap());
        Self {
            cache: Arc::new(Mutex::new(LruCache::new(capacity))),
            ttl_ms,
        }
    }

    pub fn get(&self, key: &str) -> Option<(DexQuote, bool)> {
        let mut cache = self.cache.lock().ok()?;
        let entry = cache.get(key)?;

        let is_stale = now_ms() - entry.inserted_at >= self.ttl_ms;
        Some((entry.quote.clone(), is_stale))
    }

    pub fn put(&self, key: String, quote: DexQuote) -> Result<()> {
        let entry = CacheEntry {
            quote,
            inserted_at: now_ms(),
        };

        if let Ok(mut cache) = self.cache.lock() {
            cache.put(key, entry);
        }

        Ok(())
    }

    pub fn invalidate(&self, key: &str) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.pop(key);
        }
    }

    pub fn clear(&self) {
        if let Ok(mut cache) = self.cache.lock() {
            cache.clear();
        }
    }

    pub fn size(&self) -> usize {
        self.cache.lock().map(|c| c.len()).unwrap_or(0)
    }

    pub fn stats(&self) -> CacheStats {
        let cache = self.cache.lock().unwrap();
        let mut fresh = 0;
        let mut stale = 0;
        let now = now_ms();

        for (_, entry) in cache.iter() {
            if now - entry.inserted_at < self.ttl_ms {
                fresh += 1;
            } else {
                stale += 1;
            }
        }

        CacheStats {
            total: cache.len(),
            fresh,
            stale,
        }
    }
}

impl Default for SwrCache {
    fn default() -> Self {
        Self::new(DEFAULT_CACHE_SIZE, TTL_MS)
    }
}

#[derive(Debug, Clone)]
pub struct CacheStats {
    pub total: usize,
    pub fresh: usize,
    pub stale: usize,
}

impl CacheStats {
    pub fn stale_ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.stale as f64 / self.total as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    fn create_test_quote() -> DexQuote {
        DexQuote {
            quote_price: 100.0,
            route_id: "test".to_string(),
            ts_ms: now_ms(),
            age_ms: 0,
        }
    }

    #[test]
    fn test_cache_put_and_get() {
        let cache = SwrCache::default();
        let quote = create_test_quote();

        cache.put("key1".to_string(), quote.clone()).unwrap();

        let (cached_quote, is_stale) = cache.get("key1").unwrap();
        assert_eq!(cached_quote.quote_price, quote.quote_price);
        assert!(!is_stale);
    }

    #[test]
    fn test_cache_ttl() {
        let cache = SwrCache::new(100, 50);
        let quote = create_test_quote();

        cache.put("key1".to_string(), quote).unwrap();

        thread::sleep(Duration::from_millis(60));

        let (_, is_stale) = cache.get("key1").unwrap();
        assert!(is_stale);
    }

    #[test]
    fn test_cache_invalidate() {
        let cache = SwrCache::default();
        let quote = create_test_quote();

        cache.put("key1".to_string(), quote).unwrap();
        assert!(cache.get("key1").is_some());

        cache.invalidate("key1");
        assert!(cache.get("key1").is_none());
    }

    #[test]
    fn test_cache_stats() {
        let cache = SwrCache::new(100, 50);

        cache.put("key1".to_string(), create_test_quote()).unwrap();
        cache.put("key2".to_string(), create_test_quote()).unwrap();

        let stats = cache.stats();
        assert_eq!(stats.total, 2);
        assert_eq!(stats.fresh, 2);
        assert_eq!(stats.stale, 0);

        thread::sleep(Duration::from_millis(200));

        let stats = cache.stats();
        assert_eq!(stats.total, 2);
        assert_eq!(stats.stale, 2);
        assert!(stats.stale_ratio() > 0.99);
    }

    #[test]
    fn test_cache_lru_eviction() {
        let cache = SwrCache::new(2, 1000);

        cache.put("key1".to_string(), create_test_quote()).unwrap();
        cache.put("key2".to_string(), create_test_quote()).unwrap();
        cache.put("key3".to_string(), create_test_quote()).unwrap();

        assert_eq!(cache.size(), 2);
        assert!(cache.get("key1").is_none());
        assert!(cache.get("key2").is_some());
        assert!(cache.get("key3").is_some());
    }
}
