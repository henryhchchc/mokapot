//! A structural control-flow graph over decoded JVM bytecode.
//!
//! Validates every decoded instruction, including bytecode unreachable from
//! method entry, before partitioning supported bytecode into reachable blocks.

mod block_exit;
mod builder;
mod fallibility;
mod layout;

use std::collections::HashMap;

pub(super) use block_exit::{BlockExit, ExceptionArm, ExceptionTarget};

use crate::{
    ir::BlockId,
    jvm::{
        Method,
        code::{MethodBody, ProgramCounter},
    },
};

/// A control-flow graph whose block identities are fixed before dataflow
/// propagation begins.
pub(crate) struct Cfg<'method> {
    method: Method<'method>,
    body: MethodBody<'method>,
    entry: BlockId,
    blocks: HashMap<BlockId, CfgNode<'method>>,
}

impl<'method> Cfg<'method> {
    pub const fn method(&self) -> Method<'method> {
        self.method
    }

    pub const fn body(&self) -> MethodBody<'method> {
        self.body
    }

    pub const fn entry_block(&self) -> BlockId {
        self.entry
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    /// # Panics
    ///
    /// Panics unless `id` was allocated by this graph.
    pub fn block(&self, id: BlockId) -> &CfgNode<'method> {
        self.blocks
            .get(&id)
            .expect("a CFG block identity belongs to its graph")
    }
}

#[derive(Debug)]
pub(crate) enum CfgNode<'class> {
    Code {
        start_pc: ProgramCounter,
        end_pc: ProgramCounter,
        exit: BlockExit<'class, BlockId>,
    },
    LandingPad {
        successor: BlockId,
    },
}

impl CfgNode<'_> {
    pub const fn start_pc(&self) -> Option<ProgramCounter> {
        match self {
            Self::Code { start_pc, .. } => Some(*start_pc),
            Self::LandingPad { .. } => None,
        }
    }
}
