use mokapot::ir::{ControlTransfer, MokaIRMethod};

pub const DEFAULT_PREDICATE_LIMIT: usize = 16;

/// Count predicate occurrences across successor arms, including repeated predicates.
pub fn reachable_predicate_count(method: &MokaIRMethod) -> usize {
    method
        .blocks()
        .flat_map(|(_, block)| block.terminator.successors())
        .filter_map(|arm| match arm.transfer() {
            Some(ControlTransfer::Conditional(guard)) => Some(guard.predicate_count()),
            _ => None,
        })
        .sum()
}
