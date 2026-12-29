//! Class, interface, and array types.
#![doc = see_jvm_spec!(4, 4, 1)]
//!
//! # Examples
//!
//! ```
//! use mokapot::types::reference_type::ReferenceType;
//!
//! let class: ReferenceType = "java/lang/String".parse().unwrap();
//! assert_eq!(class.jls_name(), "java.lang.String");
//!
//! let array: ReferenceType = "[I".parse().unwrap();
//! assert_eq!(array.jls_name(), "int[]");
//!
//! assert_eq!("Ljava/lang/String;".parse::<ReferenceType>().unwrap(), class);
//! ```

use std::{fmt, num::NonZeroU8, str::FromStr};

use derive_more::{Display, From};

use crate::{
    intrinsics::see_jvm_spec,
    jvm::{JavaStr, JavaString},
    types::class_name::ClassName,
    types::{
        Descriptor,
        field_type::{FieldType, PrimitiveType},
        method_descriptor::InvalidDescriptor,
    },
};

/// The non-array element at the innermost dimension of an array.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Display, From)]
pub enum ArrayComponent {
    /// A primitive element.
    Primitive(PrimitiveType),
    /// A class or interface element.
    Class(ClassName),
}

/// A JVM array with between 1 and 255 dimensions.
#[doc = see_jvm_spec!(4, 3, 2)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ArrayType {
    /// The element after removing every array dimension.
    pub component: ArrayComponent,
    /// The total number of dimensions.
    pub dimensions: NonZeroU8,
}

impl fmt::Display for ArrayType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.component.fmt(f)?;
        for _ in 0..self.dimensions.get() {
            f.write_str("[]")?;
        }
        Ok(())
    }
}

/// A class, interface, or array type.
#[doc = see_jvm_spec!(4, 4, 1)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, Display, From)]
pub enum ReferenceType {
    /// A class or interface type (e.g., `java/lang/String`).
    Class(ClassName),
    /// An array of the given component type.
    Array(ArrayType),
}

impl ReferenceType {
    /// Returns a JLS-style name, such as `java.lang.String[]` or `java.util.Map$Entry`.
    #[must_use]
    pub fn jls_name(&self) -> JavaString {
        match self {
            Self::Class(class_name) => class_name.jls_name(),
            Self::Array(array) => {
                let mut name = match &array.component {
                    ArrayComponent::Primitive(primitive) => JavaString::from(primitive.to_string()),
                    ArrayComponent::Class(class) => class.jls_name(),
                };
                for _ in 0..array.dimensions.get() {
                    name.push_str("[]");
                }
                name
            }
        }
    }
}

impl Descriptor for ReferenceType {
    fn descriptor(&self) -> JavaString {
        let mut bytes = Vec::new();
        self.push_descriptor(&mut bytes);
        JavaString::from_cesu8(bytes).expect("reference descriptors contain valid modified UTF-8")
    }
}

impl ReferenceType {
    pub(super) fn push_descriptor(&self, bytes: &mut Vec<u8>) {
        let class = match self {
            Self::Class(class) => class,
            Self::Array(array) => {
                bytes.extend(std::iter::repeat_n(
                    b'[',
                    usize::from(array.dimensions.get()),
                ));
                match &array.component {
                    ArrayComponent::Primitive(primitive) => {
                        bytes.push(primitive.descriptor() as u8);
                        return;
                    }
                    ArrayComponent::Class(class) => class,
                }
            }
        };
        bytes.push(b'L');
        bytes.extend_from_slice(class.as_java_str().as_bytes());
        bytes.push(b';');
    }
}

impl FromStr for ReferenceType {
    type Err = InvalidDescriptor;

    /// Parses an internal class name or a class or array descriptor.
    ///
    /// Accepts `java/lang/String`, `Ljava/lang/String;`, and `[I`.
    #[doc = see_jvm_spec!(4, 4, 1)]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let name = JavaStr::from_str(s);
        Self::try_from(name.as_ref())
    }
}

impl TryFrom<&JavaStr> for ReferenceType {
    type Error = InvalidDescriptor;

    /// Parses an internal class name or a class or array descriptor.
    ///
    /// Accepts `java/lang/String`, `Ljava/lang/String;`, and `[I`.
    #[doc = see_jvm_spec!(4, 4, 1)]
    fn try_from(s: &JavaStr) -> Result<Self, Self::Error> {
        match s.as_bytes() {
            // Some class files use object descriptors in place of internal names.
            [b'[', ..] | [b'L', .., b';'] => {
                Self::try_from(FieldType::try_from(s)?).map_err(|_| InvalidDescriptor)
            }
            _ => ClassName::try_from(s)
                .map(Self::Class)
                .map_err(|_| InvalidDescriptor),
        }
    }
}

impl TryFrom<FieldType> for ReferenceType {
    type Error = FieldType;

    fn try_from(ft: FieldType) -> Result<Self, Self::Error> {
        match ft {
            FieldType::Reference(reference) => Ok(reference),
            primitive @ FieldType::Primitive(_) => Err(primitive),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_class_and_array_reference_forms() {
        let class: ReferenceType = "java/lang/String".parse().unwrap();
        assert!(matches!(class, ReferenceType::Class(_)));
        assert_eq!(class.descriptor(), "Ljava/lang/String;");

        let descriptor_class: ReferenceType = "Ljava/lang/String;".parse().unwrap();
        assert_eq!(descriptor_class, class);

        let array: ReferenceType = "[I".parse().unwrap();
        assert!(matches!(array, ReferenceType::Array(_)));
        assert_eq!(array.jls_name(), "int[]");
        assert_eq!(array.to_string(), "int[]");

        // A single letter is a class name here, even if it is a primitive descriptor.
        let single_letter: ReferenceType = "I".parse().unwrap();
        assert_eq!(
            single_letter,
            ReferenceType::Class(ClassName::new("I".to_owned()).unwrap())
        );
    }

    #[test]
    fn parses_modified_utf8_class_names_and_arrays() {
        for (bytes, expected) in [
            (
                &[b'p', b'/', 0xed, 0xa0, 0x80][..],
                &[b'L', b'p', b'/', 0xed, 0xa0, 0x80, b';'][..],
            ),
            (
                &[b'[', b'L', b'p', b'/', 0xed, 0xa0, 0x80, b';'][..],
                &[b'[', b'L', b'p', b'/', 0xed, 0xa0, 0x80, b';'][..],
            ),
        ] {
            let encoded = JavaStr::from_cesu8(bytes).unwrap();
            let reference = ReferenceType::try_from(encoded).unwrap();
            assert_eq!(reference.descriptor().as_java_str().as_bytes(), expected);
        }
    }
}
