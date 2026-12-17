//! JVM compile-time constant values.

use std::{cmp::Ordering, hash::Hash};

use derive_more::Display;

use super::{
    JavaStr, JavaString,
    class::{MethodHandle, MethodHndl},
};
use crate::{
    intrinsics::see_jvm_spec,
    types::{
        Descriptor, field_type::FieldType, method_descriptor::MethodDescriptor,
        reference_type::ReferenceType,
    },
};

/// Denotes a compile-time constant value.
///
#[doc = see_jvm_spec!(4, 4)]
#[derive(Debug, Clone, Display)]
pub enum ConstantValue {
    /// The `null` value.
    #[display("null")]
    Null,
    /// A primitive integer value (i.e., `int`).
    #[display("int({_0})")]
    Integer(i32),
    /// A primitive floating point value (i.e., `float`).
    #[display("float({_0})")]
    Float(f32),
    /// A primitive long value (i.e., `long`).
    #[display("long({_0})")]
    Long(i64),
    /// A primitive double value (i.e., `double`).
    #[display("double({_0})")]
    Double(f64),
    /// A string literal.
    #[display("{_0:?}")]
    String(JavaString),
    /// A class literal.
    #[display("{_0}.class")]
    Class(ReferenceType),
    /// A method handle.
    #[display("MethodHandle({_0})")]
    Handle(MethodHandle),
    /// A method type.
    #[display("MethodType({})", _0.descriptor())]
    MethodType(MethodDescriptor),
    /// A dynamic constant.
    #[display("Dynamic({bootstrap_method_index}, {name}, {field_type})")]
    Dynamic {
        /// The index into [`Class::bootstrap_methods`](super::Class::bootstrap_methods).
        bootstrap_method_index: u16,
        /// The name of the constant.
        name: JavaString,
        /// The type of the constant.
        field_type: FieldType,
    },
}

/// A borrowed compile-time constant value.
#[doc = see_jvm_spec!(4, 4)]
#[derive(Debug, Clone, Copy, Display)]
pub enum ConstantVal<'pool> {
    /// The `null` value.
    #[display("null")]
    Null,
    /// A primitive integer value.
    #[display("int({_0})")]
    Integer(i32),
    /// A primitive floating point value.
    #[display("float({_0})")]
    Float(f32),
    /// A primitive long value.
    #[display("long({_0})")]
    Long(i64),
    /// A primitive double value.
    #[display("double({_0})")]
    Double(f64),
    /// A string literal.
    #[display("{_0:?}")]
    String(&'pool JavaStr),
    /// A class literal.
    #[display("{_0}.class")]
    Class(&'pool ReferenceType),
    /// A method handle.
    #[display("MethodHandle({_0})")]
    Handle(MethodHndl<'pool>),
    /// A method type.
    #[display("MethodType({})", _0.descriptor())]
    MethodType(&'pool MethodDescriptor),
    /// A dynamic constant.
    #[display("Dynamic({bootstrap_method_index}, {name}, {field_type})")]
    Dynamic {
        /// The index into [`Class::bootstrap_methods`](super::Class::bootstrap_methods).
        bootstrap_method_index: u16,
        /// The name of the constant.
        name: &'pool JavaStr,
        /// The type of the constant.
        field_type: &'pool FieldType,
    },
}

impl ConstantVal<'_> {
    /// Converts this borrowed constant value into an owned value.
    #[must_use]
    pub fn into_owned(self) -> ConstantValue {
        match self {
            ConstantVal::Null => ConstantValue::Null,
            ConstantVal::Integer(value) => ConstantValue::Integer(value),
            ConstantVal::Float(value) => ConstantValue::Float(value),
            ConstantVal::Long(value) => ConstantValue::Long(value),
            ConstantVal::Double(value) => ConstantValue::Double(value),
            ConstantVal::String(value) => ConstantValue::String(value.to_owned()),
            ConstantVal::Class(value) => ConstantValue::Class(value.clone()),
            ConstantVal::Handle(value) => ConstantValue::Handle(value.into_owned()),
            ConstantVal::MethodType(value) => ConstantValue::MethodType(value.clone()),
            ConstantVal::Dynamic {
                bootstrap_method_index,
                name,
                field_type,
            } => ConstantValue::Dynamic {
                bootstrap_method_index,
                name: name.to_owned(),
                field_type: field_type.clone(),
            },
        }
    }
}

impl ConstantValue {
    /// Borrows this constant value.
    #[must_use]
    pub const fn as_borrowed(&self) -> ConstantVal<'_> {
        match self {
            Self::Null => ConstantVal::Null,
            Self::Integer(value) => ConstantVal::Integer(*value),
            Self::Float(value) => ConstantVal::Float(*value),
            Self::Long(value) => ConstantVal::Long(*value),
            Self::Double(value) => ConstantVal::Double(*value),
            Self::String(value) => ConstantVal::String(value.as_java_str()),
            Self::Class(value) => ConstantVal::Class(value),
            Self::Handle(value) => ConstantVal::Handle(value.as_borrowed()),
            Self::MethodType(value) => ConstantVal::MethodType(value),
            Self::Dynamic {
                bootstrap_method_index,
                name,
                field_type,
            } => ConstantVal::Dynamic {
                bootstrap_method_index: *bootstrap_method_index,
                name: name.as_java_str(),
                field_type,
            },
        }
    }
}

impl PartialEq for ConstantValue {
    fn eq(&self, other: &Self) -> bool {
        self.as_borrowed() == other.as_borrowed()
    }
}

impl Eq for ConstantValue {}

impl PartialOrd for ConstantValue {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.as_borrowed().partial_cmp(&other.as_borrowed())
    }
}

impl Hash for ConstantValue {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.as_borrowed().hash(state);
    }
}

impl PartialEq<Self> for ConstantVal<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Null, Self::Null) => true,
            (Self::Integer(lhs), Self::Integer(rhs)) => lhs == rhs,
            (Self::Float(lhs), Self::Float(rhs)) if lhs.is_nan() && rhs.is_nan() => true,
            (Self::Float(lhs), Self::Float(rhs)) => lhs.to_bits() == rhs.to_bits(),
            (Self::Long(lhs), Self::Long(rhs)) => lhs == rhs,
            (Self::Double(lhs), Self::Double(rhs)) if lhs.is_nan() && rhs.is_nan() => true,
            (Self::Double(lhs), Self::Double(rhs)) => lhs.to_bits() == rhs.to_bits(),
            (Self::String(lhs), Self::String(rhs)) => lhs == rhs,
            (Self::Class(lhs), Self::Class(rhs)) => lhs == rhs,
            (Self::Handle(lhs), Self::Handle(rhs)) => lhs == rhs,
            (Self::MethodType(lhs), Self::MethodType(rhs)) => lhs == rhs,
            (lhs @ Self::Dynamic { .. }, rhs @ Self::Dynamic { .. }) => {
                lhs.dynamic_parts() == rhs.dynamic_parts()
            }
            _ => false,
        }
    }
}

impl PartialOrd for ConstantVal<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match (self, other) {
            (Self::Null, Self::Null) => Some(Ordering::Equal),
            (Self::Integer(lhs), Self::Integer(rhs)) => lhs.partial_cmp(rhs),
            (Self::Long(lhs), Self::Long(rhs)) => lhs.partial_cmp(rhs),
            (Self::Float(lhs), Self::Float(rhs)) => match (lhs.is_nan(), rhs.is_nan()) {
                (true, true) => Some(Ordering::Equal),
                (false, false) => Some(lhs.total_cmp(rhs)),
                _ => None,
            },
            (Self::Double(lhs), Self::Double(rhs)) => match (lhs.is_nan(), rhs.is_nan()) {
                (true, true) => Some(Ordering::Equal),
                (false, false) => Some(lhs.total_cmp(rhs)),
                _ => None,
            },
            (Self::String(lhs), Self::String(rhs)) => lhs.partial_cmp(rhs),
            (Self::Class(lhs), Self::Class(rhs)) if lhs == rhs => Some(Ordering::Equal),
            (Self::Handle(lhs), Self::Handle(rhs)) if lhs == rhs => Some(Ordering::Equal),
            (Self::MethodType(lhs), Self::MethodType(rhs)) if lhs == rhs => Some(Ordering::Equal),
            (lhs @ Self::Dynamic { .. }, rhs @ Self::Dynamic { .. })
                if lhs.dynamic_parts() == rhs.dynamic_parts() =>
            {
                Some(Ordering::Equal)
            }
            _ => None,
        }
    }
}

impl Eq for ConstantVal<'_> {}

impl<'pool> ConstantVal<'pool> {
    const fn dynamic_parts(&self) -> Option<(u16, &'pool JavaStr, &'pool FieldType)> {
        match *self {
            Self::Dynamic {
                bootstrap_method_index,
                name,
                field_type,
            } => Some((bootstrap_method_index, name, field_type)),
            _ => None,
        }
    }
}

impl Hash for ConstantVal<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        core::mem::discriminant(self).hash(state);
        match self {
            Self::Integer(v) => v.hash(state),
            Self::Long(v) => v.hash(state),
            Self::Float(v) if !v.is_nan() => {
                v.to_bits().hash(state);
            }
            Self::Double(v) if !v.is_nan() => {
                v.to_bits().hash(state);
            }
            Self::Null | Self::Float(_) | Self::Double(_) => {}
            Self::String(v) => v.hash(state),
            Self::Class(v) => v.hash(state),
            Self::Handle(v) => v.hash(state),
            Self::MethodType(v) => v.hash(state),
            Self::Dynamic { .. } => self.dynamic_parts().hash(state),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cmp::Ordering,
        collections::hash_map::DefaultHasher,
        hash::{Hash, Hasher},
    };

    use super::{ConstantVal, FieldType, JavaString};

    #[test]
    fn floating_point_identity() {
        let floats = [
            f32::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            1.0,
            f32::INFINITY,
            f32::NAN,
            f32::from_bits(0x7f80_0001),
            f32::from_bits(0xffc0_0042),
        ]
        .map(ConstantVal::Float);
        let doubles = [
            f64::NEG_INFINITY,
            -1.0,
            -0.0,
            0.0,
            1.0,
            f64::INFINITY,
            f64::NAN,
            f64::from_bits(0x7ff0_0000_0000_0001),
            f64::from_bits(0xfff8_0000_0000_0042),
        ]
        .map(ConstantVal::Double);

        check_identity(&floats);
        check_identity(&doubles);
        check_identity(&floats.map(ConstantVal::into_owned));
        check_identity(&doubles.map(ConstantVal::into_owned));
    }

    #[test]
    fn partial_order_agrees_with_equality() {
        let name: JavaString = "value".to_owned().into();
        let ty: FieldType = "I".parse().unwrap();
        let class = "Ljava/lang/Object;".parse().unwrap();
        let descriptor = "()V".parse().unwrap();
        let views = [
            ConstantVal::Float(-0.0),
            ConstantVal::Float(0.0),
            ConstantVal::Float(f32::NAN),
            ConstantVal::Double(-0.0),
            ConstantVal::Double(0.0),
            ConstantVal::Double(f64::NAN),
            ConstantVal::Class(&class),
            ConstantVal::MethodType(&descriptor),
            ConstantVal::Dynamic {
                bootstrap_method_index: 1,
                name: name.as_java_str(),
                field_type: &ty,
            },
            ConstantVal::Dynamic {
                bootstrap_method_index: 2,
                name: name.as_java_str(),
                field_type: &ty,
            },
        ];

        check_partial_order(&views);
        check_partial_order(&views.map(ConstantVal::into_owned));
        assert_eq!(views[0].partial_cmp(&views[1]), Some(Ordering::Less));
        assert_eq!(views[3].partial_cmp(&views[4]), Some(Ordering::Less));
        assert_eq!(views[0].partial_cmp(&views[2]), None);
        assert_eq!(views[0].partial_cmp(&views[3]), None);
        assert_eq!(views[8].partial_cmp(&views[9]), None);
    }

    fn check_partial_order(values: &[impl PartialOrd]) {
        for lhs in values {
            for rhs in values {
                assert_eq!(lhs == rhs, lhs.partial_cmp(rhs) == Some(Ordering::Equal));
                assert_eq!(
                    lhs.partial_cmp(rhs),
                    rhs.partial_cmp(lhs).map(Ordering::reverse)
                );
            }
        }
    }

    fn check_identity(values: &[impl Eq + Hash]) {
        for (i, lhs) in values.iter().enumerate() {
            for (j, rhs) in values.iter().enumerate() {
                assert_eq!(lhs == rhs, i.min(6) == j.min(6));
                if lhs == rhs {
                    let mut lhs_hash = DefaultHasher::new();
                    let mut rhs_hash = DefaultHasher::new();
                    lhs.hash(&mut lhs_hash);
                    rhs.hash(&mut rhs_hash);
                    assert_eq!(lhs_hash.finish(), rhs_hash.finish());
                }
            }
        }
    }
}
