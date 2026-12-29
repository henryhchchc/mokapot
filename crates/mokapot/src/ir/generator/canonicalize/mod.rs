//! Canonicalizes the provisional SSA produced by dataflow analysis.

mod apply;
mod remap;
mod simplify;
mod tarjan;

use std::collections::HashMap;

use itertools::Itertools;

use crate::ir::{BasicBlock, BlockId, MethodEntry, Successor, ValueId};

type Substitutions = HashMap<ValueId, ValueId>;
type InputsByParameter = HashMap<ValueId, Vec<ValueId>>;

/// Simplifies provisional block parameters and rewrites `entry` and `blocks` to canonical SSA.
pub(super) fn canonicalize_values(
    entry: &mut MethodEntry,
    blocks: &mut HashMap<BlockId, BasicBlock>,
) {
    if blocks.values().all(|block| block.parameters.is_empty()) {
        return;
    }

    let entry_arguments = blocks[&entry.block].parameters.iter().zip(&entry.arguments);
    let edge_arguments = blocks
        .values()
        .flat_map(|block| block.terminator.successors())
        .filter_map(|edge| match edge {
            Successor::Block {
                target, arguments, ..
            } if !arguments.is_empty() => Some(blocks[target].parameters.iter().zip(arguments)),
            _ => None,
        })
        .flatten();
    let inputs = entry_arguments
        .chain(edge_arguments)
        .map(|(parameter, &argument)| (parameter.value, argument))
        .into_group_map();
    let substitutions = simplify::ParameterSolver::new(inputs).solve();
    if !substitutions.is_empty() {
        apply::apply_substitutions(&substitutions, entry, blocks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{expression::MathOperation, test::prelude::*};

    #[test]
    fn substitutes_a_chain_of_single_input_parameters() {
        let [x, p, q, r] = ids(0);
        let [b0, b1, b2] = ids(0);
        let ops = [def(r, MathOperation::Increment(p, 1))];
        let canonical_ops = [def(r, MathOperation::Increment(x, 1))];

        let mut blocks = HashMap::from([
            code(b0, goto(b1, [x])),
            bb(b1, [p], &ops, goto(b2, [p])),
            bb(b2, [q], &[], ret(q)),
        ]);
        canonicalize_values(&mut method_entry(b0, []), &mut blocks);

        let expected = HashMap::from([
            code(b0, goto(b1, [])),
            bb(b1, [], &canonical_ops, goto(b2, [])),
            code(b2, ret(x)),
        ]);
        assert_eq!(blocks, expected);
    }

    #[test]
    fn retains_a_genuine_join_parameter_and_its_parallel_arguments() {
        let [left, right, join] = ids(0);
        let [b0, b1] = ids(0);
        // Two distinct inputs make the join a real choice.
        let blocks = HashMap::from([
            code(b0, branch(edge(b1, [left]), edge(b1, [right]))),
            bb(b1, [join], &[], ret(join)),
        ]);

        let mut canonicalized = blocks.clone();
        canonicalize_values(&mut method_entry(b0, []), &mut canonicalized);
        assert_eq!(canonicalized, blocks);
    }
}
