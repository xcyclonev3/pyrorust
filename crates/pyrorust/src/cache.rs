//! pyrofork's `Cache` (pyrogram/client.py): a bounded map that, when it
//! grows past its capacity, drops its oldest half (and one more), oldest
//! meaning least recently inserted. Used for messages.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

/// A bounded, insertion-ordered map.
#[derive(Debug, Clone)]
pub struct Cache<K, V> {
    capacity: usize,
    dropped: usize,
    next: u64,
    entries: HashMap<K, (u64, V)>,
    order: BTreeMap<u64, K>,
}

impl<K: Hash + Eq + Clone, V> Cache<K, V> {
    /// An empty cache keeping at most `capacity` entries.
    pub fn new(capacity: usize) -> Self {
        Self::dropping(capacity, capacity / 2 + 1)
    }

    /// An empty cache keeping at most `capacity` entries, dropping the
    /// oldest `dropped` when it grows past it (pyrofork `Sticker.cache`:
    /// 250 and 50).
    pub fn dropping(capacity: usize, dropped: usize) -> Self {
        Cache {
            capacity,
            dropped,
            next: 0,
            entries: HashMap::new(),
            order: BTreeMap::new(),
        }
    }

    /// The value of `key`, if cached.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|(_, v)| v)
    }

    /// Sets `key` (as the newest entry), then drops the oldest entries
    /// (`capacity / 2 + 1` by default) if the cache is over capacity.
    pub fn insert(&mut self, key: K, value: V) {
        if let Some((stamp, _)) = self.entries.remove(&key) {
            self.order.remove(&stamp);
        }
        let stamp = self.next;
        self.next += 1;
        self.order.insert(stamp, key.clone());
        self.entries.insert(key, (stamp, value));
        if self.entries.len() > self.capacity {
            for _ in 0..self.dropped {
                let Some((_, oldest)) = self.order.pop_first() else {
                    break;
                };
                self.entries.remove(&oldest);
            }
        }
    }

    /// Removes `key` (pyrofork `store.pop(key, None)`).
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let (stamp, value) = self.entries.remove(key)?;
        self.order.remove(&stamp);
        Some(value)
    }

    /// The keys, oldest first.
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.order.values()
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
