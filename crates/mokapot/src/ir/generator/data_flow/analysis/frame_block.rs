//! Block representation carrying analyzed frames on its successor arms.

use super::Frame;
use crate::{
    ir::{BlockId, BlockKind, ControlTransfer, Operation, Terminator},
    jvm::code::ProgramCounter,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FrameSource {
    Entry,
    Predecessor { source: BlockId, arm_index: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FrameBlock<'class> {
    pub kind: BlockKind,
    pub operations: Vec<(ProgramCounter, Operation<'class>)>,
    pub terminator: FrameTerminator<'class>,
    pub terminator_source: Option<ProgramCounter>,
}

/// One analyzed outgoing arm of a frame-carrying terminator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FrameArm<'class> {
    /// A continuation into `target`, carrying the frame delivered there.
    Block {
        /// The destination block.
        target: BlockId,
        /// The state transfer associated with this arm.
        transfer: ControlTransfer<'class>,
        /// The frame delivered to the destination.
        frame: Frame,
    },
    /// An exception escaping the method.
    Unwind,
}

impl<'class> FrameArm<'class> {
    /// Builds a continuation into `target` carrying `frame`.
    pub(super) const fn block(
        target: BlockId,
        transfer: ControlTransfer<'class>,
        frame: Frame,
    ) -> Self {
        Self::Block {
            target,
            transfer,
            frame,
        }
    }
}

pub(super) type FrameTerminator<'class> = Terminator<'class, FrameArm<'class>>;

impl FrameBlock<'_> {
    /// The frames this block sends to its successors.
    ///
    /// The CFG fixes arm order across interpretations. The index distinguishes
    /// parallel edges to the same target.
    pub(crate) fn outgoing_frames(
        &self,
        source: BlockId,
    ) -> impl Iterator<Item = (FrameSource, BlockId, &Frame)> {
        self.terminator
            .arms()
            .enumerate()
            .filter_map(move |(arm_index, arm)| match arm {
                FrameArm::Block { target, frame, .. } => Some((
                    FrameSource::Predecessor { source, arm_index },
                    *target,
                    frame,
                )),
                FrameArm::Unwind => None,
            })
    }
}
