//! Block representation carrying analyzed frames on its successor arms.

use smallvec::SmallVec;

use super::Frame;
use crate::{
    ir::{BlockId, BlockKind, ControlTransfer, Operation, Terminator},
    jvm::code::ProgramCounter,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FrameBlock<'class> {
    pub kind: BlockKind,
    pub operations: Vec<(ProgramCounter, Operation<'class>)>,
    pub terminator: FrameTerminator<'class>,
    pub terminator_source: Option<ProgramCounter>,
}

impl FrameBlock<'_> {
    /// Returns the frame delivered by each arm that continues to another block.
    pub(super) fn into_successor_frames(self) -> impl Iterator<Item = (BlockId, Frame)> {
        let mut successors = SmallVec::<[_; 2]>::new();
        self.terminator.map_arms(|arm| {
            if let FrameArm::Block { target, frame, .. } = arm {
                successors.push((target, frame));
            }
        });
        successors.into_iter()
    }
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
