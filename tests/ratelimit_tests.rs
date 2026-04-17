use std::sync::Arc;
use tokio::task::JoinSet;

use rate_limiter_rs::{
    error::RateLimitError,
    limiter::RateLimiter,
    types::{ClientId, RateLimiterConfig},
};

fn test_config() -> RateLimiterConfig {
    RateLimiterConfig {
        capacity: 5.0,
        refill_rate: 1.0,
        refill_interval_ms: 100,
        cleanup_ttl_secs: 10,
        cleanup_interval_secs: 5,
    }
}

fn make_limiter() -> RateLimiter {
    RateLimiter::new(test_config())
}

// Test 1: A client with capacity=5 can make exactly 5 requests,
// and the 6th is rejected with RateLimitExceeded.
#[tokio::test]
async fn test_client_exhausts_bucket_and_is_rejected() {
    let limiter = make_limiter();
    let client = ClientId::new("192.168.1.1");

    for i in 0..5 {
        assert!(
            limiter.allow(client.clone()).is_ok(),
            "request {} should be allowed",
            i + 1
        );
    }

    let result = limiter.allow(client);
    assert!(
        matches!(result, Err(RateLimitError::RateLimitExceeded { .. })),
        "6th request must be rejected"
    );
}

// Test 2: After exhausting a bucket, refilling adds tokens and
// subsequent requests succeed again.
#[tokio::test]
async fn test_tokens_refill_and_requests_succeed_again() {
    let limiter = make_limiter();
    let client = ClientId::new("192.168.1.2");

    for _ in 0..5 {
        let _ = limiter.allow(client.clone());
    }
    assert!(limiter.allow(client.clone()).is_err(), "bucket must be empty");

    // Manually trigger a refill (simulates the background task firing).
    tokio::time::sleep(tokio::time::Duration::from_millis(1100)).await;
    limiter.refill_all();

    assert!(
        limiter.allow(client).is_ok(),
        "request must succeed after refill"
    );
}

// Test 3: 10 concurrent tasks hammer the same client.
// Only `capacity` of them should succeed; the rest must get 429.
#[tokio::test]
async fn test_concurrent_requests_same_client_only_capacity_succeed() {
    let limiter = Arc::new(make_limiter());
    let client = ClientId::new("192.168.1.3");
    let capacity = test_config().capacity as usize;
    let total = 20;

    let mut set = JoinSet::new();
    for _ in 0..total {
        let limiter = Arc::clone(&limiter);
        let client = client.clone();
        set.spawn(async move { limiter.allow(client) });
    }

    let mut ok = 0usize;
    let mut rejected = 0usize;
    while let Some(r) = set.join_next().await {
        match r.unwrap() {
            Ok(()) => ok += 1,
            Err(_) => rejected += 1,
        }
    }

    assert_eq!(ok, capacity, "exactly capacity requests must succeed");
    assert_eq!(rejected, total - capacity, "the rest must be rejected");
}

// Test 4: Different clients have completely independent buckets.
// Client A exhausting their bucket does not affect Client B.
#[tokio::test]
async fn test_different_clients_have_independent_buckets() {
    let limiter = make_limiter();
    let client_a = ClientId::new("10.0.0.1");
    let client_b = ClientId::new("10.0.0.2");

    for _ in 0..5 {
        let _ = limiter.allow(client_a.clone());
    }
    assert!(limiter.allow(client_a).is_err(), "client A must be rate limited");
    assert!(limiter.allow(client_b).is_ok(), "client B must be unaffected");
}

// Test 5: Inactive buckets are removed by the cleanup task.
// After cleanup, a previously-seen client starts with a full bucket again.
#[tokio::test]
async fn test_inactive_buckets_are_cleaned_up() {
    let config = RateLimiterConfig {
        cleanup_ttl_secs: 0, // mark all buckets as immediately inactive
        ..test_config()
    };
    let limiter = RateLimiter::new(config);
    let client = ClientId::new("10.0.0.3");

    let _ = limiter.allow(client.clone());
    assert_eq!(limiter.store().len(), 1, "one bucket must exist");

    limiter.cleanup();
    assert_eq!(limiter.store().len(), 0, "bucket must be removed after cleanup");
}
