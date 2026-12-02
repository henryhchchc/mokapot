//! Branch guards over SSA values and constants.

mod guard;
mod literal;
mod predicate;

pub use guard::BranchGuard;
pub use literal::Literal;
pub use predicate::{Predicate, PredicateOperand};
