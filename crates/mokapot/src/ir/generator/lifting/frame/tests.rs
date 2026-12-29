use std::cmp::Ordering;

use proptest::prelude::*;

use super::*;
use crate::{
    analysis::fixed_point::JoinSemiLattice,
    ir::test::prelude::ids,
    types::{
        field_type::{FieldType, PrimitiveType, ValueCategory},
        method_descriptor::ReturnType,
    },
};

fn shape(locals: &[ValueCategory], stack: &[ValueCategory], value: ValueId) -> FrameShape {
    let descriptor = MethodDescriptor {
        parameters_types: locals
            .iter()
            .map(|category| {
                FieldType::Primitive(match category {
                    ValueCategory::Category1 => PrimitiveType::Int,
                    ValueCategory::Category2 => PrimitiveType::Long,
                })
            })
            .collect(),
        return_type: ReturnType::Void,
    };
    let parameters = vec![value; locals.len()];
    let mut frame = Frame::for_method_entry(&descriptor, 8, 8, None, &parameters).unwrap();
    for &category in stack {
        frame.stack.push(value, category).unwrap();
    }
    FrameShape::of(frame)
}

fn join(mut lhs: FrameShape, rhs: FrameShape) -> FrameShape {
    lhs.join_assign(rhs);
    lhs
}

proptest! {
    #[test]
    fn frame_shape_join_obeys_lattice_laws(
        stack in prop::collection::vec(any::<ValueCategory>(), 0..5),
        a in prop::collection::vec(any::<ValueCategory>(), 0..5),
        b in prop::collection::vec(any::<ValueCategory>(), 0..5),
        c in prop::collection::vec(any::<ValueCategory>(), 0..5),
    ) {
        let [x, y] = ids(0);
        let mut joined = shape(&a, &stack, x);
        let a = shape(&a, &stack, y);
        let b = shape(&b, &stack, x);
        let c = shape(&c, &stack, y);
        prop_assert!(!joined.join_assign(a.clone()));
        let subsumed = b.partial_cmp(&a).is_some_and(Ordering::is_le);
        prop_assert_eq!(joined.join_assign(b.clone()), !subsumed);
        prop_assert!(a <= joined && b <= joined);
        prop_assert_eq!(&joined, &join(b.clone(), a.clone()));
        prop_assert_eq!(join(joined, c.clone()), join(a, join(b, c)));
    }
}

#[test]
fn conflicting_stack_layouts_join_to_conflict() {
    use ValueCategory::{Category1, Category2};
    let [value] = ids(0);
    let mut lhs = shape(&[], &[Category2], value);
    let rhs = shape(&[], &[Category1, Category1], value);
    assert!(lhs.partial_cmp(&rhs).is_none());
    assert!(lhs.join_assign(rhs.clone()));
    assert_eq!(lhs, FrameShape::Conflict);
    assert!(!lhs.join_assign(rhs));
}
