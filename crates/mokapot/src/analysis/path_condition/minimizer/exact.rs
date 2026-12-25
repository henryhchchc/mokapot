use std::{
    collections::{BTreeSet, HashSet},
    hash::Hash,
};

use itertools::Itertools;

use super::{
    Cube, absorb,
    indexed::{AtomTable, IndexedCube, cover_cost},
};

pub(super) fn exact_minimize<P>(
    cubes: &HashSet<Cube<P>>,
    atoms: &AtomTable<'_, P>,
) -> HashSet<Cube<P>>
where
    P: Hash + Eq + Clone,
{
    let mut on_set = cubes
        .iter()
        .flat_map(|cube| IndexedCube::from_cube(cube, atoms).expand_minterms())
        .collect::<Vec<_>>();
    on_set.sort_unstable();
    on_set.dedup();
    let prime_implicants = prime_implicants(on_set.clone());
    let selected = minimum_cover(&prime_implicants, &on_set);

    absorb(
        selected
            .into_iter()
            .map(|index| prime_implicants[index].to_cube(atoms))
            .collect(),
    )
}

fn prime_implicants(mut current: Vec<IndexedCube>) -> Vec<IndexedCube> {
    let mut prime_implicants = Vec::new();

    while !current.is_empty() {
        let mut combined = vec![false; current.len()];
        let mut next = Vec::new();

        for i in 0..current.len() {
            for j in i + 1..current.len() {
                if let Some(cube) = current[i].combine(&current[j]) {
                    combined[i] = true;
                    combined[j] = true;
                    next.push(cube);
                }
            }
        }

        for (used, cube) in combined.into_iter().zip(current) {
            if !used {
                prime_implicants.push(cube);
            }
        }

        // Each round removes one literal, so only identical cubes subsume each other.
        next.sort_unstable();
        next.dedup();
        current = next;
    }

    prime_implicants.sort_by(|lhs, rhs| lhs.sort_key().cmp(&rhs.sort_key()));
    prime_implicants.dedup();
    prime_implicants
}

fn minimum_cover(prime_implicants: &[IndexedCube], on_set: &[IndexedCube]) -> BTreeSet<usize> {
    let coverage = on_set
        .iter()
        .map(|cube| {
            prime_implicants
                .iter()
                .enumerate()
                .filter_map(|(index, implicant)| implicant.subsumes(cube).then_some(index))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    let mut selected = BTreeSet::new();
    for options in &coverage {
        if let &[only] = options.as_slice() {
            selected.insert(only);
        }
    }

    let mut products = vec![BTreeSet::new()];
    for options in coverage {
        if options.iter().any(|index| selected.contains(index)) {
            continue;
        }
        let candidates = products
            .iter()
            .cartesian_product(options.iter().copied())
            .map(|(product, option)| {
                let mut candidate = product.clone();
                candidate.insert(option);
                candidate
            });
        products = reduce_products(candidates, prime_implicants);
    }

    if let Some(best) = products.into_iter().next() {
        selected.extend(best);
    }
    selected
}

/// Return minimal products in ascending cost order.
fn reduce_products(
    products: impl Iterator<Item = BTreeSet<usize>>,
    prime_implicants: &[IndexedCube],
) -> Vec<BTreeSet<usize>> {
    let mut reduced: Vec<BTreeSet<usize>> = Vec::new();
    for product in products.sorted_by(|lhs, rhs| {
        cover_cost(lhs, prime_implicants).cmp(&cover_cost(rhs, prime_implicants))
    }) {
        // A strict subset always costs less and therefore comes first.
        if !reduced.iter().any(|existing| existing.is_subset(&product)) {
            reduced.push(product);
        }
    }
    reduced
}
