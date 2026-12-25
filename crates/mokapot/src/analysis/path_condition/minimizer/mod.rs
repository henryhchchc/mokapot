use std::{collections::HashSet, hash::Hash};

mod exact;
mod heuristic;
mod indexed;

use exact::exact_minimize;
use heuristic::heuristic_minimize;
use indexed::AtomTable;

use super::{SolvingBudget, cube::Cube};

/// A bounded boolean minimizer for path-condition covers.
#[derive(Debug, Clone, Copy)]
pub(super) struct BoundedMinimizer {
    budget: SolvingBudget,
    generalization: Generalization,
}

/// Whether a [`BoundedMinimizer`] generalizes covers too large for exact
/// minimization.
///
/// Generalization is semantics-preserving, so skipping it cannot move a fixed
/// point; it is where most of a reduction's cost goes, so it is worth running
/// only for reductions whose result is observed.
#[derive(Debug, Clone, Copy)]
enum Generalization {
    /// Run the bounded heuristic reducer.
    Applied,
    /// Return the cover with subsumption and exact minimization only.
    Deferred,
}

impl BoundedMinimizer {
    /// Creates a new minimizer with the given resource budget.
    #[must_use]
    pub const fn new(budget: SolvingBudget) -> Self {
        Self {
            budget,
            generalization: Generalization::Applied,
        }
    }

    /// Creates a minimizer that leaves generalization to its caller.
    #[must_use]
    pub const fn deferring_generalization(budget: SolvingBudget) -> Self {
        Self {
            budget,
            generalization: Generalization::Deferred,
        }
    }

    /// Returns an equivalent set of cubes with redundant terms removed.
    pub(super) fn minimize<P>(&self, cubes: HashSet<Cube<P>>) -> HashSet<Cube<P>>
    where
        P: Hash + Eq + Clone,
    {
        let cubes = absorb(cubes);
        if cubes.len() <= 1 {
            return cubes;
        }

        let atoms = AtomTable::from_cubes(&cubes);
        let on_set_upper_bound = exact_on_set_upper_bound(&cubes, atoms.len());

        match on_set_upper_bound {
            Some(upper_bound) if upper_bound <= self.budget.on_set_size => {
                exact_minimize(&cubes, &atoms)
            }
            _ => match self.generalization {
                Generalization::Applied => heuristic_minimize(&cubes, &atoms, self.budget),
                Generalization::Deferred => cubes,
            },
        }
    }
}

pub(super) fn absorb<P>(cubes: HashSet<Cube<P>>) -> HashSet<Cube<P>>
where
    P: Hash + Eq,
{
    cubes.into_iter().fold(HashSet::new(), |mut reduced, cube| {
        if !reduced
            .iter()
            .any(|existing: &Cube<P>| existing.subsumes(&cube))
        {
            reduced.retain(|existing| !cube.subsumes(existing));
            reduced.insert(cube);
        }
        reduced
    })
}

fn exact_on_set_upper_bound<P>(cubes: &HashSet<Cube<P>>, atom_count: usize) -> Option<usize>
where
    P: Hash + Eq,
{
    cubes.iter().try_fold(0usize, |upper_bound, cube| {
        let dont_care_count = atom_count.saturating_sub(cube.predicates().count());
        if dont_care_count >= usize::BITS as usize {
            return None;
        }

        let cube_expansion = 1usize << dont_care_count;
        upper_bound.checked_add(cube_expansion)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::condition::{BranchGuard, Literal};
    use proptest::prelude::*;

    fn arb_cubes() -> impl Strategy<Value = HashSet<Cube<u8>>> {
        let structured = prop::collection::hash_set(
            prop::collection::hash_set(
                (0..4_u8, any::<bool>()).prop_map(|(id, negative)| {
                    if negative {
                        Literal::Negative(id)
                    } else {
                        Literal::Positive(id)
                    }
                }),
                1..=4,
            )
            .prop_map(BranchGuard::from_iter),
            1..=4,
        )
        .prop_map(|guards| {
            guards
                .into_iter()
                .filter_map(Cube::from_branch_guard)
                .collect()
        });
        prop_oneof![
            Just(HashSet::new()),
            Just(HashSet::from([Cube::one()])),
            structured,
        ]
    }

    fn holds(cubes: &HashSet<Cube<u8>>, bits: u8) -> bool {
        cubes.iter().any(|cube| {
            cube.positive().all(|id| bits & (1 << id) != 0)
                && cube.negative().all(|id| bits & (1 << id) == 0)
        })
    }

    proptest! {
        #[test]
        fn bounded_minimization_preserves_truth_table(
            cubes in arb_cubes(),
            on_set_size in 0..=8_usize,
            heuristic_rounds in 0..=4_usize,
            cover_checks in 0..=64_usize,
        ) {
            let minimized = BoundedMinimizer::new(SolvingBudget {
                on_set_size,
                heuristic_rounds,
                cover_checks,
            }).minimize(cubes.clone());
            for bits in 0..(1 << 4) {
                prop_assert_eq!(holds(&cubes, bits), holds(&minimized, bits));
            }
        }
    }

    #[test]
    fn exact_minimization_merges_complementary_cubes() {
        let a = Literal::Positive(1_u8);
        let b = Literal::Positive(2_u8);
        let cubes = [
            BranchGuard::from_iter([a.clone(), b.clone()]),
            BranchGuard::from_iter([a.clone(), !b]),
        ]
        .into_iter()
        .filter_map(Cube::from_branch_guard)
        .collect();
        let minimized = BoundedMinimizer::new(SolvingBudget::default()).minimize(cubes);
        let expected: HashSet<_> = [Cube::from_branch_guard(BranchGuard::from_literal(a))]
            .into_iter()
            .flatten()
            .collect();

        assert_eq!(minimized, expected);
    }

    fn mutually_redundant_cubes() -> HashSet<Cube<u8>> {
        [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)]
            .into_iter()
            .filter_map(|(positive, negative)| {
                let branch_guard = [Literal::Positive(positive), Literal::Negative(negative)]
                    .into_iter()
                    .collect();
                Cube::from_branch_guard(branch_guard)
            })
            .collect()
    }

    #[test]
    fn exact_minimization_finds_a_minimum_cover_without_essential_implicants() {
        let cubes = mutually_redundant_cubes();
        let minimized = exact_minimize(&cubes, &AtomTable::from_cubes(&cubes));

        assert_eq!(minimized.len(), 3);
        for bits in 0..8 {
            assert_eq!(holds(&minimized, bits), holds(&cubes, bits));
        }
    }

    #[test]
    fn heuristic_minimization_preserves_cover_with_mutually_redundant_cubes() {
        let cubes = mutually_redundant_cubes();
        let budget = SolvingBudget {
            on_set_size: 0,
            heuristic_rounds: 1,
            cover_checks: 128,
        };
        let minimized = BoundedMinimizer::new(budget).minimize(cubes.clone());

        assert!(minimized.len() < cubes.len());
        for bits in 0..(1 << 3) {
            assert_eq!(
                holds(&minimized, bits),
                holds(&cubes, bits),
                "input {bits:03b}"
            );
        }
    }

    #[test]
    fn deferred_generalization_still_absorbs_subsumed_cubes() {
        let a = Literal::Positive(1_u8);
        let b = Literal::Positive(2_u8);
        let cubes = [
            BranchGuard::from_literal(a.clone()),
            BranchGuard::from_iter([a, b]),
        ]
        .into_iter()
        .filter_map(Cube::from_branch_guard)
        .collect();
        let minimized = BoundedMinimizer::deferring_generalization(SolvingBudget {
            on_set_size: 0,
            heuristic_rounds: 0,
            cover_checks: 0,
        })
        .minimize(cubes);

        assert_eq!(minimized.len(), 1);
    }
}
