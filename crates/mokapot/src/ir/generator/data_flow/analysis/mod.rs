//! Frame shape inference for structural blocks.

mod execution;
mod frame_block;
mod solver;

pub(super) use execution::BlockInterpreter;
pub(super) use frame_block::{FrameArm, FrameBlock};
pub(super) use solver::infer_shapes;

use super::{Frame, lifting, values::ValueIds};
