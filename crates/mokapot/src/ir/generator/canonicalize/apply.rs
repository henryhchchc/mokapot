//! Applies parameter simplification results to the method IR.

use std::collections::HashMap;

use super::Substitutions;
use crate::ir::{
    BasicBlock, BlockId, BlockKind, MethodEntry, Successor, ValueId, generator::remap::RemapValues,
};

/// Drops eliminated parameters and rewrites uses to their canonical values.
pub(super) fn apply_substitutions(
    substitutions: &Substitutions,
    entry: &mut MethodEntry,
    blocks: &mut HashMap<BlockId, BasicBlock>,
) {
    let removed_indices: HashMap<_, _> = blocks
        .iter_mut()
        .filter_map(|(&id, block)| {
            let mut removed = Vec::new();
            let mut index = 0;
            block.parameters.retain(|parameter| {
                let eliminate = substitutions.contains_key(&parameter.value);
                if eliminate {
                    removed.push(index);
                }
                index += 1;
                !eliminate
            });
            (!removed.is_empty()).then_some((id, removed))
        })
        .collect();
    let canonical = |value| substitutions.get(&value).copied().unwrap_or(value);

    rewrite_arguments(
        &mut entry.arguments,
        entry.block,
        &removed_indices,
        &canonical,
    );
    for block in blocks.values_mut() {
        rewrite_block(block, &removed_indices, &canonical);
    }
}

fn rewrite_block(
    block: &mut BasicBlock,
    removed_indices: &HashMap<BlockId, Vec<usize>>,
    canonical: &impl Fn(ValueId) -> ValueId,
) {
    let BasicBlock {
        kind,
        parameters: _,
        operations,
        terminator,
    } = block;
    if let BlockKind::LandingPad { exception } = kind {
        *exception = canonical(*exception);
    }
    for operation in operations {
        rewrite_ops(operation, canonical);
    }
    rewrite_ops(terminator, canonical);
    for edge in terminator.arms_mut() {
        if let Successor::Block {
            target,
            arguments,
            transfer,
            ..
        } = edge
        {
            rewrite_arguments(arguments, *target, removed_indices, canonical);
            rewrite_ops(transfer, canonical);
        }
    }
}

fn rewrite_arguments(
    arguments: &mut Vec<ValueId>,
    target: BlockId,
    removed_indices: &HashMap<BlockId, Vec<usize>>,
    canonical: &impl Fn(ValueId) -> ValueId,
) {
    if arguments.is_empty() {
        return;
    }
    if let Some(removed) = removed_indices.get(&target) {
        let mut removed = removed.iter().copied().peekable();
        let mut index = 0;
        arguments.retain(|_| {
            let keep = removed.next_if_eq(&index).is_none();
            index += 1;
            keep
        });
    }
    for argument in arguments {
        *argument = canonical(*argument);
    }
}

fn rewrite_ops<T: RemapValues>(value: &mut T, canonical: &impl Fn(ValueId) -> ValueId) {
    value.try_remap_values(&mut |value| Ok::<_, !>(canonical(value)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{expression::MathOperation, test::prelude::*};

    #[test]
    fn drops_eliminated_argument_slots_from_edges_and_entry_arguments() {
        let [kept, dead, kept_arg, dead_arg, back_edge, result] = ids(0);
        let [b0, b1] = ids(0);
        let ops = [def(result, MathOperation::Increment(kept, 1))];
        let mut blocks = HashMap::from([
            bb(b0, [kept, dead], &ops, ret(dead)),
            code(b1, goto(b0, [back_edge, dead_arg])),
        ]);
        let mut entry = method_entry(b0, [kept_arg, dead_arg]);
        let substitutions = HashMap::from([(dead, dead_arg)]);
        apply_substitutions(&substitutions, &mut entry, &mut blocks);

        let expected = HashMap::from([
            bb(b0, [kept], &ops, ret(dead_arg)),
            code(b1, goto(b0, [back_edge])),
        ]);
        assert_eq!(entry, method_entry(b0, [kept_arg]));
        assert_eq!(blocks, expected);
    }
}
