use std::collections::HashMap;

use super::{Frame, FrameError};
use crate::{
    ir::{BlockId, IdAllocator, NumericalId, ValueId, generator::control_flow::Cfg},
    jvm::method,
};

/// Supplies operands to the shared interpreter in each pass.
pub(super) enum ValueIds<'context> {
    Shape,
    Ssa(&'context mut ValueContext),
}

impl ValueIds<'_> {
    /// The single placeholder carried by all occupied frame-shape slots.
    pub(super) fn shape_value() -> ValueId {
        ValueId::from_raw(0)
    }

    pub(super) const fn emits_ssa(&self) -> bool {
        matches!(self, Self::Ssa(_))
    }

    pub(super) fn definition(&mut self) -> ValueId {
        match self {
            Self::Shape => Self::shape_value(),
            Self::Ssa(values) => values.fresh(),
        }
    }

    pub(super) fn caught_exception(&mut self, block: BlockId) -> ValueId {
        match self {
            Self::Shape => Self::shape_value(),
            Self::Ssa(values) => values.caught_exception(block),
        }
    }
}

pub(super) struct ValueContext {
    caught_exceptions: HashMap<BlockId, ValueId>,
    value_id_allocator: IdAllocator<ValueId>,
    receiver_value: Option<ValueId>,
    parameter_values: Vec<ValueId>,
}

impl ValueContext {
    pub(super) fn for_cfg(cfg: &Cfg<'_>) -> Result<(Self, Frame), FrameError> {
        let method = cfg.method();
        let body = cfg.body();

        let mut value_id_allocator = IdAllocator::default();
        let receiver_value = (!method.access_flags().contains(method::AccessFlags::STATIC))
            .then(|| value_id_allocator.new_id());
        let parameter_values = Vec::from_fn(method.descriptor().parameters_types.len(), |_| {
            value_id_allocator.new_id()
        });
        let initial_frame = Frame::for_method_entry(
            method.descriptor(),
            body.max_locals(),
            body.max_stack(),
            receiver_value,
            &parameter_values,
        )?;
        let values = Self {
            caught_exceptions: HashMap::new(),
            value_id_allocator,
            receiver_value,
            parameter_values,
        };
        Ok((values, initial_frame))
    }

    pub(super) fn fresh(&mut self) -> ValueId {
        self.value_id_allocator.new_id()
    }

    /// Returns the single value identity associated with a handler entry.
    pub(super) fn caught_exception(&mut self, handler: BlockId) -> ValueId {
        *self
            .caught_exceptions
            .entry(handler)
            .or_insert_with(|| self.value_id_allocator.new_id())
    }

    pub(super) fn into_method_values(self) -> (Option<ValueId>, Vec<ValueId>) {
        (self.receiver_value, self.parameter_values)
    }
}
