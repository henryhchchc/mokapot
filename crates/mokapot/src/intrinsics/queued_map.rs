//! FIFO scheduling with at most one queued entry per identity.

use std::{
    collections::{HashMap, VecDeque, hash_map::Entry},
    hash::Hash,
};

/// A map that dequeues entries in first-insertion order.
///
/// Each pending key is cloned once for the queue. Updating its value
/// preserves its position. Consuming iteration uses arbitrary hash order.
#[derive(Debug)]
pub struct QueuedMap<K, V> {
    entries: HashMap<K, V>,
    order: VecDeque<K>,
}

impl<K, V> Default for QueuedMap<K, V> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }
}

impl<K, V> IntoIterator for QueuedMap<K, V> {
    type IntoIter = std::collections::hash_map::IntoIter<K, V>;
    type Item = (K, V);

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<K: Eq + Hash + Clone, V> QueuedMap<K, V> {
    /// Queue a new key or update its pending value without changing its position.
    /// The merge function reports whether the value changed.
    pub(crate) fn insert_or_merge(
        &mut self,
        key: K,
        value: V,
        merge: impl FnOnce(&mut V, V) -> bool,
    ) -> Option<(&K, &V)> {
        let entry = match self.entries.entry(key) {
            Entry::Vacant(entry) => {
                self.order.push_back(entry.key().clone());
                entry.insert_entry(value)
            }
            Entry::Occupied(mut entry) => {
                if !merge(entry.get_mut(), value) {
                    return None;
                }
                entry
            }
        };
        // SAFETY: The key and value belong to self.entries and remain borrowed
        // through self after the temporary entry handle is dropped.
        Some(unsafe {
            (
                std::mem::transmute::<&K, &K>(entry.key()),
                std::mem::transmute::<&V, &V>(entry.get()),
            )
        })
    }

    pub(crate) fn pop_front(&mut self) -> Option<(K, V)> {
        let key = self.order.pop_front()?;
        self.entries.remove(&key).map(|value| (key, value))
    }
}

#[cfg(test)]
mod tests {
    use super::QueuedMap;

    #[test]
    fn coalesces_pending_entries_and_allows_rescheduling_after_pop() {
        let mut worklist = QueuedMap::default();
        worklist.insert_or_merge(1, (), |(), ()| false);
        worklist.insert_or_merge(2, (), |(), ()| false);
        worklist.insert_or_merge(1, (), |(), ()| false);
        assert_eq!(worklist.pop_front(), Some((1, ())));
        worklist.insert_or_merge(1, (), |(), ()| false);
        assert_eq!(worklist.pop_front(), Some((2, ())));
        assert_eq!(worklist.pop_front(), Some((1, ())));
        assert_eq!(worklist.pop_front(), None);
    }
}
