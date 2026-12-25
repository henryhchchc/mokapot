//! Low-level utilities and abstractions used internally in this crate.

use std::{
    borrow::Borrow,
    cmp,
    collections::{HashMap, HashSet, hash_map::Entry},
    hash::Hash,
    ptr,
    sync::{LockResult, RwLock},
};

mod hash;
mod iter;
mod macros;
mod queued_map;

pub(crate) use hash::HashUnordered;
pub(crate) use iter::ExactSizeIteratorExt;
pub(crate) use macros::see_jvm_spec;
pub use queued_map::QueuedMap;

/// Gets the discriminant of an enum.
///
/// # Safety:
/// This function is safe to call as long as the enum is marked `repr(D)`.
///
pub(crate) const unsafe fn enum_discriminant<T, D>(value: &T) -> D
where
    D: Copy,
{
    // Because `Self` is marked `repr(D)`, its layout is a `repr(C)` `union`
    // between `repr(C)` structs, each of which has the `u8` discriminant as its first
    // field, so we can read the discriminant without offsetting the pointer.
    // See https://doc.rust-lang.org/std/mem/fn.discriminant.html#accessing-the-numeric-value-of-the-discriminant
    unsafe { *std::ptr::from_ref(value).cast::<D>() }
}

pub(crate) fn hashset_partial_order<T>(lhs: &HashSet<T>, rhs: &HashSet<T>) -> Option<cmp::Ordering>
where
    T: Hash + Eq,
{
    if lhs == rhs {
        Some(cmp::Ordering::Equal)
    } else if lhs.is_subset(rhs) {
        Some(cmp::Ordering::Less)
    } else if lhs.is_superset(rhs) {
        Some(cmp::Ordering::Greater)
    } else {
        None
    }
}

#[derive(Debug)]
pub(crate) struct Cache<K, V> {
    inner: RwLock<HashMap<K, Box<V>>>,
}

impl<K, V> Cache<K, V> {
    pub fn new() -> Self {
        Self {
            inner: RwLock::new(HashMap::new()),
        }
    }

    fn recover<T>(&self, lock: LockResult<T>) -> T {
        lock.unwrap_or_else(|error| {
            // A panicking generator leaves its entry vacant.
            self.inner.clear_poison();
            error.into_inner()
        })
    }

    pub fn get_or_try_put<G, E, Q>(&self, key: &Q, generator: G) -> Result<&V, E>
    where
        Q: ?Sized + Eq + Hash + ToOwned<Owned = K>,
        K: Eq + Hash + Borrow<Q>,
        G: FnOnce(&K) -> Result<V, E>,
    {
        let cache = self.recover(self.inner.read());
        let value = if let Some(value) = cache.get(key) {
            ptr::from_ref(value.as_ref())
        } else {
            drop(cache);
            let mut cache = self.recover(self.inner.write());
            // Another writer may have filled the entry between locks.
            match cache.entry(key.to_owned()) {
                Entry::Occupied(entry) => ptr::from_ref(entry.get().as_ref()),
                Entry::Vacant(entry) => {
                    let value = generator(entry.key())?;
                    ptr::from_ref(entry.insert(Box::new(value)).as_ref())
                }
            }
        };
        // SAFETY: The cache never removes or replaces a box. Its contents
        // stay at the same address and remain shared until self is dropped.
        Ok(unsafe { &*value })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{self, AtomicUsize};

    use super::*;

    #[test]
    fn failed_generation_can_be_retried() {
        let cache = Cache::new();
        let attempts = AtomicUsize::new(0);

        let failed = cache.get_or_try_put("key", |_| {
            attempts.fetch_add(1, atomic::Ordering::Relaxed);
            Err::<u32, _>("failed")
        });
        assert_eq!(failed, Err("failed"));

        let value = cache
            .get_or_try_put("key", |_| {
                attempts.fetch_add(1, atomic::Ordering::Relaxed);
                Ok::<_, &str>(42)
            })
            .unwrap();
        assert_eq!(*value, 42);
        assert_eq!(attempts.load(atomic::Ordering::Relaxed), 2);

        let cached = cache
            .get_or_try_put("key", |_| -> Result<u32, &str> {
                panic!("cached values must not be regenerated")
            })
            .unwrap();
        assert_eq!(*cached, 42);
    }

    #[test]
    fn miri_cached_references_survive_growth() {
        let cache = Cache::new();
        let get = |key| cache.get_or_try_put(&key, |&key| Ok::<_, ()>(key)).unwrap();
        let first = get(0);
        for key in 1..64 {
            get(key);
        }
        assert_eq!(*first, 0);
        assert!(ptr::eq(first, get(0)));
    }

    #[test]
    fn miri_get_or_try_put_generate_once() {
        let cache = Cache::new();
        let counter = AtomicUsize::new(0);
        let key = "key";
        let value = 42;
        let test = || {
            let result = cache.get_or_try_put(key, |_| {
                counter.fetch_add(1, atomic::Ordering::Relaxed);
                Ok::<_, ()>(value)
            });
            assert_eq!(&value, result.unwrap());
        };
        std::thread::scope(|scope| {
            for _ in 0..10 {
                scope.spawn(test);
            }
        });
        assert_eq!(1, counter.load(atomic::Ordering::Relaxed));
    }
}
