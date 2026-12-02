//! Converts JVM bytecode into completed `MokaIR`.
//!
//! Generation proceeds through three explicit phases:
//!
//! 1. [`control_flow`] validates decoded bytecode and builds a reachable CFG.
//! 2. [`lifting`] infers JVM frame shapes and emits provisional SSA.
//! 3. [`canonicalize`] simplifies provisional block parameters.
//!
//! SSA emission records JVM origins for addressable IR instructions.
//!
//! Frame inference and SSA emission share the JVM opcode semantics in
//! [`lifting::bytecode`].

mod canonicalize;
mod control_flow;
mod error;
mod lifting;

pub use error::{Error as MokaIRBuildError, ErrorKind as MokaIRBuildErrorKind};

use super::MokaIRMethod;
use crate::jvm::Method;

pub(super) fn generate(method: Method<'_>) -> Result<MokaIRMethod<'_>, MokaIRBuildError> {
    let mut ir = control_flow::Cfg::build(method)?.lift()?;
    canonicalize::canonicalize_values(&mut ir.entry, &mut ir.blocks);
    Ok(ir)
}

#[cfg(test)]
mod tests;
