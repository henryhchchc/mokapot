//! Emits SSA from the solved block-entry shapes.

use std::collections::HashMap;

use super::{
    Frame,
    execution::BlockInterpreter,
    frame_block::{FrameArm, FrameBlock},
    values::{ValueContext, ValueIds},
};
use crate::ir::{
    BasicBlock, BlockId, BlockParameter, MethodEntry, MokaIRMethod, SourceMap, Successor, ValueId,
    generator::{
        control_flow::{Cfg, CfgNode},
        error::Error,
    },
};

pub(super) fn emit<'class>(
    cfg: &Cfg<'class>,
    inputs: Vec<(BlockId, Frame)>,
    entry_frame: &Frame,
    mut values: ValueContext,
) -> Result<MokaIRMethod<'class>, Error> {
    let layouts: HashMap<_, _> = inputs
        .iter()
        .map(|(id, frame)| (*id, ParameterLayout::new(cfg.block(*id), frame)))
        .collect();
    let entry = cfg.entry_block();
    let entry_arguments = layouts[&entry].arguments(entry_frame);
    let interpreter = BlockInterpreter::new(cfg);
    let mut source_map = SourceMap::with_capacity(inputs.len());
    let mut blocks = HashMap::with_capacity(inputs.len());
    for (id, mut input) in inputs {
        let parameters = layouts[&id].name_parameters(id, &mut input, &mut values);
        let block = interpreter.interpret(&mut ValueIds::Ssa(&mut values), id, input)?;
        blocks.insert(
            id,
            block.into_ssa(id, parameters, &layouts, &mut source_map),
        );
    }
    let method = cfg.method();
    let (this, parameters) = values.into_method_values();
    Ok(MokaIRMethod {
        access_flags: method.access_flags(),
        name: method.name(),
        descriptor: method.descriptor(),
        owner: method.owner().name(),
        entry: MethodEntry {
            block: entry,
            arguments: entry_arguments,
        },
        blocks,
        this,
        parameters,
        source_map,
    })
}

struct ParameterLayout {
    local_slots: Vec<usize>,
    /// Landing pads define the caught exception instead of taking a stack argument.
    stack_arguments: Option<usize>,
}

impl ParameterLayout {
    fn new(node: &CfgNode<'_>, frame: &Frame) -> Self {
        let local_slots = frame
            .locals
            .slot_values()
            .enumerate()
            .filter_map(|(slot, value)| value.map(|_| slot))
            .collect();
        let stack_arguments = match node {
            CfgNode::Code { .. } => Some(frame.stack.values().len()),
            CfgNode::LandingPad { .. } => None,
        };
        Self {
            local_slots,
            stack_arguments,
        }
    }

    fn name_parameters(
        &self,
        id: BlockId,
        frame: &mut Frame,
        values: &mut ValueContext,
    ) -> Vec<BlockParameter> {
        let mut parameters =
            Vec::with_capacity(self.local_slots.len() + self.stack_arguments.unwrap_or_default());
        let mut name = |slot: &mut ValueId| {
            *slot = values.fresh();
            parameters.push(BlockParameter { value: *slot });
        };
        frame.locals.values_mut().for_each(&mut name);
        if self.stack_arguments.is_some() {
            frame.stack.values_mut().for_each(name);
        } else {
            let caught = values.caught_exception(id);
            for slot in frame.stack.values_mut() {
                *slot = caught;
            }
        }
        parameters
    }

    fn arguments(&self, frame: &Frame) -> Vec<ValueId> {
        let locals = self.local_slots.iter().map(|&slot| {
            *frame
                .locals
                .slot_values()
                .nth(slot)
                .flatten()
                .expect("each incoming frame supplies the target's usable locals")
        });
        let stack = frame.stack.values();
        debug_assert!(
            self.stack_arguments
                .is_none_or(|count| count == stack.len())
        );
        locals
            .chain(stack.take(self.stack_arguments.unwrap_or_default()))
            .collect()
    }
}

impl<'class> FrameBlock<'class> {
    fn into_ssa(
        self,
        id: BlockId,
        parameters: Vec<BlockParameter>,
        layouts: &HashMap<BlockId, ParameterLayout>,
        source_map: &mut SourceMap,
    ) -> BasicBlock<'class> {
        let terminator = self.terminator.map_arms(|arm| match arm {
            FrameArm::Block {
                target,
                transfer,
                frame,
            } => Successor::Block {
                target,
                arguments: layouts[&target].arguments(&frame),
                transfer,
            },
            FrameArm::Unwind => Successor::Unwind,
        });
        if let Some(origin) = self.terminator_source {
            source_map.record_terminator(origin, id);
        }
        let operations = self
            .operations
            .into_iter()
            .enumerate()
            .map(|(index, (pc, operation))| {
                source_map.record_operation(pc, id, index);
                operation
            })
            .collect();
        BasicBlock {
            kind: self.kind,
            parameters,
            operations,
            terminator,
        }
    }
}
