use super::{Operation, Terminator, ValueId};

/// A scalar value defined on entry to a basic block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockParameter {
    /// The value defined by this parameter.
    pub value: ValueId,
}

/// A maximal reachable basic block in completed `MokaIR`.
///
/// Its parameters are bound simultaneously on entry, its operations execute in
/// order, and its single terminator defines every outgoing control-flow arm
/// and may define a result available only after successful completion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicBlock<'class> {
    /// The semantic role of this block.
    pub kind: BlockKind,
    /// The scalar parameters bound at block entry.
    pub parameters: Vec<BlockParameter>,
    /// The ordinary operations in execution order.
    pub operations: Vec<Operation<'class>>,
    /// The block terminator.
    pub terminator: Terminator<'class>,
}

impl<'class> BasicBlock<'class> {
    /// Iterates in execution order, including the operation attempted by a final [`Terminator::Try`].
    pub fn iter_operations(&self) -> impl Iterator<Item = &Operation<'class>> {
        self.operations.iter().chain(self.terminator.operation())
    }
}

/// The semantic role of a basic block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockKind {
    /// An ordinary code block.
    Code,
    /// An exception-handler landing pad defining the caught exception.
    LandingPad {
        /// The caught exception available on entry.
        exception: ValueId,
    },
}
