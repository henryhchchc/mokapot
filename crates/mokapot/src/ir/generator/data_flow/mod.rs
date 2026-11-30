//! Propagates JVM frames through reachable blocks, constructing provisional SSA.

mod analysis;
mod frame;
mod lifting;
mod resolve;
mod values;

#[cfg(test)]
mod tests;

use super::{control_flow::Cfg, error::Error};
use crate::ir::MokaIRMethod;
pub(super) use frame::FrameError;
use frame::{Frame, Position, StackOperation};

/// Lifts reachable blocks into provisional SSA.
pub(super) fn lift(cfg: Cfg<'_>) -> Result<MokaIRMethod<'_>, Error> {
    let method = cfg.method();
    let solution = analysis::DataflowSolver::new(&cfg)?.solve()?;
    drop(cfg);
    Ok(resolve::resolve(method, solution))
}
