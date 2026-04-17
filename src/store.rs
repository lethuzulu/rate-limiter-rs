use std::time::Instant;

use dashmap::DashMap;

use crate::types::{Bucket, ClientId};

/// In-memory store for token buckets.
///
/// Uses `DashMap` -- a lock-free concurrent hashmap -- so individual bucket
/// entries can be read and written without locking the entire map.
/// Each `Bucket` inside the map is protected by its own `Mutex` so the
/// check-and-decrement inside `allow()` is atomic per client.
pub struct Store {
    buckets: DashMap<ClientId, Bucket>,
}

impl Store {
    pub fn new() -> Self {
        Self {
            buckets: DashMap::new(),
        }
    }

    /// Returns the bucket for a client, inserting a full one if absent.
    pub fn get_or_insert(&self, client_id: ClientId, capacity: f64) -> dashmap::mapref::one::RefMut<ClientId, Bucket> {
        self.buckets.entry(client_id).or_insert_with(|| Bucket {
            tokens: capacity,
            capacity,
            last_refill: Instant::now(),
        })
    }

    /// Removes buckets that have not been accessed since `ttl` seconds ago.
    pub fn remove_inactive(&self, ttl_secs: u64) {
        self.buckets.retain(|_, bucket| {
            bucket.last_refill.elapsed().as_secs() < ttl_secs
        });
    }

    pub fn len(&self) -> usize {
        self.buckets.len()
    }

    /// Calls `f` for every bucket entry, replacing the value with the return of `f`.
    /// Used by the refill task to update tokens across all buckets.
    pub fn alter_all<F>(&self, f: F)
    where
        F: FnMut(&ClientId, Bucket) -> Bucket,
    {
        self.buckets.alter_all(f);
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}
