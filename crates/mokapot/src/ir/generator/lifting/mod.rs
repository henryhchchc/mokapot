//! Infers JVM frame shapes and uses them to construct provisional SSA.

mod analysis;
mod bytecode;
mod emit;
mod execution;
mod frame;
mod frame_block;
mod values;

use super::{control_flow::Cfg, error::Error};
use crate::ir::MokaIRMethod;
pub(super) use frame::FrameError;
use frame::{Frame, StackOperation};
use values::ValueContext;

impl<'class> Cfg<'class> {
    /// Lifts reachable blocks into provisional SSA.
    pub(super) fn lift(&self) -> Result<MokaIRMethod<'class>, Error> {
        let (values, entry) = ValueContext::for_cfg(self)?;
        let inputs = analysis::infer_shapes(self, &entry)?;
        emit::emit(self, inputs, &entry, values)
    }
}
