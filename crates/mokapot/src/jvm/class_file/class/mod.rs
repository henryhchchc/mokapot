//! Class-file parsing and model conversion.

use crate::jvm::{annotation::AnnotationsData, class::record_component::RecordComponentData};

use crate::jvm::class_file::attribute::extract_attributes;

pub(super) mod raw;

use crate::jvm::class_file::flags::parse_flags;

mod decode;

use super::{
    ParseError, ResolutionContext, attribute::AttributeInfo, constant_pool::RawConstantPool,
    resolve::Resolve,
};
use crate::{
    intrinsics::{ExactSizeIteratorExt, see_jvm_spec},
    jvm::{
        Class, ConstantPoolIndex,
        class::{self, Version},
        errors::ParseErrorKind,
    },
};

/// The raw representation of a class file.
#[doc = see_jvm_spec!(4, 1)]
#[derive(Debug)]
pub(crate) struct ClassFile<'a> {
    minor_version: u16,
    major_version: u16,
    constant_pool: RawConstantPool<'a>,
    access_flags: u16,
    this_class: ConstantPoolIndex,
    super_class: Option<ConstantPoolIndex>,
    interfaces: &'a [ConstantPoolIndex],
    fields: Box<[raw::MemberInfo<'a>]>,
    methods: Box<[raw::MemberInfo<'a>]>,
    attributes: Box<[&'a AttributeInfo]>,
}

const JAVA_CLASS_MAGIC: u32 = 0xCAFE_BABE;

const PREVIEW_FEATURES: u16 = u16::MAX;

impl Version {
    pub(super) fn from_versions(major: u16, minor: u16) -> Result<Self, ParseError> {
        if major > Self::LATEST.major() {
            return Err(ParseError::from_kind(ParseErrorKind::UnsupportedVersion {
                major,
                minor,
            }));
        }
        if major >= 56 && !matches!(minor, 0 | PREVIEW_FEATURES) {
            return Err(ParseError::malform("Invalid class version"));
        }
        let preview = minor == PREVIEW_FEATURES;

        match major {
            45 => Ok(Self::Jdk1_1(minor)),
            46 => Ok(Self::Jdk1_2(minor)),
            47 => Ok(Self::Jdk1_3(minor)),
            48 => Ok(Self::Jdk1_4(minor)),
            49 => Ok(Self::Jdk5(minor)),
            50 => Ok(Self::Jdk6(minor)),
            51 => Ok(Self::Jdk7(minor)),
            52 => Ok(Self::Jdk8(minor)),
            53 => Ok(Self::Jdk9(minor)),
            54 => Ok(Self::Jdk10(minor)),
            55 => Ok(Self::Jdk11(minor)),
            56 => Ok(Self::Jdk12(preview)),
            57 => Ok(Self::Jdk13(preview)),
            58 => Ok(Self::Jdk14(preview)),
            59 => Ok(Self::Jdk15(preview)),
            60 => Ok(Self::Jdk16(preview)),
            61 => Ok(Self::Jdk17(preview)),
            62 => Ok(Self::Jdk18(preview)),
            63 => Ok(Self::Jdk19(preview)),
            64 => Ok(Self::Jdk20(preview)),
            65 => Ok(Self::Jdk21(preview)),
            66 => Ok(Self::Jdk22(preview)),
            67 => Ok(Self::Jdk23(preview)),
            68 => Ok(Self::Jdk24(preview)),
            69 => Ok(Self::Jdk25(preview)),
            70 => Ok(Self::Jdk26(preview)),
            71 => Ok(Self::Jdk27(preview)),
            _ => Err(ParseError::malform("Invalid class version")),
        }
    }
}

impl Class {
    /// Parses exactly one class file from the given bytes.
    /// # Errors
    /// Returns a [`ParseError`] for malformed, truncated, or trailing data.
    /// # Example
    /// ```no_run
    /// use mokapot::jvm::Class;
    ///
    /// let bytes = std::fs::read("path/to/class/file").unwrap();
    /// let class = Class::from_bytes(&bytes).unwrap();
    /// ```
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ParseError> {
        Self::from_raw(ClassFile::parse_complete(bytes)?)
    }
}

impl Class {
    pub(crate) fn from_raw(raw: ClassFile<'_>) -> Result<Self, ParseError> {
        let ClassFile {
            minor_version,
            major_version,
            constant_pool,
            access_flags,
            this_class,
            super_class,
            interfaces,
            fields,
            methods,
            attributes,
        } = raw;
        let version = Version::from_versions(major_version, minor_version)?;
        let access_flags =
            parse_flags::<class::AccessFlags>(access_flags, "Invalid class access flags")?;
        let constant_pool = super::constant_pool::resolve(constant_pool)?;
        let class_id = constant_pool.class_id(this_class)?;
        let class_name = constant_pool.class_name(class_id);
        let super_class = match super_class {
            None if class_name.as_java_str() == "java/lang/Object" => None,
            None if access_flags.contains(class::AccessFlags::MODULE) => None,
            None => Err(ParseError::malform(
                "Class must have a super type except for java/lang/Object or a module",
            ))?,
            Some(index) => Some(constant_pool.class_id(index)?),
        };

        let mut ctx = ResolutionContext {
            constant_pool,
            class_version: version,
        };

        let attributes = attributes.into_iter().map(|it| it.resolve(&mut ctx));

        extract_attributes! {
            for attributes in "class_file" {
                let source_file: SourceFile,
                let inner_classes: InnerClasses as unwrap_or_default,
                let enclosing_method: EnclosingMethod,
                let source_debug_extension: SourceDebugExtension,
                let bootstrap_methods: BootstrapMethods as unwrap_or_default,
                let runtime_visible_annotations: RuntimeVisibleAnnotations as unwrap_or_default,
                let runtime_invisible_annotations: RuntimeInvisibleAnnotations as unwrap_or_default,
                let runtime_visible_type_annotations: RuntimeVisibleTypeAnnotations as unwrap_or_default,
                let runtime_invisible_type_annotations: RuntimeInvisibleTypeAnnotations as unwrap_or_default,
                let module: Module,
                let module_packages: ModulePackages as unwrap_or_default,
                let module_main_class: ModuleMainClass,
                let nest_host: NestHost,
                let nest_members: NestMembers as unwrap_or_default,
                let permitted_subclasses: PermittedSubclasses as unwrap_or_default,
                let signature: Signature,
                let record: Record,
                if let is_synthetic: Synthetic,
                if let is_deprecated: Deprecated,
                else let other_attributes
            }
        };

        Ok(Class {
            version,
            access_flags,
            name: class_id,
            super_class,
            interfaces: interfaces
                .iter()
                .map(|&index| ctx.constant_pool.class_id(index))
                .try_collect_exact()?,
            fields: fields
                .into_iter()
                .map(|it| it.resolve_field(&mut ctx))
                .try_collect_exact()?,
            methods: methods
                .into_iter()
                .map(|it| it.resolve_method(&mut ctx))
                .try_collect_exact()?,
            source_file,
            inner_classes,
            enclosing_method,
            source_debug_extension,
            annotations: AnnotationsData {
                runtime_visible: runtime_visible_annotations,
                runtime_invisible: runtime_invisible_annotations,
            },
            type_annotations: AnnotationsData {
                runtime_visible: runtime_visible_type_annotations,
                runtime_invisible: runtime_invisible_type_annotations,
            },
            bootstrap_methods,
            module,
            module_packages,
            module_main_class,
            nest_host,
            nest_members,
            permitted_subclasses,
            is_synthetic,
            is_deprecated,
            signature,
            record,
            other_attributes,
            constant_pool: ctx.constant_pool.finish(),
        })
    }
}

impl Resolve for raw::RecordComponentInfo<'_> {
    type Output = RecordComponentData;

    fn resolve(self, ctx: &mut ResolutionContext) -> Result<Self::Output, ParseError> {
        let raw::RecordComponentInfo {
            name,
            descriptor,
            attributes,
        } = self;
        let name = ctx.constant_pool.utf8_id(name)?;
        let component_type = ctx
            .constant_pool
            .intern_field_type(descriptor)
            .map_err(|error| error.add_context("Invalid component type descriptor"))?;
        let attributes = attributes.into_iter().map(|it| it.resolve(ctx));

        extract_attributes! {
            for attributes in "record_component" {
                let signature: Signature,
                let runtime_visible_annotations
                    : RuntimeVisibleAnnotations as unwrap_or_default,
                let runtime_invisible_annotations
                    : RuntimeInvisibleAnnotations as unwrap_or_default,
                let runtime_visible_type_annotations
                    : RuntimeVisibleTypeAnnotations as unwrap_or_default,
                let runtime_invisible_type_annotations
                    : RuntimeInvisibleTypeAnnotations as unwrap_or_default,
                else let other_attributes
            }
        }

        Ok(RecordComponentData {
            name,
            component_type,
            signature,
            annotations: AnnotationsData {
                runtime_visible: runtime_visible_annotations,
                runtime_invisible: runtime_invisible_annotations,
            },
            type_annotations: AnnotationsData {
                runtime_visible: runtime_visible_type_annotations,
                runtime_invisible: runtime_invisible_type_annotations,
            },
            other_attributes,
        })
    }
}
