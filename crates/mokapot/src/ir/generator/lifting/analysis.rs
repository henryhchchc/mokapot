//! Fixed-point inference of reachable block-entry frame shapes.

use super::{Frame, execution::BlockInterpreter, frame::FrameShape, values::ValueIds};
use crate::{
    analysis::fixed_point::{self, DataflowProblem, FactsMap, QueuedFactsMap},
    ir::{
        BlockId,
        generator::{
            control_flow::Cfg,
            error::{Error, ErrorKind},
        },
    },
};

pub(super) fn infer_shapes(cfg: &Cfg<'_>, entry: &Frame) -> Result<Vec<(BlockId, Frame)>, Error> {
    let mut problem = FrameShapeProblem {
        cfg,
        entry_shape: FrameShape::of(entry.clone()),
    };
    let mut shapes: QueuedFactsMap<_, _> = fixed_point::solve(&mut problem)?;
    let mut inputs = Vec::with_capacity(cfg.block_count());
    while let Some((id, shape)) = shapes.pop_one() {
        let FrameShape::Valid(frame) = shape else {
            unreachable!("shape inference reports conflicts");
        };
        inputs.push((id, frame));
    }
    Ok(inputs)
}

struct FrameShapeProblem<'method, 'cfg> {
    cfg: &'cfg Cfg<'method>,
    entry_shape: FrameShape,
}

impl DataflowProblem for FrameShapeProblem<'_, '_> {
    type Location = BlockId;
    type Fact = FrameShape;
    type Err = Error;

    fn seeds(&self) -> impl IntoIterator<Item = (BlockId, FrameShape)> {
        [(self.cfg.entry_block(), self.entry_shape.clone())]
    }

    fn flow(
        &mut self,
        location: &BlockId,
        fact: &FrameShape,
    ) -> Result<impl IntoIterator<Item = (BlockId, FrameShape)>, Error> {
        let FrameShape::Valid(input) = fact else {
            return Err(Error {
                pc: self.cfg.block(*location).start_pc(),
                kind: ErrorKind::IncompatibleFrameShape,
            });
        };
        let block = BlockInterpreter::new(self.cfg).interpret(
            &mut ValueIds::Shape,
            *location,
            input.clone(),
        )?;
        Ok(block
            .into_successor_frames()
            .map(|(target, frame)| (target, FrameShape::Valid(frame))))
    }
}
