use itertools::Itertools;

use super::*;
use crate::jvm::ConstantVal;

#[test]
fn value_missing_on_one_predecessor_cannot_be_used_at_the_join() {
    let method = method(
        [
            (0, InstructionData::ILoad0),
            (1, InstructionData::IfEq(5.into())),
            (2, InstructionData::IConst1),
            (3, InstructionData::IStore1),
            (4, InstructionData::Goto(6.into())),
            (5, InstructionData::Nop),
            (6, InstructionData::ILoad1),
            (7, InstructionData::IReturn),
        ],
        "(I)I",
        vec![],
    );

    assert_eq!(build_failure(&method).0, Some(6.into()));
}

#[test]
fn parallel_edges_deliver_their_join_arguments() {
    let switch = InstructionData::LookupSwitch {
        default: 8.into(),
        match_targets: Box::new([(1, 12.into()), (2, 12.into())]),
    };
    let body = [
        (0, InstructionData::IConst0),
        (1, InstructionData::IStore1),
        (2, InstructionData::ILoad0),
        (3, switch),
        (8, InstructionData::IConst1),
        (9, InstructionData::IStore1),
        (10, InstructionData::Goto(12.into())),
        (12, InstructionData::ILoad1),
        (13, InstructionData::IReturn),
    ];
    let method = method(body, "(I)I", vec![]);
    let ir = build(&method).unwrap();
    let (target, block) = ir
        .blocks()
        .find(|(_, block)| !block.parameters.is_empty())
        .expect("the local join has a block parameter");
    assert_eq!(block.parameters.len(), 1);

    let arguments: Vec<_> = incoming_arms(&ir, target)
        .map(|(_, arm)| arm.arguments())
        .collect();
    assert_eq!(arguments.len(), 3);
    assert!(arguments.iter().all(|args| args.len() == 1));
    assert_eq!(arguments.iter().unique().count(), 2);
}

#[test]
fn stack_arguments_use_operand_order_across_categories() {
    use InstructionData::{
        Goto, IConst0, IConst1, ILoad0, IStore1, IfEq, LConst0, LConst1, LReturn,
    };

    let body = [
        (0, ILoad0),
        (1, IfEq(6.into())),
        (2, LConst0),
        (3, IConst0),
        (4, Goto(8.into())),
        (6, LConst1),
        (7, IConst1),
        (8, IStore1),
        (9, LReturn),
    ];
    let method = method(body, "(I)J", vec![]);
    let ir = build(&method).unwrap();
    let (target, join) = ir
        .blocks()
        .find(|(_, block)| block.parameters.len() == 2)
        .unwrap();
    assert!(
        matches!(join.terminator, Terminator::Return { value: Some(value), .. } if value == join.parameters[0].value)
    );

    let incoming: Vec<_> = incoming_arms(&ir, target).collect();
    assert_eq!(incoming.len(), 2);
    for (predecessor, arm) in incoming {
        let [
            Operation::Definition(long, Expression::Const(ConstantVal::Long(_))),
            Operation::Definition(int, Expression::Const(ConstantVal::Integer(_))),
        ] = predecessor.operations.as_slice()
        else {
            panic!("each predecessor supplies one long and one int");
        };
        assert_eq!(arm.arguments(), [*long, *int]);
    }
}

#[test]
fn incompatible_incoming_shapes_report_the_target() {
    let body = [
        (0, InstructionData::ILoad0),
        (1, InstructionData::IfEq(4.into())),
        (2, InstructionData::LConst0),
        (3, InstructionData::Goto(6.into())),
        (4, InstructionData::IConst0),
        (5, InstructionData::IConst0),
        (6, InstructionData::Return),
    ];
    let method = method(body, "(I)V", vec![]);
    assert_eq!(
        build_failure(&method),
        (Some(6.into()), MokaIRBuildErrorKind::IncompatibleFrameShape)
    );
}

fn incoming_arms<'ir, 'class>(
    ir: &'ir MokaIRMethod<'class>,
    target: BlockId,
) -> impl Iterator<Item = (&'ir BasicBlock<'class>, &'ir Successor<'class>)> {
    ir.blocks().flat_map(move |(_, block)| {
        block
            .terminator
            .successors()
            .filter(move |arm| arm.block_target() == Some(target))
            .map(move |arm| (block, arm))
    })
}
