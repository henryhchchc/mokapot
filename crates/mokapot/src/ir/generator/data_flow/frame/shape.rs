use std::cmp::Ordering;

use super::Frame;
use crate::{analysis::fixed_point::JoinSemiLattice, ir::generator::data_flow::values::ValueIds};

/// The frame layout at a reachable block. Occupied slots all carry the same placeholder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FrameShape {
    Valid(Frame),
    Conflict,
}

impl FrameShape {
    /// Projects a named frame onto its shape.
    pub(crate) fn of(mut frame: Frame) -> Self {
        let placeholder = ValueIds::shape_value();
        for value in frame.locals.values_mut().chain(frame.stack.values_mut()) {
            *value = placeholder;
        }
        Self::Valid(frame)
    }
}

impl PartialOrd for FrameShape {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        use FrameShape::{Conflict, Valid};
        match (self, other) {
            (Conflict, Conflict) => Some(Ordering::Equal),
            (Conflict, Valid(_)) => Some(Ordering::Greater),
            (Valid(_), Conflict) => Some(Ordering::Less),
            (Valid(lhs), Valid(rhs)) if lhs.has_compatible_layout(rhs) => {
                match (
                    lhs.locals.shape_leq(&rhs.locals),
                    rhs.locals.shape_leq(&lhs.locals),
                ) {
                    (true, true) => Some(Ordering::Equal),
                    (true, false) => Some(Ordering::Less),
                    (false, true) => Some(Ordering::Greater),
                    (false, false) => None,
                }
            }
            (Valid(_), Valid(_)) => None,
        }
    }
}

impl JoinSemiLattice for FrameShape {
    fn join_assign(&mut self, other: Self) -> bool {
        use FrameShape::{Conflict, Valid};
        match (&mut *self, other) {
            (Conflict, _) => false,
            (Valid(lhs), Valid(rhs)) if lhs.has_compatible_layout(&rhs) => {
                if rhs.locals.shape_leq(&lhs.locals) {
                    return false;
                }
                lhs.locals.join_shape(&rhs.locals);
                true
            }
            (Valid(_), _) => {
                *self = Conflict;
                true
            }
        }
    }
}
