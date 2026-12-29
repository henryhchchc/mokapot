//! Applies parameter simplification results to the method IR.

use std::collections::HashMap;

use super::Substitutions;
use crate::ir::{BasicBlock, BlockId, MethodEntry, Successor, ValueId};

/// Drops eliminated parameters and rewrites uses to their canonical values.
pub(super) fn apply_substitutions(
    substitutions: &Substitutions,
    entry: &mut MethodEntry,
    blocks: &mut HashMap<BlockId, BasicBlock>,
) {
    let mut masks = HashMap::new();
    for (&id, block) in blocks.iter_mut() {
        let mut keep = Vec::with_capacity(block.parameters.len());
        block.parameters.retain(|parameter| {
            let retained = !substitutions.contains_key(&parameter.value);
            keep.push(retained);
            retained
        });
        if keep.len() != block.parameters.len() {
            masks.insert(id, keep);
        }
    }

    let canonical = |value| substitutions.get(&value).copied().unwrap_or(value);
    let rewrite_arguments = |target: BlockId, arguments: &mut Vec<ValueId>| {
        let Some(mask) = masks.get(&target) else {
            for argument in arguments {
                *argument = canonical(*argument);
            }
            return;
        };
        debug_assert_eq!(mask.len(), arguments.len());
        let mut slots = mask.iter();
        arguments.retain_mut(|argument| {
            let keep = *slots.next().expect("one slot per argument");
            if keep {
                *argument = canonical(*argument);
            }
            keep
        });
    };

    rewrite_arguments(entry.block, &mut entry.arguments);
    for block in blocks.values_mut() {
        for operation in &mut block.operations {
            operation.remap_uses(&canonical);
        }
        block.terminator.remap_uses(&canonical);
        for arm in block.terminator.arms_mut() {
            if let Successor::Block {
                target,
                arguments,
                transfer,
            } = arm
            {
                rewrite_arguments(*target, arguments);
                transfer.remap_uses(&canonical);
            }
        }
    }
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
            bb(b0, [dead, kept], &ops, ret(dead)),
            code(b1, goto(b0, [dead_arg, back_edge])),
        ]);
        let mut entry = method_entry(b0, [dead_arg, kept_arg]);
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
