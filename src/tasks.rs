use std::time::Duration;

use tokio::time;
use tracing::info;

use crate::limiter::RateLimiter;

/// Spawns a background task that refills all token buckets on a fixed interval.
///
/// The interval is driven by `config.refill_interval_ms`. On each tick,
/// `limiter.refill_all()` iterates every bucket and adds tokens proportional
/// to the elapsed time since the bucket's last refill.
pub fn spawn_refill_task(limiter: RateLimiter) {
    let interval_ms = limiter.config().refill_interval_ms;

    tokio::spawn(async move {
        let mut ticker = time::interval(Duration::from_millis(interval_ms));
        loop {
            ticker.tick().await;
            limiter.refill_all();
        }
    });
}

/// Spawns a background task that removes inactive buckets on a fixed interval.
///
/// The interval is driven by `config.cleanup_interval_secs`. On each tick,
/// `limiter.cleanup()` removes any bucket whose `last_refill` timestamp is
/// older than `config.cleanup_ttl_secs`. This prevents unbounded memory growth
/// when new client IPs make a handful of requests and then disappear.
pub fn spawn_cleanup_task(limiter: RateLimiter) {
    let interval_secs = limiter.config().cleanup_interval_secs;

    tokio::spawn(async move {
        let mut ticker = time::interval(Duration::from_secs(interval_secs));
        loop {
            ticker.tick().await;
            let before = limiter.store().len();
            limiter.cleanup();
            let after = limiter.store().len();
            if before != after {
                info!(removed = before - after, remaining = after, "cleaned up inactive buckets");
            }
        }
    });
}
