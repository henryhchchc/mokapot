//! Structural instruction locations and the IR nodes they identify.

use derive_more::Display;

use super::{BlockId, BlockParameter, Terminator, ValueId, expression::Expression};

/// The structural location of an instruction within a method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstructionLocation {
    /// A block parameter at the given block-entry index.
    BlockParameter {
        /// The block containing the parameter.
        block: BlockId,
        /// The parameter's index in the block-entry list.
        index: usize,
    },
    /// An ordinary operation at the given block-local index.
    Operation {
        /// The block containing the operation.
        block: BlockId,
        /// The operation's index in the block's operation list.
        index: usize,
    },
    /// The terminator of the given block.
    Terminator {
        /// The block whose terminator is addressed.
        block: BlockId,
    },
}

impl InstructionLocation {
    /// Returns the block containing this instruction.
    #[must_use]
    pub const fn block(self) -> BlockId {
        match self {
            Self::BlockParameter { block, .. }
            | Self::Operation { block, .. }
            | Self::Terminator { block } => block,
        }
    }
}

/// A borrowed IR instruction resolved from an [`InstructionLocation`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstructionRef<'ir, 'class> {
    /// A parameter bound on block entry.
    BlockParameter(&'ir BlockParameter),
    /// An ordinary operation.
    Operation(&'ir Operation<'class>),
    /// A block terminator.
    Terminator(&'ir Terminator<'class>),
}

/// An ordinary non-parameter, non-terminator operation.
#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum Operation<'class> {
    /// Evaluates an expression and defines its result.
    #[display("{_0} = {_1}")]
    Definition(ValueId, Expression<'class>),
    /// Evaluates an expression solely for its effects.
    #[display("{_0}")]
    Effect(Expression<'class>),
}
