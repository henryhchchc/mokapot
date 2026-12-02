use super::{
    BlockId, ValueId,
    condition::{BranchGuard, Predicate},
};
use crate::types::class_name::ClassName;

/// One outgoing arm of a terminator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Successor<'class> {
    /// Continues execution in a basic block.
    Block {
        /// The destination block.
        target: BlockId,
        /// Values supplied to the target block's parameters.
        arguments: Vec<ValueId>,
        /// The state transfer associated with this arm.
        transfer: ControlTransfer<'class>,
    },
    /// Propagates an exception out of the method.
    Unwind,
}

impl<'class> Successor<'class> {
    /// Returns the target block, or `None` when this arm exits by unwinding.
    #[must_use]
    pub const fn block_target(&self) -> Option<BlockId> {
        match self {
            Self::Block { target, .. } => Some(*target),
            Self::Unwind => None,
        }
    }
    /// Returns the values supplied to the target block's parameters.
    #[must_use]
    pub fn arguments(&self) -> &[ValueId] {
        match self {
            Self::Block { arguments, .. } => arguments,
            Self::Unwind => &[],
        }
    }
    /// Returns the state transfer associated with a block arm.
    ///
    /// Unwind arms have no block transfer.
    #[must_use]
    pub const fn transfer(&self) -> Option<&ControlTransfer<'class>> {
        match self {
            Self::Block { transfer, .. } => Some(transfer),
            Self::Unwind => None,
        }
    }
}

/// The semantics of one control-flow successor arm.
///
/// An exceptional arm always begins a new block, so an operation that can raise
/// never coalesces with the block its unguarded arm continues into.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ControlTransfer<'class> {
    /// An unguarded transfer that always reaches its target.
    Unconditional,
    /// A conditional transfer guarded by a conjunction of literals.
    Conditional(BranchGuard<Predicate<'class>>),
    /// An exceptional outcome selected by this catch type.
    ///
    /// `None` denotes a catch-all exception-table entry. Arm order retains
    /// JVM exception-handler precedence.
    Exception(Option<&'class ClassName>),
}
