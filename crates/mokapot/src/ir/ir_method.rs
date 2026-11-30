use std::collections::HashMap;

use super::{
    BasicBlock, BlockId, BlockParameter, InstructionLocation, MokaIRBuildError, Operation,
    SourceMap, Terminator, ValueId,
};
use crate::{
    jvm::{JavaStr, Method, method},
    types::{class_name::ClassName, method_descriptor::MethodDescriptor},
};

/// A completed scalar-SSA representation of the reachable part of a JVM method.
///
/// Blocks and values have opaque identities local to this method. Instructions
/// are addressed by structural locations, and block terminators are the sole
/// source of control-flow edges.
#[derive(Debug, Clone)]
pub struct MokaIRMethod<'class> {
    /// The access flags of the method.
    pub access_flags: method::AccessFlags,
    /// The name of the method.
    pub name: &'class JavaStr,
    /// The descriptor of the method.
    pub descriptor: &'class MethodDescriptor,
    /// The class that owns the method.
    pub owner: &'class ClassName,
    /// The invocation of the entry block.
    pub entry: MethodEntry,
    /// The mapping between JVM bytecode and the IR.
    pub source_map: SourceMap,
    /// The value representing `this`, if this is an instance method.
    pub this: Option<ValueId>,
    /// The values representing the method parameters.
    pub parameters: Vec<ValueId>,
    pub(super) blocks: HashMap<BlockId, BasicBlock<'class>>,
}

impl<'class> MokaIRMethod<'class> {
    /// Builds completed `MokaIR` from a JVM method.
    ///
    /// The result borrows JVM data from the method’s declaring class.
    ///
    /// JVM stack and local state are eliminated during construction, trivial
    /// block parameters are simplified, and only reachable blocks are emitted.
    ///
    /// # Errors
    ///
    /// Returns [`MokaIRBuildError`] when the method has no body, uses unsupported
    /// bytecode, has invalid bytecode structure or reachable frame state, or an
    /// internal construction invariant is violated.
    pub fn from_method(method: Method<'class>) -> Result<Self, MokaIRBuildError> {
        super::generator::generate(method)
    }

    /// Checks if the method is `static`.
    #[must_use]
    pub const fn is_static(&self) -> bool {
        self.access_flags.contains(method::AccessFlags::STATIC)
    }

    /// Looks up a block by its method-local identity.
    ///
    /// Identities outside this method's block set yield `None`.
    #[must_use]
    pub fn block(&self, id: BlockId) -> Option<&BasicBlock<'class>> {
        self.blocks.get(&id)
    }

    /// Iterates over all reachable blocks and their method-local identities.
    ///
    /// The iteration order is unspecified.
    pub fn blocks(&self) -> impl ExactSizeIterator<Item = (BlockId, &BasicBlock<'class>)> + '_ {
        self.blocks.iter().map(|(&id, block)| (id, block))
    }

    /// Resolves a block parameter, operation, or terminator by structural location.
    ///
    /// Locations outside this method's block structure yield `None`.
    #[must_use]
    pub fn instruction(&self, location: InstructionLocation) -> Option<InstructionRef<'_, 'class>> {
        Some(match location {
            InstructionLocation::BlockParameter { block, index } => {
                InstructionRef::BlockParameter(self.block(block)?.parameters.get(index)?)
            }
            InstructionLocation::Operation { block, index } => {
                InstructionRef::Operation(self.block(block)?.operations.get(index)?)
            }
            InstructionLocation::Terminator { block } => {
                InstructionRef::Terminator(&self.block(block)?.terminator)
            }
        })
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

/// The invocation boundary that supplies arguments to the method's entry block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodEntry {
    /// The invoked entry block.
    pub block: BlockId,
    /// The values supplied to the entry block's parameters.
    pub arguments: Vec<ValueId>,
}

#[cfg(feature = "petgraph")]
mod petgraph_impl {
    use crate::ir::{BlockId, MokaIRMethod, Successor};
    use petgraph::visit::{GraphBase, IntoNeighbors, Visitable};
    use std::collections::HashSet;

    impl GraphBase for MokaIRMethod<'_> {
        type EdgeId = (BlockId, BlockId);
        type NodeId = BlockId;
    }

    impl IntoNeighbors for &MokaIRMethod<'_> {
        type Neighbors = <Vec<BlockId> as IntoIterator>::IntoIter;

        fn neighbors(self, a: Self::NodeId) -> Self::Neighbors {
            let successors: Vec<_> = self
                .block(a)
                .into_iter()
                .flat_map(|bb| bb.terminator.arms().filter_map(Successor::block_target))
                .collect();
            successors.into_iter()
        }
    }

    impl Visitable for MokaIRMethod<'_> {
        type Map = HashSet<BlockId>;

        fn visit_map(&self) -> Self::Map {
            HashSet::new()
        }

        fn reset_map(&self, map: &mut Self::Map) {
            map.clear();
        }
    }
}
