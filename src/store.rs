use std::collections::HashMap;
use std::sync::{Mutex, RwLock};
use std::time::Instant;

use crate::types::{Bucket, ClientId};

pub struct Store {
    buckets: RwLock<HashMap<ClientId, Mutex<Bucket>>>,
}

impl Store {
    pub fn new() -> Self {
        Self {
            buckets: RwLock::new(HashMap::new()),
        }
    }

    pub fn get_or_insert(&self, client_id: ClientId, capacity: f64) {
        {
            let read = self.buckets.read().unwrap();
            if read.contains_key(&client_id) {
                return;
            }
        }
        let mut write = self.buckets.write().unwrap();
        write.entry(client_id).or_insert_with(|| {
            Mutex::new(Bucket {
                tokens: capacity,
                capacity,
                last_refill: Instant::now(),
            })
        });
    }

    pub fn with_bucket<F, R>(&self, client_id: &ClientId, f: F) -> Option<R>
    where
        F: FnOnce(&mut Bucket) -> R,
    {
        let read = self.buckets.read().unwrap();
        let mutex = read.get(client_id)?;
        let mut bucket = mutex.lock().unwrap();
        Some(f(&mut bucket))
    }

    pub fn for_each_bucket<F>(&self, mut f: F)
    where
        F: FnMut(&mut Bucket),
    {
        let read = self.buckets.read().unwrap();
        for mutex in read.values() {
            let mut bucket = mutex.lock().unwrap();
            f(&mut bucket);
        }
    }

    pub fn remove_inactive(&self, ttl_secs: u64) {
        let mut write = self.buckets.write().unwrap();
        write.retain(|_, mutex| {
            let bucket = mutex.lock().unwrap();
            bucket.last_refill.elapsed().as_secs() < ttl_secs
        });
    }

    pub fn len(&self) -> usize {
        self.buckets.read().unwrap().len()
    }
}

impl Default for Store {
    fn default() -> Self {
        Self::new()
    }
}

