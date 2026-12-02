use derive_more::{Display, From};

use super::Literal;
use crate::{ir::ValueId, jvm::ConstantVal};

/// A branch predicate over SSA values and JVM constants.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Display)]
pub enum Predicate<'class> {
    /// The two arguments are equal.
    #[display("{_0} == {_1}")]
    Equal(PredicateOperand<'class>, PredicateOperand<'class>),
    /// The two arguments are not equal.
    #[display("{_0} != {_1}")]
    NotEqual(PredicateOperand<'class>, PredicateOperand<'class>),
    /// The first argument is less than the second.
    #[display("{_0} < {_1}")]
    LessThan(PredicateOperand<'class>, PredicateOperand<'class>),
    /// The first argument is less than or equal to the second.
    #[display("{_0} <= {_1}")]
    LessThanOrEqual(PredicateOperand<'class>, PredicateOperand<'class>),
    /// The first argument is greater than the second.
    #[display("{_0} > {_1}")]
    GreaterThan(PredicateOperand<'class>, PredicateOperand<'class>),
    /// The first argument is greater than or equal to the second.
    #[display("{_0} >= {_1}")]
    GreaterThanOrEqual(PredicateOperand<'class>, PredicateOperand<'class>),
    /// The argument is null.
    #[display("{_0} == null")]
    IsNull(PredicateOperand<'class>),
    /// The argument is not null.
    #[display("{_0} != null")]
    IsNotNull(PredicateOperand<'class>),
    /// The argument is zero.
    #[display("{_0} == 0")]
    IsZero(PredicateOperand<'class>),
    /// The argument is not zero.
    #[display("{_0} != 0")]
    IsNonZero(PredicateOperand<'class>),
    /// The argument is positive.
    #[display("{_0} > 0")]
    IsPositive(PredicateOperand<'class>),
    /// The argument is negative.
    #[display("{_0} < 0")]
    IsNegative(PredicateOperand<'class>),
    /// The argument is non-negative.
    #[display("{_0} >= 0")]
    IsNonNegative(PredicateOperand<'class>),
    /// The argument is non-positive.
    #[display("{_0} <= 0")]
    IsNonPositive(PredicateOperand<'class>),
}

impl Literal<Predicate<'_>> {
    pub(crate) fn canonicalize(self) -> Self {
        match self {
            Self::Positive(predicate) => predicate.into_canonical_literal(),
            Self::Negative(predicate) => !predicate.into_canonical_literal(),
        }
    }
}

impl<'class> From<Predicate<'class>> for Literal<Predicate<'class>> {
    fn from(predicate: Predicate<'class>) -> Self {
        predicate.into_canonical_literal()
    }
}

/// An SSA value or JVM constant used by a predicate.
#[derive(Debug, PartialEq, Eq, Clone, Hash, Display, From)]
pub enum PredicateOperand<'class> {
    /// A value produced by the IR.
    Value(#[from] ValueId),
    /// A JVM constant embedded in the condition.
    Constant(#[from] ConstantVal<'class>),
}

impl<'class> Predicate<'class> {
    const fn into_canonical_literal(self) -> Literal<Self> {
        use Literal::{Negative, Positive};
        use Predicate::{
            Equal, GreaterThan, GreaterThanOrEqual, IsNegative, IsNonNegative, IsNonPositive,
            IsNonZero, IsNotNull, IsNull, IsPositive, IsZero, LessThan, LessThanOrEqual, NotEqual,
        };

        match self {
            Equal(lhs, rhs) => Positive(Equal(lhs, rhs)),
            NotEqual(lhs, rhs) => Negative(Equal(lhs, rhs)),
            LessThan(lhs, rhs) => Positive(LessThan(lhs, rhs)),
            LessThanOrEqual(lhs, rhs) => Negative(LessThan(rhs, lhs)),
            GreaterThan(lhs, rhs) => Positive(LessThan(rhs, lhs)),
            GreaterThanOrEqual(lhs, rhs) => Negative(LessThan(lhs, rhs)),
            IsNull(value) => Positive(IsNull(value)),
            IsNotNull(value) => Negative(IsNull(value)),
            IsZero(value) => Positive(IsZero(value)),
            IsNonZero(value) => Negative(IsZero(value)),
            IsPositive(value) => Positive(IsPositive(value)),
            IsNegative(value) => Positive(IsNegative(value)),
            IsNonNegative(value) => Negative(IsNegative(value)),
            IsNonPositive(value) => Negative(IsPositive(value)),
        }
    }

    pub(crate) fn for_each_value_mut(
        &mut self,
        mut visit: impl FnMut(&mut PredicateOperand<'class>),
    ) {
        use Predicate::{
            Equal, GreaterThan, GreaterThanOrEqual, IsNegative, IsNonNegative, IsNonPositive,
            IsNonZero, IsNotNull, IsNull, IsPositive, IsZero, LessThan, LessThanOrEqual, NotEqual,
        };

        match self {
            Equal(lhs, rhs)
            | NotEqual(lhs, rhs)
            | LessThan(lhs, rhs)
            | LessThanOrEqual(lhs, rhs)
            | GreaterThan(lhs, rhs)
            | GreaterThanOrEqual(lhs, rhs) => {
                visit(lhs);
                visit(rhs);
            }
            IsNull(value) | IsNotNull(value) | IsZero(value) | IsNonZero(value)
            | IsPositive(value) | IsNegative(value) | IsNonNegative(value)
            | IsNonPositive(value) => visit(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::test::prelude::ids;

    #[test]
    fn conversion_canonicalizes_comparison_and_complement_predicates() {
        let [x_id, y_id] = ids(0);
        let x = PredicateOperand::Value(x_id);
        let y = PredicateOperand::Value(y_id);
        assert_eq!(
            Literal::from(Predicate::GreaterThan(x.clone(), y.clone())),
            Literal::Positive(Predicate::LessThan(y.clone(), x.clone()))
        );
        assert_eq!(
            Literal::from(Predicate::GreaterThanOrEqual(x.clone(), y.clone())),
            Literal::Negative(Predicate::LessThan(x.clone(), y.clone()))
        );
        assert_eq!(
            Literal::from(Predicate::LessThanOrEqual(x.clone(), y.clone())),
            Literal::Negative(Predicate::LessThan(y.clone(), x.clone()))
        );
        assert_eq!(
            Literal::from(Predicate::NotEqual(x.clone(), y.clone())),
            Literal::Negative(Predicate::Equal(x.clone(), y.clone()))
        );
        assert_eq!(
            Literal::from(Predicate::IsNonZero(x.clone())),
            Literal::Negative(Predicate::IsZero(x.clone()))
        );
        assert_eq!(
            Literal::from(Predicate::IsNotNull(x.clone())),
            Literal::Negative(Predicate::IsNull(x.clone()))
        );
    }
}
