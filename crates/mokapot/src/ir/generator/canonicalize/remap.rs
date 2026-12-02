//! Rewrites the single IR value identity space during canonicalization.

use crate::ir::{
    ControlTransfer, Operation, Terminator, ValueId,
    condition::{BranchGuard, PredicateOperand},
    expression::{
        ArrayOperation, Conversion, Expression, FieldAccess, InvocationKind, LockOperation,
        MathOperation,
    },
};

fn remap_value(value: &mut ValueId, remap: &impl Fn(ValueId) -> ValueId) {
    *value = remap(*value);
}

impl Operation<'_> {
    pub(super) fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        match self {
            Self::Definition(value, expr) => {
                remap_value(value, remap);
                expr.remap_values(remap);
            }
            Self::Effect(expr) => expr.remap_values(remap),
        }
    }
}

impl Terminator<'_> {
    pub(super) fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        match self {
            Self::Throw { value, .. }
            | Self::Return {
                value: Some(value), ..
            } => remap_value(value, remap),
            Self::Goto { .. }
            | Self::Branch { .. }
            | Self::Switch { .. }
            | Self::Return { value: None, .. } => {}
            Self::Try { operation, .. } => operation.remap_values(remap),
        }
    }
}

impl ControlTransfer<'_> {
    pub(super) fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        let Self::Conditional(guard) = self else {
            return;
        };
        let remap_path_value = |value: &mut PredicateOperand<'_>| {
            if let PredicateOperand::Value(value) = value {
                remap_value(value, remap);
            }
        };
        let old = std::mem::replace(guard, BranchGuard::tautology());
        *guard = old
            .into_iter()
            .map(|literal| {
                literal.map(|mut predicate| {
                    predicate.for_each_value_mut(remap_path_value);
                    predicate
                })
            })
            .collect();
    }
}

impl Expression<'_> {
    fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        match self {
            Self::Const(_) | Self::New(_) => {}
            Self::Call { kind, args, .. } => {
                match kind {
                    InvocationKind::Static => {}
                    InvocationKind::Virtual { this }
                    | InvocationKind::Interface { this }
                    | InvocationKind::Special { this } => remap_value(this, remap),
                }
                for value in args {
                    remap_value(value, remap);
                }
            }
            Self::Closure { captures, .. } => {
                for value in captures {
                    remap_value(value, remap);
                }
            }
            Self::Math(operation) => operation.remap_values(remap),
            Self::Field(access) => access.remap_values(remap),
            Self::Array(operation) => operation.remap_values(remap),
            Self::Conversion(operation) => operation.remap_values(remap),
            Self::Synchronization(operation) => match operation {
                LockOperation::Acquire(value) | LockOperation::Release(value) => {
                    remap_value(value, remap);
                }
            },
        }
    }
}

impl MathOperation {
    fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        match self {
            Self::Add(lhs, rhs)
            | Self::Subtract(lhs, rhs)
            | Self::Multiply(lhs, rhs)
            | Self::Divide(lhs, rhs)
            | Self::Remainder(lhs, rhs)
            | Self::ShiftLeft(lhs, rhs)
            | Self::ShiftRight(lhs, rhs)
            | Self::LogicalShiftRight(lhs, rhs)
            | Self::BitwiseAnd(lhs, rhs)
            | Self::BitwiseOr(lhs, rhs)
            | Self::BitwiseXor(lhs, rhs)
            | Self::LongComparison(lhs, rhs)
            | Self::FloatingPointComparison(lhs, rhs, _) => {
                remap_value(lhs, remap);
                remap_value(rhs, remap);
            }
            Self::Negate(value) | Self::Increment(value, _) => {
                remap_value(value, remap);
            }
        }
    }
}

impl FieldAccess<'_> {
    fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        match self {
            Self::ReadStatic { .. } => {}
            Self::WriteStatic { value, .. } => remap_value(value, remap),
            Self::ReadInstance { object_ref, .. } => remap_value(object_ref, remap),
            Self::WriteInstance {
                object_ref, value, ..
            } => {
                remap_value(object_ref, remap);
                remap_value(value, remap);
            }
        }
    }
}

impl ArrayOperation<'_> {
    fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        match self {
            Self::New { length, .. } => remap_value(length, remap),
            Self::Length { array_ref } => remap_value(array_ref, remap),
            Self::NewMultiDim { dimensions, .. } => {
                for value in dimensions {
                    remap_value(value, remap);
                }
            }
            Self::Read { array_ref, index } => {
                remap_value(array_ref, remap);
                remap_value(index, remap);
            }
            Self::Write {
                array_ref,
                index,
                value,
            } => {
                remap_value(array_ref, remap);
                remap_value(index, remap);
                remap_value(value, remap);
            }
        }
    }
}

impl Conversion<'_> {
    fn remap_values(&mut self, remap: &impl Fn(ValueId) -> ValueId) {
        let value = match self {
            Self::Int2Long(value)
            | Self::Int2Float(value)
            | Self::Int2Double(value)
            | Self::Long2Int(value)
            | Self::Long2Float(value)
            | Self::Long2Double(value)
            | Self::Float2Int(value)
            | Self::Float2Long(value)
            | Self::Float2Double(value)
            | Self::Double2Int(value)
            | Self::Double2Long(value)
            | Self::Double2Float(value)
            | Self::Int2Byte(value)
            | Self::Int2Char(value)
            | Self::Int2Short(value)
            | Self::CheckCast(value, _)
            | Self::InstanceOf(value, _) => value,
        };
        remap_value(value, remap);
    }
}

#[cfg(test)]
mod tests {
    use crate::ir::test::prelude::*;

    #[test]
    fn calls_remap_receivers_and_arguments_without_changing_dispatch() {
        let [this, argument] = ids(0);
        let [new_this, new_argument] = ids(10);
        let method = method_ref("accept", "(I)V");
        let virtual_kind = InvocationKind::Virtual { this: new_this };
        let interface_kind = InvocationKind::Interface { this: new_this };
        let special_kind = InvocationKind::Special { this: new_this };
        for (kind, expected_kind) in [
            (InvocationKind::Static, InvocationKind::Static),
            (InvocationKind::Virtual { this }, virtual_kind),
            (InvocationKind::Interface { this }, interface_kind),
            (InvocationKind::Special { this }, special_kind),
        ] {
            let mut operation = effect(call(kind, &method, [argument]));
            let remap = |value| {
                if value == this {
                    new_this
                } else {
                    assert_eq!(value, argument);
                    new_argument
                }
            };
            operation.remap_values(&remap);
            let expected = effect(call(expected_kind, &method, [new_argument]));
            assert_eq!(operation, expected);
        }
    }
}
