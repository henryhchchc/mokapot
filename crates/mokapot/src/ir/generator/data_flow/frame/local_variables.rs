use std::rc::Rc;

use super::{FrameError, FrameValue};
use crate::{
    intrinsics::see_jvm_spec,
    ir::ValueId,
    types::{field_type::ValueCategory, method_descriptor::MethodDescriptor},
};

#[derive(Debug, PartialEq, Eq, Clone, Hash)]
#[cfg_attr(test, derive(proptest_derive::Arbitrary))]
enum LocalSlot {
    Value(FrameValue),
    Reserved,
    Unset,
    Unavailable,
}

impl LocalSlot {
    const fn value(&self) -> Option<&ValueId> {
        match self {
            Self::Value(value) => Some(&value.value),
            Self::Reserved | Self::Unset | Self::Unavailable => None,
        }
    }

    fn merge_from_with(&mut self, other: &Self, join_values: impl FnOnce(&mut ValueId, ValueId)) {
        use LocalSlot::{Reserved, Unavailable, Unset, Value};
        match (self, other) {
            (Value(lhs), Value(rhs)) if lhs.category == rhs.category => {
                join_values(&mut lhs.value, rhs.value);
            }
            (Reserved, Reserved) | (Unset, Unset) | (Unavailable, _) => {}
            // A value missing on either path is unusable, just like a category conflict.
            (slot, _) => *slot = Unavailable,
        }
    }
}

#[doc = see_jvm_spec!(2, 6, 1)]
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct LocalVariables {
    // Forwarded frames share their locals until a block writes or merges them.
    slots: Rc<[LocalSlot]>,
}

impl LocalVariables {
    fn invalidate_overlapping_category_2(slots: &mut [LocalSlot], index: usize) {
        if index > 0
            && matches!(slots[index], LocalSlot::Reserved)
            && matches!(
                &slots[index - 1],
                LocalSlot::Value(previous) if previous.category == ValueCategory::Category2
            )
        {
            slots[index - 1] = LocalSlot::Unavailable;
        }
        if matches!(
            &slots[index],
            LocalSlot::Value(previous) if previous.category == ValueCategory::Category2
        ) && matches!(slots.get(index + 1), Some(LocalSlot::Reserved))
        {
            slots[index + 1] = LocalSlot::Unavailable;
        }
    }

    pub(crate) fn get(&self, index: u16, expected: ValueCategory) -> Result<&ValueId, FrameError> {
        let index = usize::from(index);
        let slot = self
            .slots
            .get(index)
            .ok_or(FrameError::LocalIndexOutOfBounds)?;
        match slot {
            LocalSlot::Value(value) if value.category == expected => Ok(&value.value),
            LocalSlot::Value(_) | LocalSlot::Reserved => Err(FrameError::InvalidSlotLayout),
            LocalSlot::Unavailable => Err(FrameError::UnavailableLocal),
            LocalSlot::Unset => Err(FrameError::UninitializedLocal),
        }
    }

    pub(crate) fn set(
        &mut self,
        index: u16,
        value: ValueId,
        category: ValueCategory,
    ) -> Result<(), FrameError> {
        let index = usize::from(index);
        let end = index
            .checked_add(category.slot_count())
            .ok_or(FrameError::LocalIndexOutOfBounds)?;
        if end > self.slots.len() {
            return Err(FrameError::LocalIndexOutOfBounds);
        }

        let slots = Rc::make_mut(&mut self.slots);
        for overwritten in index..end {
            Self::invalidate_overlapping_category_2(slots, overwritten);
        }

        slots[index] = LocalSlot::Value(FrameValue { value, category });
        if category == ValueCategory::Category2 {
            slots[index + 1] = LocalSlot::Reserved;
        }
        Ok(())
    }

    /// Builds the locals of a method entry frame.
    pub(super) fn for_method_entry(
        descriptor: &MethodDescriptor,
        max_slots: u16,
        this_value: Option<ValueId>,
        parameters: &[ValueId],
    ) -> Result<Self, FrameError> {
        assert_eq!(parameters.len(), descriptor.parameters_types.len());
        let mut locals = Self {
            slots: std::iter::repeat_n(LocalSlot::Unset, max_slots.into()).collect(),
        };
        let params = descriptor
            .parameters_types
            .iter()
            .zip(parameters)
            .map(|(ty, value)| (*value, ty.value_category()));
        let mut entries = this_value
            .map(|value| (value, ValueCategory::Category1))
            .into_iter()
            .chain(params);
        entries.try_fold(0_u16, |index, (value, category)| {
            locals.set(index, value, category)?;
            let slots = u16::try_from(category.slot_count())
                .expect("JVM categories occupy at most two slots");
            Ok(index + slots)
        })?;
        Ok(locals)
    }

    pub(super) fn merge_from_with(
        &mut self,
        other: &Self,
        mut merge_values: impl FnMut(usize, &mut ValueId, ValueId),
    ) {
        let slots = Rc::make_mut(&mut self.slots);
        for (index, (lhs, rhs)) in slots.iter_mut().zip(other.slots.iter()).enumerate() {
            lhs.merge_from_with(rhs, |lhs, rhs| merge_values(index, lhs, rhs));
        }
    }

    pub(super) fn has_same_shape(&self, other: &Self) -> bool {
        self.slots.len() == other.slots.len()
    }

    pub(super) fn slot_values(&self) -> impl Iterator<Item = Option<&ValueId>> {
        self.slots.iter().map(LocalSlot::value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ir::{IdAllocator, NumericalId},
        types::field_type::{FieldType, PrimitiveType, ValueCategory},
        types::method_descriptor::ReturnType,
    };
    use std::iter::repeat_n;

    use itertools::Itertools;

    use ValueCategory::{Category1, Category2};
    use proptest::prelude::*;

    fn merge_slot(mut lhs: LocalSlot, rhs: &LocalSlot) -> LocalSlot {
        lhs.merge_from_with(rhs, |_, _| {});
        lhs
    }

    #[test]
    fn merging_unwritten_and_incompatible_locals_is_independent_of_order() {
        let value = ValueId::from_raw(0);
        let c1 = FrameValue {
            value,
            category: Category1,
        };
        let c2 = FrameValue {
            value,
            category: Category2,
        };
        let slots = [LocalSlot::Unset, LocalSlot::Value(c1), LocalSlot::Value(c2)];
        for order in slots.iter().permutations(slots.len()) {
            let merged = order[1..]
                .iter()
                .fold(order[0].clone(), |lhs, rhs| merge_slot(lhs, rhs));
            assert_eq!(merged, LocalSlot::Unavailable);
        }
    }

    proptest! {
        #[test]
        fn local_slot_merging_is_associative(
            a in any::<LocalSlot>(), b in any::<LocalSlot>(), c in any::<LocalSlot>(),
        ) {
            let lhs = merge_slot(merge_slot(a.clone(), &b), &c);
            let rhs = merge_slot(a, &merge_slot(b, &c));
            prop_assert_eq!(lhs, rhs);
        }
    }

    /// A table of `slot_count` variables, none of them written.
    fn empty_locals(slot_count: usize) -> LocalVariables {
        LocalVariables {
            slots: repeat_n(LocalSlot::Unset, slot_count).collect(),
        }
    }

    proptest! {
        /// Entry values occupy consecutive local slots, with a reserved slot after each category 2 value.
        #[doc = see_jvm_spec!(2, 6, 1)]
        #[test]
        fn lays_out_method_entry_values(
            categories in prop::collection::vec(any::<ValueCategory>(), 0..8),
            instance in any::<bool>(),
        ) {
            let parameter_types = categories.into_iter().map(|category| match category {
                ValueCategory::Category1 => FieldType::Base(PrimitiveType::Int),
                ValueCategory::Category2 => FieldType::Base(PrimitiveType::Long),
            }).collect::<Vec<_>>();
            let descriptor = MethodDescriptor {
                parameters_types: parameter_types.into_boxed_slice(),
                return_type: ReturnType::Void,
            };
            let mut allocator = IdAllocator::default();
            let receiver = instance.then(|| allocator.new_id());
            let parameters = Vec::from_fn(descriptor.parameters_types.len(), |_| allocator.new_id());
            let entries: Vec<&ValueId> = receiver.iter().chain(&parameters).collect();

            let mut layout: Vec<Option<usize>> = Vec::new();
            let mut entry = 0;
            if instance {
                layout.push(Some(entry));
                entry += 1;
            }
            for value_type in &descriptor.parameters_types {
                layout.push(Some(entry));
                entry += 1;
                layout.extend(repeat_n(None, value_type.value_category().slot_count() - 1));
            }

            let max_slots = u16::try_from(layout.len()).expect("a descriptor fits in u16 slots");
            let locals = LocalVariables::for_method_entry(&descriptor, max_slots, receiver, &parameters)
                .expect("the entry values fit their own slot count");
            for (slot, expected) in layout.iter().enumerate() {
                let actual = locals.slot_values().nth(slot).expect("slot belongs to table");
                let expected = expected.map(|index| entries[index]);
                prop_assert_eq!(actual, expected, "slot {} of the entry locals holds the wrong value", slot);
            }

            if max_slots > 0 {
                let too_small = LocalVariables::for_method_entry(
                    &descriptor, max_slots - 1, receiver, &parameters,
                );
                prop_assert!(matches!(too_small, Err(FrameError::LocalIndexOutOfBounds)));
            }
        }

        /// A store reads back under its own category, reserving the variable
        /// above a category 2 value.
        #[doc = see_jvm_spec!(2, 6, 1)]
        #[test]
        fn a_store_reads_back_and_reserves_the_variable_above_it(
            slot_count in 1..6_usize,
            index in 0..8_u16,
            value in any::<ValueId>(),
            category in any::<ValueCategory>(),
        ) {
            let mut locals = empty_locals(slot_count);
            match locals.set(index, value, category) {
                Ok(()) => {
                    prop_assert_eq!(locals.get(index, category), Ok(&value));
                    if category == Category2 {
                        let reserved = index + 1;
                        prop_assert_eq!(
                            locals.get(reserved, Category1),
                            Err(FrameError::InvalidSlotLayout),
                        );
                        prop_assert_eq!(
                            locals.get(reserved, Category2),
                            Err(FrameError::InvalidSlotLayout),
                        );
                    }
                }
                // Only an address the value does not fit in is refused.
                Err(error) => prop_assert_eq!(error, FrameError::LocalIndexOutOfBounds),
            }
        }

        /// Overwriting either half of a category 2 value never leaves the
        /// original readable.
        #[doc = see_jvm_spec!(4, 10, 2, 3)]
        #[test]
        fn overwriting_a_half_of_a_category_2_value_never_leaves_it_readable(
            start in 0..3_u16,
            category in any::<ValueCategory>(),
            higher_half in any::<bool>(),
        ) {
            let mut ids = IdAllocator::default();
            let value = ids.new_id();
            let overwrite = ids.new_id();
            // A table long enough for the pair at `start` and a two-slot overwrite of either half.
            let mut locals = empty_locals(6);
            locals.set(start, value, Category2).expect("the pair fits");
            prop_assert_eq!(locals.get(start, Category2), Ok(&value));

            let overwritten = if higher_half { start + 1 } else { start };
            locals.set(overwritten, overwrite, category).expect("the overwrite fits");
            let read = locals.get(start, Category2);

            // The error kind is the implementation's; the pair must stop reading.
            if category == Category1 || higher_half {
                prop_assert!(read.is_err(), "the overwritten pair still reads back");
            }
            prop_assert_ne!(read, Ok(&value), "the old value still reads back");
            prop_assert_eq!(locals.get(overwritten, category), Ok(&overwrite));
        }

        /// A read of an unwritten variable, or of a value under the wrong
        /// category, is refused.
        #[test]
        fn illegal_accesses_are_refused(
            slot_count in 0..6_usize,
            value in any::<ValueId>(),
            category in any::<ValueCategory>(),
        ) {
            let locals = empty_locals(slot_count);
            for slot in 0..slot_count {
                let index = u16::try_from(slot).expect("the small tables fit in u16");
                prop_assert_eq!(locals.get(index, category), Err(FrameError::UninitializedLocal));
            }

            let mut locals = empty_locals(2);
            locals.set(0, value, category).expect("two variables hold any value");
            let other = match category {
                Category1 => Category2,
                Category2 => Category1,
            };
            prop_assert_eq!(locals.get(0, other), Err(FrameError::InvalidSlotLayout));
        }
    }
}
