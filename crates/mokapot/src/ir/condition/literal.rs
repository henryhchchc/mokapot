//! Signed predicates used as boolean literals in conditions.

use std::ops::Not;

use derive_more::Display;

/// A positive or negative occurrence of a predicate.
#[derive(Debug, PartialEq, Eq, Clone, Hash, Display)]
pub enum Literal<P> {
    /// An unnegated predicate.
    #[display("{_0}")]
    Positive(P),
    /// A negated predicate.
    #[display("~({_0})")]
    Negative(P),
}

impl<P> Literal<P> {
    pub(crate) fn map<Q>(self, map: impl FnOnce(P) -> Q) -> Literal<Q> {
        match self {
            Self::Positive(predicate) => Literal::Positive(map(predicate)),
            Self::Negative(predicate) => Literal::Negative(map(predicate)),
        }
    }
}

impl<P> Not for Literal<P> {
    type Output = Self;

    fn not(self) -> Self::Output {
        match self {
            Self::Positive(predicate) => Self::Negative(predicate),
            Self::Negative(predicate) => Self::Positive(predicate),
        }
    }
}
