//! Scalar SSA intermediate representation of reachable JVM method behavior.
//!
//! Build a [`MokaIRMethod`] from a [`crate::jvm::Method`] with
//! [`MokaIRMethod::from_method`]. The result contains maximal [`BasicBlock`]s:
//! block-entry [`BlockParameter`]s, semantic [`Operation`]s in execution order, and
//! exactly one [`Terminator`]. The terminators' ordered [`Successor`] arms are
//! the authoritative control-flow graph.
//!
//! Each operand is one method-local [`ValueId`] with one defining site.
//! JVM local slots and the operand stack exist only while lifting. Effect-only
//! operations remain ordered but define no value. Potentially throwing
//! operations have distinct normal and exceptional successor arms, and each
//! reachable handler context has a distinct caught-exception value.
//!
//! [`SourceMap`] records sparse, bidirectional JVM provenance: erased stack
//! operations may have no IR node, while synthetic nodes such as block
//! parameters may have no JVM origin.

mod basic_block;
pub mod condition;
pub mod expression;
mod generator;
mod id_allocation;
mod identity;
mod instruction;
mod method;
mod source_map;
mod successor;
mod terminator;
#[cfg(test)]
pub(crate) mod test;

pub use basic_block::{BasicBlock, BlockKind, BlockParameter};
pub use generator::{MokaIRBuildError, MokaIRBuildErrorKind};
pub use identity::{BlockId, ValueId};
pub use instruction::{InstructionLocation, InstructionRef, Operation};
pub use method::{MethodEntry, MokaIRMethod};
pub use source_map::SourceMap;
pub use successor::{ControlTransfer, Successor};
pub use terminator::Terminator;

use id_allocation::{IdAllocator, NumericalId};
