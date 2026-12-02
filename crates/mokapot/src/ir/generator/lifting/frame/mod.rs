//! JVM frame representation used while analyzing structural blocks.

mod error;
mod local_variables;
mod operand_stack;
mod shape;

#[cfg(test)]
mod tests;

pub(crate) use error::FrameError;
use local_variables::LocalVariables;
use operand_stack::OperandStack;
pub(super) use operand_stack::StackOperation;
pub(super) use shape::FrameShape;

use crate::{
    intrinsics::see_jvm_spec,
    ir::ValueId,
    types::{field_type::ValueCategory, method_descriptor::MethodDescriptor},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(test, derive(proptest_derive::Arbitrary))]
struct FrameValue {
    value: ValueId,
    category: ValueCategory,
}

#[doc = see_jvm_spec!(2, 6)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Frame {
    pub locals: LocalVariables,
    pub stack: OperandStack,
}

impl Frame {
    pub(super) fn has_compatible_layout(&self, other: &Self) -> bool {
        self.locals.has_same_shape(&other.locals) && self.stack.has_same_shape(&other.stack)
    }

    pub(super) fn handler_exception(&self) -> Result<&ValueId, FrameError> {
        self.stack.single_value(ValueCategory::Category1)
    }

    pub(super) fn for_method_entry(
        descriptor: &MethodDescriptor,
        max_locals: u16,
        max_operand_stack: u16,
        this_value: Option<ValueId>,
        parameters: &[ValueId],
    ) -> Result<Self, FrameError> {
        let locals =
            LocalVariables::for_method_entry(descriptor, max_locals, this_value, parameters)?;
        let stack = OperandStack::with_max_slots(max_operand_stack);
        Ok(Self { locals, stack })
    }

    pub(super) fn exception_handler_frame(&self, caught: ValueId) -> Result<Self, FrameError> {
        let locals = self.locals.clone();
        let stack = OperandStack::with_max_slots(self.stack.max_slots());
        let mut frame = Self { locals, stack };
        frame.stack.push(caught, ValueCategory::Category1)?;
        Ok(frame)
    }
}
