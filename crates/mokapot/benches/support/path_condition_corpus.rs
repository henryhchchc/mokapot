use std::{collections::BTreeMap, io};

use mokapot::ir::{ControlTransfer, MokaIRMethod};

pub fn predicate_limit(value: Option<&str>) -> io::Result<usize> {
    value.unwrap_or("16").parse().map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid JDK_BENCH_MAX_PREDICATES: {error}"),
        )
    })
}

// Keep the metric identical to the JDK smoke tests: count occurrences across arms,
// rather than deduplicating predicates across the method.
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

#[derive(Default)]
pub struct PathCorpus<'class> {
    pub bins: BTreeMap<usize, Vec<MokaIRMethod<'class>>>,
    pub excluded: usize,
}

impl<'class> PathCorpus<'class> {
    pub fn insert(&mut self, method: MokaIRMethod<'class>, limit: usize) {
        let count = reachable_predicate_count(&method);
        if count <= limit {
            self.bins.entry(count).or_default().push(method);
        } else {
            self.excluded += 1;
        }
    }
}
