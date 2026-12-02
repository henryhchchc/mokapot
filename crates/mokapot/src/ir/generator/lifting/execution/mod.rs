//! Lifting and successor construction for one reachable structural block.

mod effects;
mod exit_state;

use exit_state::ExitState;

use super::{
    Frame, bytecode,
    frame_block::{FrameArm, FrameBlock, FrameTerminator},
    values::ValueIds,
};
use crate::{
    ir::{
        BlockId, BlockKind, ControlTransfer,
        generator::{
            control_flow::{BlockExit, Cfg, CfgNode},
            error::{Error, ResultExt},
        },
    },
    jvm::code::ProgramCounter,
};

/// Interprets structural blocks for frame inference and SSA emission.
pub(super) struct BlockInterpreter<'method, 'cfg> {
    cfg: &'cfg Cfg<'method>,
}

impl<'method, 'cfg> BlockInterpreter<'method, 'cfg> {
    pub(super) const fn new(cfg: &'cfg Cfg<'method>) -> Self {
        Self { cfg }
    }

    /// Interprets one block, producing its analyzed block.
    ///
    /// Its successor targets and arms were fixed before frame analysis.
    pub(super) fn interpret(
        &self,
        values: &mut ValueIds<'_>,
        block: BlockId,
        input: Frame,
    ) -> Result<FrameBlock<'method>, Error> {
        let node = self.cfg.block(block);
        match node {
            CfgNode::Code {
                start_pc,
                end_pc,
                exit,
            } => self.interpret_bytecode(values, *start_pc, *end_pc, exit, input),
            CfgNode::LandingPad { successor } => {
                let caught = *input.handler_exception()?;
                let kind = BlockKind::LandingPad { exception: caught };
                Ok(Self::interpret_landing_pad(*successor, input, kind))
            }
        }
    }

    /// Interprets a landing pad, which unconditionally enters its handler block.
    const fn interpret_landing_pad(
        successor: BlockId,
        input: Frame,
        kind: BlockKind,
    ) -> FrameBlock<'method> {
        let target = FrameArm::block(successor, ControlTransfer::Unconditional, input);
        FrameBlock {
            kind,
            operations: Vec::new(),
            terminator: FrameTerminator::Goto { target },
            terminator_source: None,
        }
    }

    fn interpret_bytecode(
        &self,
        values: &mut ValueIds<'_>,
        start_pc: ProgramCounter,
        end_pc: ProgramCounter,
        exit: &BlockExit<'method, BlockId>,
        input: Frame,
    ) -> Result<FrameBlock<'method>, Error> {
        let mut frame = input;
        let mut instructions = self.cfg.body().instructions().range(start_pc..=end_pc);
        let (final_pc, instruction) = instructions
            .next_back()
            .expect("a structural block contains its final instruction");
        debug_assert_eq!(
            final_pc, end_pc,
            "the block's last instruction is not at its end pc"
        );
        let mut operations = Vec::new();
        for (pc, instruction) in instructions {
            if let Some(operation) =
                bytecode::lift_instruction(values, &instruction, &mut frame).at_pc(pc)?
                && values.emits_ssa()
            {
                operations.push((pc, operation));
            }
        }
        let terminator_source = exit.forces_block_boundary().then_some(final_pc);
        let exit_state = ExitState::new(instruction, final_pc, frame, exit);
        let terminator = exit_state
            .terminate(values, exit, &mut operations)
            .at_pc(final_pc)?;
        Ok(FrameBlock {
            kind: BlockKind::Code,
            operations,
            terminator,
            terminator_source,
        })
    }
}
