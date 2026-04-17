use std::sync::Arc;
use std::time::Instant;

use crate::error::RateLimitError;
use crate::store::Store;
use crate::types::{ClientId, RateLimiterConfig};

/// The rate limiter. Wraps the store in an `Arc` so it can be shared across
/// Axum handlers and background tasks without cloning the underlying data.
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

    /// Returns `Ok(())` if the client has a token available, consuming one.
    /// Returns `Err(RateLimitExceeded)` if the bucket is empty.
    ///
    /// The check and decrement happen while holding the DashMap entry's lock,
    /// so two concurrent calls for the same client cannot both succeed when
    /// only one token remains.
    pub fn allow(&self, client_id: ClientId) -> Result<(), RateLimitError> {
        let mut bucket = self
            .store
            .get_or_insert(client_id, self.config.capacity);

        if bucket.tokens >= 1.0 {
            bucket.tokens -= 1.0;
            Ok(())
        } else {
            // Estimate how long until the next token is available.
            let retry_after_secs = (1.0 / self.config.refill_rate).ceil() as u64;
            Err(RateLimitError::RateLimitExceeded { retry_after_secs })
        }
    }

    /// Adds tokens to every bucket up to the bucket's capacity.
    /// Called by the background refill task on a fixed interval.
    ///
    /// Tokens added = refill_rate * elapsed_seconds since last refill.
    /// This means the refill is time-proportional -- a bucket that hasn't
    /// been touched for 5 seconds gets 5 * refill_rate tokens added at once.
    pub fn refill_all(&self) {
        let refill_rate = self.config.refill_rate;
        self.store.buckets.alter_all(|_, mut bucket| {
            let elapsed = bucket.last_refill.elapsed().as_secs_f64();
            let tokens_to_add = elapsed * refill_rate;
            bucket.tokens = (bucket.tokens + tokens_to_add).min(bucket.capacity);
            bucket.last_refill = Instant::now();
            bucket
        });
    }

    /// Removes buckets that have been inactive for longer than the configured TTL.
    /// Called by the background cleanup task on a fixed interval.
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
