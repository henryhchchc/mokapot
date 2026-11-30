//! Local variable types used during attribute parsing.
use super::raw;

use super::super::{ParseError, ResolutionContext, resolve::Resolve};
use crate::jvm::{
    code::{LocalVariableId, ProgramCounter},
    constant_pool::{FieldTypeId, Utf8Id},
    errors::ParsingErrorContext,
};

#[derive(Debug)]
pub(crate) struct LocalVariableDescriptorEntry {
    pub id: LocalVariableId,
    pub name: Utf8Id,
    pub field_type: FieldTypeId,
}

#[derive(Debug)]
pub(crate) struct LocalVariableSignatureEntry {
    pub id: LocalVariableId,
    pub name: Utf8Id,
    pub signature: Utf8Id,
}

impl Resolve for raw::LocalVariableInfo {
    type Output = LocalVariableDescriptorEntry;
    fn resolve(self, ctx: &mut ResolutionContext) -> Result<Self::Output, ParseError> {
        let raw = self;
        let raw::LocalVariableInfo {
            start_pc,
            length,
            name,
            descriptor,
            index,
        } = raw;
        let start_pc = ProgramCounter::from(start_pc);
        let length: u16 = length.into();

        let effective_range = start_pc..(start_pc + length).context("Invalid jump offset")?;
        let name = ctx.constant_pool.utf8_id(name)?;
        let field_type = ctx.constant_pool.intern_field_type(descriptor)?;
        let id = LocalVariableId {
            range: effective_range,
            index: index.into(),
        };
        Ok(LocalVariableDescriptorEntry {
            id,
            name,
            field_type,
        })
    }
}

impl Resolve for raw::LocalVariableTypeInfo {
    type Output = LocalVariableSignatureEntry;
    fn resolve(self, ctx: &mut ResolutionContext) -> Result<Self::Output, ParseError> {
        let raw = self;
        let raw::LocalVariableTypeInfo {
            start_pc,
            length,
            name,
            signature,
            index,
        } = raw;
        let start_pc = ProgramCounter::from(start_pc);
        let length: u16 = length.into();

        let range = start_pc..(start_pc + length).context("Invalid jump offset")?;
        let name = ctx.constant_pool.utf8_id(name)?;
        let signature = ctx.constant_pool.utf8_id(signature)?;
        let id = LocalVariableId {
            range,
            index: index.into(),
        };
        Ok(LocalVariableSignatureEntry {
            id,
            name,
            signature,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jvm::class_file::constant_pool::{RawConstantPool, RawEntry};
    use crate::jvm::code::LocalVariableTableData;
    use crate::jvm::constant_pool::pool_index;
    use crate::jvm::errors::ParseErrorKind;

    #[test]
    fn merging_local_variable_attributes_accepts_equal_names_and_rejects_conflicts() {
        let bytes = &[0xed, 0xa0, 0x80];
        let raw = RawConstantPool::from_entries([
            RawEntry::Utf8(bytes),
            RawEntry::Utf8(bytes),
            RawEntry::Utf8(b"other"),
            RawEntry::Utf8(b"I"),
            RawEntry::Utf8(b"J"),
            RawEntry::Utf8(b"TT;"),
        ]);
        let mut pool = raw.resolve().unwrap();
        let names = [1_u16, 2, 3].map(|index| pool.utf8_id(index.try_into().unwrap()).unwrap());
        let int = pool.intern_field_type(pool_index(4)).unwrap();
        let long = pool.intern_field_type(pool_index(5)).unwrap();
        let signature = pool.utf8_id(6_u16.try_into().unwrap()).unwrap();
        assert_ne!(names[0], names[1]);
        let id = LocalVariableId {
            range: 0.into()..2.into(),
            index: 1,
        };
        for signature_first in [false, true] {
            let mut data = LocalVariableTableData::default();
            if signature_first {
                data.merge_signature(id.clone(), names[0], signature, &pool)
                    .unwrap();
                data.merge_type(id.clone(), names[1], int, &pool).unwrap();
            } else {
                data.merge_type(id.clone(), names[0], int, &pool).unwrap();
                data.merge_signature(id.clone(), names[1], signature, &pool)
                    .unwrap();
            }
            data.merge_type(id.clone(), names[0], long, &pool).unwrap();
            assert_eq!(
                data.merge_type(id.clone(), names[2], int, &pool)
                    .unwrap_err()
                    .kind(),
                ParseErrorKind::Malformed
            );
            assert_eq!(
                data.merge_signature(id.clone(), names[2], signature, &pool)
                    .unwrap_err()
                    .kind(),
                ParseErrorKind::Malformed
            );
            let entry = data.get(&id).unwrap();
            assert_eq!(pool.utf8(entry.name.unwrap()).as_bytes(), bytes);
            assert_eq!(entry.var_type, Some(long));
            assert_eq!(entry.signature, Some(signature));
        }
    }
}
