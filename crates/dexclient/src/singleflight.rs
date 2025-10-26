use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio::sync::{Mutex, RwLock};

struct InflightRequest<T> {
    tx: broadcast::Sender<Arc<T>>,
}

type InflightMap<T> = Arc<RwLock<HashMap<String, Arc<Mutex<InflightRequest<T>>>>>>;

pub struct Singleflight<T> {
    inflight: InflightMap<T>,
}

impl<T: Clone + Send + 'static> Singleflight<T> {
    pub fn new() -> Self {
        Self {
            inflight: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn execute<F, Fut>(&self, key: String, f: F) -> T
    where
        F: FnOnce() -> Fut + Send + 'static,
        Fut: Future<Output = T> + Send + 'static,
    {
        {
            let inflight = self.inflight.read().await;
            if let Some(req) = inflight.get(&key) {
                let req = req.lock().await;
                let mut rx = req.tx.subscribe();
                drop(req);
                drop(inflight);

                if let Ok(result) = rx.recv().await {
                    return (*result).clone();
                }
            }
        }

        let (tx, _rx) = broadcast::channel(1);
        let req = Arc::new(Mutex::new(InflightRequest { tx: tx.clone() }));

        {
            let mut inflight = self.inflight.write().await;
            inflight.insert(key.clone(), req);
        }

        let result = f().await;
        let result_arc = Arc::new(result.clone());

        let _ = tx.send(result_arc);

        {
            let mut inflight = self.inflight.write().await;
            inflight.remove(&key);
        }

        result
    }
}

impl<T: Clone + Send + 'static> Default for Singleflight<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;
    use tokio::time::sleep;

    #[tokio::test]
    async fn test_singleflight_deduplication() {
        let sf = Singleflight::<i32>::new();
        let counter = Arc::new(AtomicUsize::new(0));

        let mut handles = vec![];

        for _ in 0..10 {
            let sf_clone = sf.clone();
            let counter_clone = counter.clone();

            let handle = tokio::spawn(async move {
                sf_clone
                    .execute("key1".to_string(), || async move {
                        counter_clone.fetch_add(1, Ordering::SeqCst);
                        sleep(Duration::from_millis(50)).await;
                        42
                    })
                    .await
            });

            handles.push(handle);
        }

        let results: Vec<i32> = futures_util::future::join_all(handles)
            .await
            .into_iter()
            .map(|r| r.unwrap())
            .collect();

        assert_eq!(results.len(), 10);
        assert!(results.iter().all(|&x| x == 42));
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn test_singleflight_different_keys() {
        let sf = Singleflight::<i32>::new();
        let counter = Arc::new(AtomicUsize::new(0));

        let counter1 = counter.clone();
        let sf1 = sf.clone();
        let handle1 = tokio::spawn(async move {
            sf1.execute("key1".to_string(), || async move {
                counter1.fetch_add(1, Ordering::SeqCst);
                1
            })
            .await
        });

        let counter2 = counter.clone();
        let sf2 = sf.clone();
        let handle2 = tokio::spawn(async move {
            sf2.execute("key2".to_string(), || async move {
                counter2.fetch_add(1, Ordering::SeqCst);
                2
            })
            .await
        });

        let (r1, r2) = tokio::join!(handle1, handle2);

        assert_eq!(r1.unwrap(), 1);
        assert_eq!(r2.unwrap(), 2);
        assert_eq!(counter.load(Ordering::SeqCst), 2);
    }
}

impl<T> Clone for Singleflight<T> {
    fn clone(&self) -> Self {
        Self {
            inflight: self.inflight.clone(),
        }
    }
}
