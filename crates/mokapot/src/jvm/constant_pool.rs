use std::{fmt, num::NonZeroU16, ops::Range};

use zerocopy::{
    FromBytes, Immutable, KnownLayout, TryFromBytes, Unaligned, byteorder::big_endian::U16,
};

pub(crate) mod storage;

use crate::{
    jvm::{
        ConstantVal, JavaStr,
        class::{MethodHandleData, MethodHndl},
        constant_pool::storage::{PoolStorage, Slot},
        errors::{ParseError, ParseErrorKind},
        references::{FieldRef, FieldRefData, MethodRef, MethodRefData},
    },
    types::{
        class_name::ClassName,
        field_type::FieldType,
        method_descriptor::{MethodDescriptor, ReturnType},
        module_name::ModuleName,
        package_name::PackageName,
        reference_type::ReferenceType,
    },
};

/// A nonzero JVM constant-pool index stored as two unaligned, big-endian bytes.
/// The pool checks the referenced entry on lookup.
#[derive(Clone, Copy, PartialEq, Eq, TryFromBytes, KnownLayout, Immutable, Unaligned)]
#[repr(C, packed)]
pub struct ConstantPoolIndex(NonZeroU16);

impl ConstantPoolIndex {
    /// Creates an index, returning `None` for zero.
    #[must_use]
    pub fn new(index: u16) -> Option<Self> {
        NonZeroU16::new(index.to_be()).map(Self)
    }

    /// Returns the numeric index in native byte order.
    #[must_use]
    pub const fn get(self) -> u16 {
        u16::from_be(self.0.get())
    }
}

impl fmt::Debug for ConstantPoolIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ConstantPoolIndex")
            .field(&self.get())
            .finish()
    }
}

impl TryFrom<u16> for ConstantPoolIndex {
    type Error = ParseError;

    fn try_from(index: u16) -> Result<Self, Self::Error> {
        Self::new(index).ok_or_else(|| ParseError::invalid_constant_pool_index(index))
    }
}

/// A two-byte constant-pool reference whose zero value encodes absence.
#[derive(Debug, Clone, Copy, FromBytes, KnownLayout, Immutable, Unaligned)]
#[repr(transparent)]
pub struct OptionalConstantPoolIndex(U16);

impl OptionalConstantPoolIndex {
    /// Returns the referenced index, or `None` for zero.
    #[must_use]
    pub fn get(self) -> Option<ConstantPoolIndex> {
        ConstantPoolIndex::new(self.0.get())
    }
}

#[cfg(test)]
impl From<u16> for OptionalConstantPoolIndex {
    fn from(index: u16) -> Self {
        Self(U16::new(index))
    }
}

/// An immutable constant pool whose entries have been resolved to typed values.
#[derive(Clone, PartialEq)]
pub(crate) struct ConstantPool {
    inner: PoolStorage<Entry>,
    utf8_bytes: Vec<u8>,
    method_descriptors: Vec<MethodDescriptor>,
    field_types: Vec<FieldType>,
    return_types: Vec<ReturnType>,
}

impl fmt::Debug for ConstantPool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConstantPool")
            .field("inner", &self.inner)
            .field("utf8_bytes_len", &self.utf8_bytes.len())
            .field("method_descriptors", &self.method_descriptors)
            .field("field_types", &self.field_types)
            .field("return_types", &self.return_types)
            .finish()
    }
}

macro_rules! define_pool_ids {
    ($($name:ident($inner:ty)),+ $(,)?) => {
        $(
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub(crate) struct $name($inner);
        )+
    };
}

define_pool_ids! {
    Utf8Id(ConstantPoolIndex),
    MethodDescriptorId(u16),
    ClassId(ConstantPoolIndex),
    ReferenceTypeId(ConstantPoolIndex),
    PackageId(ConstantPoolIndex),
    ModuleId(ConstantPoolIndex),
    MethodHandleId(ConstantPoolIndex),
    MethodNameAndTypeId(ConstantPoolIndex),
    FieldNameAndTypeId(ConstantPoolIndex),
    FieldTypeId(u16),
    ReturnTypeId(u16),
    ConstantValueId(ConstantPoolIndex),
    FieldRefId(ConstantPoolIndex),
    MethodRefId(ConstantPoolIndex),
    InvokeDynamicId(ConstantPoolIndex),
}

/// A resolved constant-pool entry.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Entry {
    /// A string in JVM modified UTF-8 encoding.
    Utf8(Range<usize>),
    /// An integer.
    Integer(i32),
    /// A float.
    Float(f32),
    /// A long.
    Long(i64),
    /// A double.
    Double(f64),
    /// A class, interface, or array type.
    Class {
        /// The parsed class, interface, or array type.
        reference_type: ReferenceType,
        /// Whether the source name is a binary name accepted in class-name contexts.
        is_binary_name: bool,
    },
    /// A string literal.
    String(Utf8Id),
    /// A field reference.
    FieldRef(FieldRefData),
    /// A method reference.
    MethodRef(MethodRefData),
    /// An interface method reference.
    InterfaceMethodRef(MethodRefData),
    /// A field or method name and descriptor.
    NameAndType(NameAndType),
    /// A method handle.
    MethodHandle(MethodHandleData),
    /// A method descriptor.
    MethodType(MethodDescriptorId),
    /// A dynamic constant, retaining its bootstrap-table index.
    Dynamic {
        /// Index into the class's bootstrap method table.
        bootstrap_method_attr_index: u16,
        name_and_type: FieldNameAndTypeId,
    },
    /// A dynamic call site, retaining its bootstrap-table index.
    InvokeDynamic {
        /// Index into the class's bootstrap method table.
        bootstrap_method_attr_index: u16,
        name_and_type: MethodNameAndTypeId,
    },
    /// A module reference.
    Module(ModuleName),
    /// A package name.
    Package(PackageName),
}

/// A resolved field or method name and descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NameAndType {
    /// A field name and type.
    Field(Utf8Id, FieldTypeId),
    /// A method name and descriptor.
    Method(Utf8Id, MethodDescriptorId),
}

impl Entry {
    fn type_mismatch(&self, index: ConstantPoolIndex, expected: &'static str) -> ParseError {
        ParseError::from_kind(ParseErrorKind::UnexpectedConstantPoolEntry {
            index: index.get(),
            expected,
            actual: self.constant_kind(),
        })
    }

    /// Returns the JVM constant kind.
    #[must_use]
    pub const fn constant_kind(&self) -> &'static str {
        match self {
            Self::Utf8(_) => "CONSTANT_Utf8",
            Self::Integer(_) => "CONSTANT_Integer",
            Self::Float(_) => "CONSTANT_Float",
            Self::Long(_) => "CONSTANT_Long",
            Self::Double(_) => "CONSTANT_Double",
            Self::Class { .. } => "CONSTANT_Class",
            Self::String(_) => "CONSTANT_String",
            Self::FieldRef(_) => "CONSTANT_Fieldref",
            Self::MethodRef(_) => "CONSTANT_Methodref",
            Self::InterfaceMethodRef(_) => "CONSTANT_InterfaceMethodref",
            Self::NameAndType(_) => "CONSTANT_NameAndType",
            Self::MethodHandle(_) => "CONSTANT_MethodHandle",
            Self::MethodType(_) => "CONSTANT_MethodType",
            Self::Dynamic { .. } => "CONSTANT_Dynamic",
            Self::InvokeDynamic { .. } => "CONSTANT_InvokeDynamic",
            Self::Module(_) => "CONSTANT_Module",
            Self::Package(_) => "CONSTANT_Package",
        }
    }
}

impl ConstantPool {
    pub(crate) fn field_ref_id(&self, index: ConstantPoolIndex) -> Result<FieldRefId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::FieldRef(_) => Ok(FieldRefId(index)),
            _ => Err(entry.type_mismatch(index, "Fieldref")),
        }
    }
    pub(crate) fn method_ref_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<MethodRefId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::MethodRef(_) => Ok(MethodRefId(index)),
            _ => Err(entry.type_mismatch(index, "Methodref")),
        }
    }
    pub(crate) fn interface_method_ref_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<MethodRefId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::InterfaceMethodRef(_) => Ok(MethodRefId(index)),
            _ => Err(entry.type_mismatch(index, "InterfaceMethodref")),
        }
    }
    pub(crate) fn method_or_interface_ref_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<MethodRefId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::MethodRef(_) | Entry::InterfaceMethodRef(_) => Ok(MethodRefId(index)),
            _ => Err(entry.type_mismatch(index, "Methodref | InterfaceMethodref")),
        }
    }
    pub(crate) fn invoke_dynamic_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<InvokeDynamicId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::InvokeDynamic { .. } => Ok(InvokeDynamicId(index)),
            _ => Err(entry.type_mismatch(index, "InvokeDynamic")),
        }
    }
    pub(crate) fn field_ref(&self, id: FieldRefId) -> FieldRef<'_> {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::FieldRef(value) => {
                let (name, field_type) = self.field_name_and_type(value.name_and_type);
                FieldRef {
                    owner: self.reference_type(value.owner),
                    name,
                    field_type,
                }
            }
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn method_ref(&self, id: MethodRefId) -> MethodRef<'_> {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::MethodRef(value) | Entry::InterfaceMethodRef(value) => {
                let (name, descriptor) = self.method_name_and_type(value.name_and_type);
                MethodRef {
                    owner: self.reference_type(value.owner),
                    name,
                    descriptor,
                }
            }
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn invoke_dynamic(&self, id: InvokeDynamicId) -> (u16, &JavaStr, &MethodDescriptor) {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::InvokeDynamic {
                bootstrap_method_attr_index,
                name_and_type,
            } => {
                let (name, descriptor) = self.method_name_and_type(*name_and_type);
                (*bootstrap_method_attr_index, name, descriptor)
            }
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn reference_type_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<ReferenceTypeId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::Class { .. } => Ok(ReferenceTypeId(index)),
            _ => Err(entry.type_mismatch(index, "Class")),
        }
    }
    pub(crate) fn reference_type(&self, id: ReferenceTypeId) -> &ReferenceType {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::Class { reference_type, .. } => reference_type,
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn class_reference_type(&self, id: ClassId) -> &ReferenceType {
        self.reference_type(ReferenceTypeId(id.0))
    }
    pub(crate) fn class_id(&self, index: ConstantPoolIndex) -> Result<ClassId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::Class {
                reference_type: ReferenceType::Class(_),
                is_binary_name: true,
            } => Ok(ClassId(index)),
            _ => Err(entry.type_mismatch(index, "ClassName")),
        }
    }
    pub(crate) fn class_name(&self, id: ClassId) -> &ClassName {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::Class {
                reference_type: ReferenceType::Class(value),
                is_binary_name: true,
            } => value,
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn package_id(&self, index: ConstantPoolIndex) -> Result<PackageId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::Package(_) => Ok(PackageId(index)),
            _ => Err(entry.type_mismatch(index, "PackageName")),
        }
    }
    pub(crate) fn package_name(&self, id: PackageId) -> &PackageName {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::Package(value) => value,
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn module_id(&self, index: ConstantPoolIndex) -> Result<ModuleId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::Module(_) => Ok(ModuleId(index)),
            _ => Err(entry.type_mismatch(index, "ModuleName")),
        }
    }
    pub(crate) fn module_name(&self, id: ModuleId) -> &ModuleName {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::Module(value) => value,
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn method_handle_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<MethodHandleId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::MethodHandle(_) => Ok(MethodHandleId(index)),
            _ => Err(entry.type_mismatch(index, "MethodHandle")),
        }
    }
    pub(crate) fn method_handle(&self, id: MethodHandleId) -> MethodHndl<'_> {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::MethodHandle(value) => value.as_borrowed(self),
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn method_name_and_type_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<MethodNameAndTypeId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::NameAndType(NameAndType::Method(..)) => Ok(MethodNameAndTypeId(index)),
            _ => Err(entry.type_mismatch(index, "method name and type")),
        }
    }
    pub(crate) fn method_name_and_type(
        &self,
        id: MethodNameAndTypeId,
    ) -> (&JavaStr, &MethodDescriptor) {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::NameAndType(NameAndType::Method(name, descriptor)) => {
                (self.utf8(*name), self.method_descriptor(*descriptor))
            }
            _ => unreachable!("validated entry kind"),
        }
    }
    pub(crate) fn field_type(&self, id: FieldTypeId) -> &FieldType {
        &self.field_types[usize::from(id.0)]
    }
    pub(crate) fn return_type(&self, id: ReturnTypeId) -> &ReturnType {
        &self.return_types[usize::from(id.0)]
    }
    pub(crate) fn constant_value_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<ConstantValueId, ParseError> {
        self.get_constant_value(index)?;
        Ok(ConstantValueId(index))
    }
    pub(crate) fn constant_value(&self, id: ConstantValueId) -> ConstantVal<'_> {
        self.get_constant_value(id.0)
            .expect("validated constant pool ID")
    }
    pub(crate) fn get_utf8(&self, index: ConstantPoolIndex) -> Result<&JavaStr, ParseError> {
        let range = self.utf8_range(index)?;
        let bytes = &self.utf8_bytes[range.clone()];
        // SAFETY: append_utf8 records the exact bounds of a validated JavaStr.
        Ok(unsafe { JavaStr::from_cesu8_unchecked(bytes) })
    }

    fn utf8_range(&self, index: ConstantPoolIndex) -> Result<&Range<usize>, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::Utf8(range) => Ok(range),
            _ => Err(entry.type_mismatch(index, "Utf8")),
        }
    }

    pub(crate) fn utf8_id(&self, index: ConstantPoolIndex) -> Result<Utf8Id, ParseError> {
        self.utf8_range(index)?;
        Ok(Utf8Id(index))
    }

    pub(crate) fn utf8(&self, id: Utf8Id) -> &JavaStr {
        self.get_utf8(id.0).expect("validated UTF-8 pool ID")
    }

    pub(crate) fn method_descriptor(&self, id: MethodDescriptorId) -> &MethodDescriptor {
        &self.method_descriptors[usize::from(id.0)]
    }

    #[cfg(test)]
    pub(crate) const fn count(&self) -> u16 {
        self.inner.count()
    }

    /// Gets an entry, or `None` for an invalid index or reserved slot.
    #[must_use]
    fn get_entry(&self, index: ConstantPoolIndex) -> Option<&Entry> {
        self.inner.get_entry(index.get())
    }

    fn entry(&self, index: ConstantPoolIndex) -> Result<&Entry, ParseError> {
        self.get_entry(index)
            .ok_or_else(|| ParseError::invalid_constant_pool_index(index.get()))
    }

    pub(crate) fn field_name_and_type_id(
        &self,
        index: ConstantPoolIndex,
    ) -> Result<FieldNameAndTypeId, ParseError> {
        let entry = self.entry(index)?;
        match entry {
            Entry::NameAndType(NameAndType::Field(..)) => Ok(FieldNameAndTypeId(index)),
            _ => Err(entry.type_mismatch(index, "NameAndType with a field descriptor")),
        }
    }

    pub(crate) fn field_name_and_type(&self, id: FieldNameAndTypeId) -> (&JavaStr, &FieldType) {
        match self.get_entry(id.0).expect("validated pool ID") {
            Entry::NameAndType(NameAndType::Field(name, ty)) => {
                (self.utf8(*name), self.field_type(*ty))
            }
            _ => unreachable!("validated entry kind"),
        }
    }

    fn get_constant_value(&self, index: ConstantPoolIndex) -> Result<ConstantVal<'_>, ParseError> {
        let entry = self.entry(index)?;
        Ok(match entry {
            Entry::Integer(value) => ConstantVal::Integer(*value),
            Entry::Float(value) => ConstantVal::Float(*value),
            Entry::Long(value) => ConstantVal::Long(*value),
            Entry::Double(value) => ConstantVal::Double(*value),
            Entry::String(value) => ConstantVal::String(self.utf8(*value)),
            Entry::Class { reference_type, .. } => ConstantVal::Class(reference_type),
            Entry::MethodType(value) => ConstantVal::MethodType(self.method_descriptor(*value)),
            Entry::MethodHandle(value) => ConstantVal::Handle(value.as_borrowed(self)),
            Entry::Dynamic {
                bootstrap_method_attr_index,
                name_and_type,
            } => {
                let (name, ty) = self.field_name_and_type(*name_and_type);
                ConstantVal::Dynamic {
                    bootstrap_method_index: *bootstrap_method_attr_index,
                    name,
                    field_type: ty,
                }
            }
            _ => return Err(entry.type_mismatch(index, "Loadable constant")),
        })
    }

    fn append_utf8(&mut self, value: &JavaStr) -> Range<usize> {
        let start = self.utf8_bytes.len();
        self.utf8_bytes.extend_from_slice(value.as_bytes());
        start..self.utf8_bytes.len()
    }
}

impl ConstantPool {
    pub(crate) fn with_slots(count: u16, utf8_capacity: usize) -> Self {
        Self {
            inner: PoolStorage::with_padding(count),
            utf8_bytes: Vec::with_capacity(utf8_capacity),
            method_descriptors: Vec::new(),
            field_types: Vec::new(),
            return_types: Vec::new(),
        }
    }

    pub(crate) fn insert_utf8_at(&mut self, index: u16, value: &JavaStr) {
        let range = self.append_utf8(value);
        self.inner.as_mut_slice()[usize::from(index)] = Slot::Entry(Entry::Utf8(range));
    }

    pub(crate) fn insert_resolved_at(
        &mut self,
        index: u16,
        value: Entry,
    ) -> Result<(), ParseError> {
        if matches!(value, Entry::Utf8(_)) {
            return Err(ParseError::malform("Use validated UTF-8 insertion"));
        }
        self.inner.as_mut_slice()[usize::from(index)] = Slot::Entry(value);
        Ok(())
    }

    pub(crate) fn push_method_descriptor(
        &mut self,
        value: MethodDescriptor,
    ) -> Result<MethodDescriptorId, ParseError> {
        let index = u16::try_from(self.method_descriptors.len())
            .map_err(|_| ParseError::malform("Too many cached values"))?;
        self.method_descriptors.push(value);
        Ok(MethodDescriptorId(index))
    }
    pub(crate) fn push_field_type(&mut self, value: FieldType) -> Result<FieldTypeId, ParseError> {
        let index = u16::try_from(self.field_types.len())
            .map_err(|_| ParseError::malform("Too many cached values"))?;
        self.field_types.push(value);
        Ok(FieldTypeId(index))
    }
    pub(crate) fn push_return_type(
        &mut self,
        value: ReturnType,
    ) -> Result<ReturnTypeId, ParseError> {
        let index = u16::try_from(self.return_types.len())
            .map_err(|_| ParseError::malform("Too many cached values"))?;
        self.return_types.push(value);
        Ok(ReturnTypeId(index))
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::pool_index;
#[cfg(test)]
mod tests;
