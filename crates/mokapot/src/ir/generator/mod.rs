//! Converts JVM bytecode into completed `MokaIR`.
//!
//! Generation proceeds through three explicit phases:
//!
//! 1. [`control_flow`] validates decoded bytecode and builds a reachable CFG.
//! 2. [`data_flow`] propagates JVM frames and resolves them into provisional SSA.
//! 3. [`canonicalize`] simplifies provisional block parameters.
//!
//! Resolution records JVM origins for addressable IR instructions.
//!
//! The [`data_flow::lifting`] module contains the JVM opcode semantics
//! used while analyzing structural blocks.

mod canonicalize;
mod control_flow;
mod data_flow;
mod error;
mod remap;

pub use error::{Error as MokaIRBuildError, ErrorKind as MokaIRBuildErrorKind};

use super::MokaIRMethod;
use crate::jvm::Method;

pub(super) fn generate(method: Method<'_>) -> Result<MokaIRMethod<'_>, MokaIRBuildError> {
    let cfg = control_flow::Cfg::build(method)?;
    let mut ir = data_flow::lift(cfg)?;
    canonicalize::canonicalize_values(&mut ir.entry, &mut ir.blocks);
    Ok(ir)
}

#[cfg(test)]
mod tests;
