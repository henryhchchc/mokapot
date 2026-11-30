//! Worklist orchestration for reachable block analysis.

use std::collections::{HashMap, hash_map::Entry};

use super::{
    DataflowParts, ValueContext, block_state::BlockState, execution::BlockInterpreter,
    frame_block::FrameSource,
};
use crate::{
    intrinsics::Worklist,
    ir::{
        BlockId,
        generator::{control_flow::Cfg, error::Error},
    },
};

pub(crate) struct DataflowSolver<'method, 'cfg> {
    interpreter: BlockInterpreter<'method, 'cfg>,
    values: ValueContext,
    blocks: HashMap<BlockId, BlockState<'method>>,
}

impl<'method, 'cfg> DataflowSolver<'method, 'cfg> {
    pub(crate) fn new(cfg: &'cfg Cfg<'method>) -> Result<Self, Error> {
        let (values, initial_frame) = ValueContext::for_cfg(cfg)?;
        let interpreter = BlockInterpreter::new(cfg);
        let mut blocks = HashMap::with_capacity(cfg.block_count());
        blocks.insert(
            interpreter.entry_block(),
            BlockState::new(FrameSource::Entry, initial_frame),
        );
        Ok(Self {
            interpreter,
            values,
            blocks,
        })
    }

    pub(crate) fn solve(mut self) -> Result<DataflowParts<'method>, Error> {
        let entry = self.interpreter.entry_block();
        let mut worklist = Worklist::default();
        worklist.schedule(entry);
        while let Some(block_id) = worklist.pop() {
            let state = self
                .blocks
                .get(&block_id)
                .expect("every scheduled block has analysis state");

            let input = state.input();
            let block = self
                .interpreter
                .interpret(&mut self.values, block_id, input)?;
            for (source, target, frame) in block.outgoing_frames(block_id) {
                let input_changed = match self.blocks.entry(target) {
                    Entry::Occupied(mut entry) => entry
                        .get_mut()
                        .add_frame(source, frame, &mut self.values)
                        .map_err(|kind| Error {
                            pc: self.interpreter.block_pc(target),
                            kind: kind.into(),
                        })?,
                    Entry::Vacant(entry) => {
                        entry.insert(BlockState::new(source, frame.clone()));
                        true
                    }
                };
                if input_changed {
                    worklist.schedule(target);
                }
            }
            self.blocks
                .get_mut(&block_id)
                .expect("interpreting a block preserves its state")
                .record_result(block);
        }

        let blocks = self
            .blocks
            .into_iter()
            .map(|(id, block)| (id, block.into_solution()))
            .collect();
        let (receiver_value, parameter_values) = self.values.into_method_values();
        Ok(DataflowParts {
            entry,
            blocks,
            this_value: receiver_value,
            parameter_values,
        })
    }
}
