use std::{cmp, collections::HashMap};

use super::{PathCondition, SolvingBudget};
use crate::{
    analysis::fixed_point::{DataflowProblem, JoinSemiLattice},
    ir::{
        BlockId, ControlTransfer, MokaIRMethod, Operation, Successor, ValueId,
        condition::{BranchGuard, Literal, Predicate, PredicateOperand},
        expression::Expression,
    },
    jvm::ConstantVal,
};

/// A forward dataflow analysis that propagates path conditions through a CFG.
#[derive(Debug)]
pub(super) struct PathConditionProblem<'method, 'class> {
    method: &'method MokaIRMethod<'class>,
    constants: HashMap<ValueId, ConstantVal<'class>>,
    budget: SolvingBudget,
}

impl<'method, 'class> PathConditionProblem<'method, 'class> {
    /// Creates a path-condition analysis over the given method.
    #[must_use]
    pub(super) fn new(method: &'method MokaIRMethod<'class>, budget: SolvingBudget) -> Self {
        let constants = method
            .blocks()
            .flat_map(|(_, block)| &block.operations)
            .filter_map(|operation| match operation {
                Operation::Definition(value, Expression::Const(constant)) => {
                    Some((*value, *constant))
                }
                _ => None,
            })
            .collect();
        Self {
            method,
            constants,
            budget,
        }
    }

    fn normalize_guard(
        &self,
        guard: &BranchGuard<Predicate<'class>>,
    ) -> Option<BranchGuard<Predicate<'class>>> {
        let mut literals = Vec::new();
        for literal in guard.literals() {
            let canonical = literal
                .map(|predicate| self.normalize_predicate(predicate))
                .canonicalize();
            let value = match &canonical {
                Literal::Positive(predicate) => evaluate_atom(predicate),
                Literal::Negative(predicate) => evaluate_atom(predicate).map(|value| !value),
            };
            match value {
                Some(false) => return None,
                Some(true) => {}
                None => literals.push(canonical),
            }
        }
        Some(literals.into_iter().collect())
    }

    fn normalize_predicate(&self, predicate: &Predicate<'class>) -> Predicate<'class> {
        let mut predicate = predicate.clone();
        predicate.for_each_value_mut(|value| {
            if let PredicateOperand::Value(id) = value
                && let Some(&constant) = self.constants.get(id)
            {
                *value = PredicateOperand::Constant(constant);
            }
        });
        match predicate {
            Predicate::Equal(lhs, rhs) => normalize_equality(lhs, rhs, true),
            Predicate::NotEqual(lhs, rhs) => normalize_equality(lhs, rhs, false),
            mapped => mapped,
        }
    }
}

const fn normalize_equality<'class>(
    lhs: PredicateOperand<'class>,
    rhs: PredicateOperand<'class>,
    equal: bool,
) -> Predicate<'class> {
    use Predicate::{Equal, IsNonZero, IsNotNull, IsNull, IsZero, NotEqual};
    let (lhs, rhs) = match (lhs, rhs) {
        (constant @ PredicateOperand::Constant(_), variable @ PredicateOperand::Value(_)) => {
            (variable, constant)
        }
        pair => pair,
    };
    match (&lhs, &rhs, equal) {
        (PredicateOperand::Value(_), PredicateOperand::Constant(ConstantVal::Integer(0)), true) => {
            IsZero(lhs)
        }
        (
            PredicateOperand::Value(_),
            PredicateOperand::Constant(ConstantVal::Integer(0)),
            false,
        ) => IsNonZero(lhs),
        (PredicateOperand::Value(_), PredicateOperand::Constant(ConstantVal::Null), true) => {
            IsNull(lhs)
        }
        (PredicateOperand::Value(_), PredicateOperand::Constant(ConstantVal::Null), false) => {
            IsNotNull(lhs)
        }
        (_, _, true) => Equal(lhs, rhs),
        (_, _, false) => NotEqual(lhs, rhs),
    }
}

fn evaluate_atom(predicate: &Predicate) -> Option<bool> {
    use Predicate::{Equal, IsNegative, IsNull, IsPositive, IsZero, LessThan};
    let integer = |value: &PredicateOperand<'_>| match value {
        PredicateOperand::Constant(ConstantVal::Integer(value)) => Some(*value),
        _ => None,
    };
    let integers =
        |lhs: &PredicateOperand, rhs: &PredicateOperand| Some((integer(lhs)?, integer(rhs)?));
    match predicate {
        Equal(lhs, rhs) => {
            if matches!(lhs, PredicateOperand::Constant(ConstantVal::Null))
                && matches!(rhs, PredicateOperand::Constant(ConstantVal::Null))
            {
                Some(true)
            } else {
                integers(lhs, rhs).map(|(lhs, rhs)| lhs == rhs)
            }
        }
        LessThan(lhs, rhs) => integers(lhs, rhs).map(|(lhs, rhs)| lhs < rhs),
        IsNull(value) => {
            matches!(value, PredicateOperand::Constant(ConstantVal::Null)).then_some(true)
        }
        IsZero(value) => integer(value).map(|value| value == 0),
        IsPositive(value) => integer(value).map(|value| value > 0),
        IsNegative(value) => integer(value).map(|value| value < 0),
        _ => None,
    }
}

impl<'class> DataflowProblem for PathConditionProblem<'_, 'class> {
    type Location = BlockId;

    type Fact = PathConditionFact<'class>;

    type Err = !;

    fn seeds(&self) -> impl IntoIterator<Item = (Self::Location, Self::Fact)> {
        [(self.method.entry.block, PathConditionFact::one(self.budget))]
    }

    fn flow(
        &mut self,
        location: &Self::Location,
        fact: &Self::Fact,
    ) -> Result<impl IntoIterator<Item = (Self::Location, Self::Fact)>, Self::Err> {
        let block = self
            .method
            .block(*location)
            .expect("a dataflow location is a block of the method");
        Ok(block.terminator.successors().filter_map(|successor| {
            let Successor::Block {
                target, transfer, ..
            } = successor
            else {
                return None;
            };
            let propagated = match transfer {
                ControlTransfer::Conditional(guard) => {
                    fact.conjoin_branch_guard(self.normalize_guard(guard)?)
                }
                ControlTransfer::Unconditional | ControlTransfer::Exception(_) => fact.clone(),
            };
            (!propagated.is_contradiction()).then_some((*target, propagated))
        }))
    }
}

/// Internal lattice wrapper used by the generic fixed-point solver.
///
/// Facts are reduced without generalization; the returned ones are generalized
/// by [`PathCondition::analyze_with_budget`].
#[derive(Debug, Clone)]
pub(super) struct PathConditionFact<'class> {
    inner: PathCondition<Predicate<'class>>,
    budget: SolvingBudget,
}

impl<'class> PathConditionFact<'class> {
    pub(super) fn one(budget: SolvingBudget) -> Self {
        Self::new(PathCondition::one(), budget)
    }

    pub(super) fn new(inner: PathCondition<Predicate<'class>>, budget: SolvingBudget) -> Self {
        let inner = inner.reduce_without_generalization(budget);
        Self { inner, budget }
    }

    pub(super) fn conjoin_branch_guard(
        &self,
        branch_guard: BranchGuard<Predicate<'class>>,
    ) -> Self {
        if branch_guard.is_tautology() {
            return self.clone();
        }
        Self::new(self.inner.conjoin_branch_guard(branch_guard), self.budget)
    }

    pub(super) fn is_contradiction(&self) -> bool {
        self.inner.is_contradiction()
    }

    pub(super) fn into_inner(self) -> PathCondition<Predicate<'class>> {
        self.inner
    }
}

impl PartialEq for PathConditionFact<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(cmp::Ordering::Equal)
    }
}

impl Eq for PathConditionFact<'_> {}

impl PartialOrd for PathConditionFact<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        debug_assert_eq!(self.budget, other.budget);
        self.inner.cover.entailment_cmp(&other.inner.cover)
    }
}

impl JoinSemiLattice for PathConditionFact<'_> {
    fn join_assign(&mut self, other: Self) -> bool {
        debug_assert_eq!(self.budget, other.budget);
        if other.inner.cover == self.inner.cover || other.inner.cover.implies(&self.inner.cover) {
            return false;
        }
        let inner = std::mem::replace(&mut self.inner, PathCondition::zero());
        *self = Self::new(inner | other.inner, self.budget);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ir::test::prelude::{code, ids, ir_method, void},
        jvm::ConstantVal::Null,
    };

    #[test]
    fn normalize_guard_folds_constant_predicates_with_their_polarity() {
        use Literal::{Negative, Positive};
        use Predicate::{GreaterThanOrEqual, IsNonZero, IsNotNull, NotEqual};
        let [entry] = ids(0);
        let method = ir_method(entry, HashMap::from([code(entry, void())]));
        let problem = PathConditionProblem::new(&method, SolvingBudget::default());
        let int = |value| PredicateOperand::Constant(ConstantVal::Integer(value));
        let cases = [
            (Positive(GreaterThanOrEqual(int(1), int(2))), false),
            (Positive(NotEqual(int(0), int(1))), true),
            (Positive(IsNotNull(PredicateOperand::Constant(Null))), false),
            (Negative(IsNonZero(int(0))), true),
        ];

        for (literal, expected_taken) in cases {
            let normalized = problem.normalize_guard(&BranchGuard::from_literal(literal));
            assert_eq!(normalized.is_some(), expected_taken);
            if expected_taken {
                assert!(normalized.unwrap().is_tautology());
            }
        }
    }
}
