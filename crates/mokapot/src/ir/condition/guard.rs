use std::{
    cmp,
    collections::{HashSet, hash_set},
    fmt::Display,
    hash::{Hash, Hasher},
};

use itertools::Itertools;

use super::Literal;
use crate::intrinsics::{HashUnordered, hashset_partial_order};

/// A conjunction of literals carried by a conditional CFG edge.
///
/// An empty guard represents `⊤`.
#[derive(Debug, Clone)]
pub struct BranchGuard<P>(HashSet<Literal<P>>);

impl<P> PartialEq for BranchGuard<P>
where
    P: Hash + Eq,
{
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<P> Eq for BranchGuard<P> where P: Hash + Eq {}

impl<P> Hash for BranchGuard<P>
where
    P: Hash,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        (&self.0).hash_unordered(state);
    }
}

impl<P> PartialOrd for BranchGuard<P>
where
    P: Hash + Eq,
{
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        hashset_partial_order(&self.0, &other.0)
    }
}

impl<P> BranchGuard<P> {
    /// Creates the tautological guard `⊤`.
    #[must_use]
    pub fn tautology() -> Self {
        Self(HashSet::new())
    }

    /// Creates a guard containing a single literal.
    #[must_use]
    pub fn from_literal(literal: Literal<P>) -> Self
    where
        P: Hash + Eq,
    {
        Self(HashSet::from([literal]))
    }

    /// Returns whether this guard is `⊤`.
    #[must_use]
    pub fn is_tautology(&self) -> bool {
        self.0.is_empty()
    }

    /// Iterates over this guard's literals.
    ///
    /// The iteration order is unspecified.
    pub fn literals(&self) -> impl Iterator<Item = Literal<&P>> {
        self.0.iter().map(|literal| match literal {
            Literal::Positive(predicate) => Literal::Positive(predicate),
            Literal::Negative(predicate) => Literal::Negative(predicate),
        })
    }

    pub(crate) fn map_predicates(&mut self, mut map: impl FnMut(P) -> P)
    where
        P: Hash + Eq,
    {
        self.0 = std::mem::take(&mut self.0)
            .into_iter()
            .map(|literal| literal.map(&mut map))
            .collect();
    }

    /// Returns the number of unique predicates referenced by this guard.
    #[must_use]
    pub fn predicate_count(&self) -> usize
    where
        P: Hash + Eq,
    {
        self.0
            .iter()
            .map(|it| match it {
                Literal::Negative(predicate) | Literal::Positive(predicate) => predicate,
            })
            .unique()
            .count()
    }
}

impl<P: Display> Display for BranchGuard<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_tautology() {
            write!(f, "⊤")
        } else {
            let literals = self.0.iter().map(ToString::to_string).sorted();
            write!(f, "{}", literals.format(" && "))
        }
    }
}

impl<P> FromIterator<Literal<P>> for BranchGuard<P>
where
    P: Hash + Eq,
{
    fn from_iter<T: IntoIterator<Item = Literal<P>>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl<P> IntoIterator for BranchGuard<P> {
    type Item = Literal<P>;
    type IntoIter = hash_set::IntoIter<Literal<P>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
