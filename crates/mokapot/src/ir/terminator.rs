use std::{fmt, slice};

use super::{BlockId, Operation, Successor, ValueId};

/// A structurally valid control-flow operation ending a basic block.
///
/// The outgoing arm type is a parameter defaulting to [`Successor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terminator<'class, Arm = Successor<'class>> {
    /// Transfers control to one successor.
    Goto {
        /// The sole continuation.
        target: Arm,
    },
    /// Selects one of two guarded successors.
    Branch {
        /// The arm selected when the condition holds.
        taken: Arm,
        /// The arm selected when the condition does not hold.
        otherwise: Arm,
    },
    /// Selects an arm by matching a value, or takes the default arm.
    ///
    /// Each case arm carries a conditional guard matching the selected value
    /// against its case key, and the default arm carries the negation of every
    /// case.
    Switch {
        /// Ordered case arms.
        cases: Vec<Arm>,
        /// The arm selected when no key matches.
        default: Arm,
    },
    /// Selects the normal or an exceptional outcome of a fallible operation.
    Try {
        /// The operation attempted by this terminator.
        operation: Operation<'class>,
        /// The continuation taken after successful completion.
        normal: Arm,
        /// Ordered exceptional outcomes.
        exceptional: Vec<Arm>,
    },
    /// Attempts to complete the method normally, but may fail while exiting.
    Return {
        /// The returned value, or `None` for a void return.
        value: Option<ValueId>,
        /// Ordered failures possible while completing the return.
        exceptional: Vec<Arm>,
    },
    /// Throws an exception to an ordered handler or out of the method.
    Throw {
        /// The thrown value.
        value: ValueId,
        /// Ordered handlers followed by an optional unwind exit.
        exceptional: Vec<Arm>,
    },
}

impl<'class, Arm> Terminator<'class, Arm> {
    /// Maps every outgoing arm while preserving the terminator's structure.
    pub(super) fn map_arms<MappedArm>(
        self,
        mut map: impl FnMut(Arm) -> MappedArm,
    ) -> Terminator<'class, MappedArm> {
        match self {
            Self::Goto { target } => Terminator::Goto {
                target: map(target),
            },
            Self::Branch { taken, otherwise } => Terminator::Branch {
                taken: map(taken),
                otherwise: map(otherwise),
            },
            Self::Switch { cases, default } => Terminator::Switch {
                cases: cases.into_iter().map(&mut map).collect(),
                default: map(default),
            },
            Self::Try {
                operation,
                normal,
                exceptional,
            } => Terminator::Try {
                operation,
                normal: map(normal),
                exceptional: exceptional.into_iter().map(map).collect(),
            },
            Self::Return { value, exceptional } => Terminator::Return {
                value,
                exceptional: exceptional.into_iter().map(map).collect(),
            },
            Self::Throw { value, exceptional } => Terminator::Throw {
                value,
                exceptional: exceptional.into_iter().map(map).collect(),
            },
        }
    }

    /// Iterates mutably over outgoing arms in semantic order.
    pub(super) fn arms_mut(&mut self) -> impl Iterator<Item = &mut Arm> {
        let (head, tail): (&mut [_], &mut [_]) = match self {
            Self::Goto { target } => (slice::from_mut(target), &mut []),
            Self::Branch { taken, otherwise } => {
                (slice::from_mut(taken), slice::from_mut(otherwise))
            }
            Self::Switch { cases, default } => (cases, slice::from_mut(default)),
            Self::Try {
                normal,
                exceptional,
                ..
            } => (slice::from_mut(normal), exceptional),
            Self::Return { exceptional, .. } | Self::Throw { exceptional, .. } => {
                (&mut [], exceptional)
            }
        };
        head.iter_mut().chain(tail)
    }
}

impl<'class> Terminator<'class> {
    /// Iterates over outgoing arms in semantic order.
    pub fn successors(&self) -> impl Iterator<Item = &Successor<'class>> {
        let (head, tail): (&[_], &[_]) = match self {
            Self::Goto { target } => (slice::from_ref(target), &[]),
            Self::Branch { taken, otherwise } => {
                (slice::from_ref(taken), slice::from_ref(otherwise))
            }
            Self::Switch { cases, default } => (cases, slice::from_ref(default)),
            Self::Try {
                normal,
                exceptional,
                ..
            } => (slice::from_ref(normal), exceptional),
            Self::Return { exceptional, .. } | Self::Throw { exceptional, .. } => {
                (&[], exceptional)
            }
        };
        head.iter().chain(tail)
    }

    /// Yields block targets in arm order, retaining repeated targets and skipping unwind exits.
    pub fn block_targets(&self) -> impl Iterator<Item = BlockId> + '_ {
        self.successors().filter_map(Successor::block_target)
    }

    /// Returns the operation attempted by this terminator, if any.
    #[must_use]
    pub const fn operation(&self) -> Option<&Operation<'class>> {
        match self {
            Self::Try { operation, .. } => Some(operation),
            _ => None,
        }
    }
}

impl<Arm> fmt::Display for Terminator<'_, Arm> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Goto { .. } => f.write_str("goto"),
            Self::Branch { .. } => f.write_str("branch"),
            Self::Switch { .. } => f.write_str("switch"),
            Self::Try { operation, .. } => write!(f, "try {operation}"),
            Self::Return {
                value: Some(value), ..
            } => write!(f, "return {value}"),
            Self::Return { value: None, .. } => f.write_str("return"),
            Self::Throw { value, .. } => write!(f, "throw {value}"),
        }
    }
}
