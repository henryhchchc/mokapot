//! Low-level utilities and abstractions used internally in this crate.

use std::{cmp, collections::HashSet, hash::Hash};

mod hash;
mod iter;
mod macros;
mod queued_map;

pub(crate) use hash::HashUnordered;
pub(crate) use iter::ExactSizeIteratorExt;
pub(crate) use macros::see_jvm_spec;
pub use queued_map::QueuedMap;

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
