use std::time::Instant;

use serde::{Deserialize, Serialize};

/// Identifies a client making requests -- typically their IP address or API key.
/// Newtype ensures a raw string cannot be accidentally used where a ClientId is expected.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ClientId(pub String);

impl ClientId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ClientId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Token bucket state for a single client.
/// Stored inside the `Store`'s `DashMap` and mutated under the entry's lock.
#[derive(Debug)]
pub struct Bucket {
    /// Current number of available tokens. May be fractional between refills.
    pub tokens: f64,
    /// Maximum tokens the bucket can hold.
    pub capacity: f64,
    /// When the bucket was last refilled -- used for cleanup TTL.
    pub last_refill: Instant,
}

/// Configuration for the rate limiter, read from environment at startup.
#[derive(Debug, Clone)]
pub struct RateLimiterConfig {
    /// Maximum tokens per bucket (also the initial fill level).
    pub capacity: f64,
    /// Tokens added per second during refill.
    pub refill_rate: f64,
    /// How often the background refill task runs, in milliseconds.
    pub refill_interval_ms: u64,
    /// Buckets inactive for longer than this are removed by the cleanup task.
    pub cleanup_ttl_secs: u64,
    /// How often the background cleanup task runs, in seconds.
    pub cleanup_interval_secs: u64,
}

impl Default for RateLimiterConfig {
    fn default() -> Self {
        Self {
            capacity: 10.0,
            refill_rate: 1.0,
            refill_interval_ms: 100,
            cleanup_ttl_secs: 300,
            cleanup_interval_secs: 60,
        }
    }
}

impl RateLimiterConfig {
    pub fn from_env() -> Self {
        let capacity = std::env::var("BUCKET_CAPACITY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10.0);

        let refill_rate = std::env::var("REFILL_RATE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);

        let cleanup_ttl_secs = std::env::var("CLEANUP_TTL_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(300);

        Self {
            capacity,
            refill_rate,
            cleanup_ttl_secs,
            ..Self::default()
        }
    }
}
