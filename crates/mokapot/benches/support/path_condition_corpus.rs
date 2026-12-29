use std::{collections::BTreeMap, io};

use mokapot::ir::MokaIRMethod;

#[path = "predicates.rs"]
mod predicates;
use predicates::{DEFAULT_PREDICATE_LIMIT, reachable_predicate_count};

pub fn predicate_limit(value: Option<&str>) -> io::Result<usize> {
    let Some(value) = value else {
        return Ok(DEFAULT_PREDICATE_LIMIT);
    };
    value.parse().map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid JDK_BENCH_MAX_PREDICATES: {error}"),
        )
    })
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
