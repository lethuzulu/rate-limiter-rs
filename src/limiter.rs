use std::sync::Arc;
use std::time::Instant;

use crate::error::RateLimitError;
use crate::store::Store;
use crate::types::{ClientId, RateLimiterConfig};

#[derive(Clone)]
pub struct RateLimiter {
    store: Arc<Store>,
    config: RateLimiterConfig,
}

impl RateLimiter {
    pub fn new(config: RateLimiterConfig) -> Self {
        Self {
            store: Arc::new(Store::new()),
            config,
        }
    }

    pub fn allow(&self, client_id: ClientId) -> Result<(), RateLimitError> {
        self.store.get_or_insert(client_id.clone(), self.config.capacity);

        let result = self.store.with_bucket(&client_id, |bucket| {
            if bucket.tokens >= 1.0 {
                bucket.tokens -= 1.0;
                true
            } else {
                false
            }
        });

        match result {
            Some(true) => Ok(()),
            _ => {
                let retry_after_secs = (1.0 / self.config.refill_rate).ceil() as u64;
                Err(RateLimitError::RateLimitExceeded { retry_after_secs })
            }
        }
    }

    pub fn refill_all(&self) {
        let refill_rate = self.config.refill_rate;
        self.store.for_each_bucket(|bucket| {
            let elapsed = bucket.last_refill.elapsed().as_secs_f64();
            let tokens_to_add = elapsed * refill_rate;
            bucket.tokens = (bucket.tokens + tokens_to_add).min(bucket.capacity);
            bucket.last_refill = Instant::now();
        });
    }

    pub fn cleanup(&self) {
        self.store.remove_inactive(self.config.cleanup_ttl_secs);
    }

    pub fn store(&self) -> Arc<Store> {
        Arc::clone(&self.store)
    }

    pub fn config(&self) -> &RateLimiterConfig {
        &self.config
    }
}


