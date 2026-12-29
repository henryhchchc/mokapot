use std::collections::{HashMap, HashSet};

use super::{InputsByParameter, Substitutions, tarjan::Tarjan};
use crate::{intrinsics::QueuedMap, ir::ValueId};

pub(super) struct ParameterSolver {
    inputs: InputsByParameter,
    substitutions: Substitutions,
    dependents: HashMap<ValueId, HashSet<ValueId>>,
    worklist: QueuedMap<ValueId, ()>,
}

impl ParameterSolver {
    pub(super) fn new(inputs: InputsByParameter) -> Self {
        Self {
            substitutions: Substitutions::with_capacity(inputs.len()),
            inputs,
            dependents: HashMap::new(),
            worklist: QueuedMap::default(),
        }
    }

    /// Finds the final replacements for trivial block parameters.
    pub(super) fn solve(mut self) -> Substitutions {
        self.forward_single_inputs();
        self.build_worklist();
        self.eliminate_acyclic();
        self.eliminate_components();

        let eliminated = self.substitutions.keys().copied().collect::<Vec<_>>();
        for value in eliminated {
            let replacement = canonical(value, &mut self.substitutions);
            self.substitutions.insert(value, replacement);
        }
        self.substitutions
    }

    /// Remove single-input parameters so forwarding chains never enter the worklist.
    fn forward_single_inputs(&mut self) {
        self.inputs.retain(|&parameter, arguments| {
            let &[argument] = arguments.as_slice() else {
                return true;
            };
            let replacement = canonical(argument, &mut self.substitutions);
            assert_ne!(replacement, parameter, "closed parameter cycle");
            self.substitutions.insert(parameter, replacement);
            false
        });
    }

    fn build_worklist(&mut self) {
        for (&parameter, arguments) in &self.inputs {
            self.worklist.insert_or_merge(parameter, (), |(), ()| false);
            for &argument in arguments {
                let dependency = canonical(argument, &mut self.substitutions);
                if dependency != parameter && self.inputs.contains_key(&dependency) {
                    self.dependents
                        .entry(dependency)
                        .or_default()
                        .insert(parameter);
                }
            }
        }
    }

    fn eliminate_acyclic(&mut self) {
        while let Some((parameter, ())) = self.worklist.pop_front() {
            let Some(arguments) = self.inputs.get(&parameter) else {
                continue;
            };
            let mut external = arguments
                .iter()
                .copied()
                .map(|value| canonical(value, &mut self.substitutions))
                .filter(|&value| value != parameter);
            if let Some(replacement) = external.next()
                && external.all(|value| value == replacement)
            {
                self.substitute(parameter, replacement);
            }
        }
    }

    fn eliminate_components(&mut self) {
        // Tarjan visits dependencies first. Substitutions in other components
        // can merge external inputs, but cannot turn them into internal inputs.
        // Every member of a surviving cycle has an input from another member.
        // It either has another internal input or keeps an external one, so
        // there is no need to revisit it individually.
        for component in self.strongly_connected_components() {
            let mut external = component
                .iter()
                .flat_map(|value| &self.inputs[value])
                .map(|&value| canonical(value, &mut self.substitutions))
                .filter(|value| !component.contains(value));
            let replacement = external
                .next()
                .expect("reachable block parameters form a closed cycle");
            if external.all(|value| value == replacement) {
                self.substitutions
                    .extend(component.into_iter().map(|member| (member, replacement)));
            }
        }
    }

    fn substitute(&mut self, parameter: ValueId, replacement: ValueId) {
        self.inputs.remove(&parameter);
        self.substitutions.insert(parameter, replacement);

        let Some(mut affected) = self.dependents.remove(&parameter) else {
            return;
        };
        affected.retain(|dependent| self.inputs.contains_key(dependent));
        for &dependent in &affected {
            self.worklist.insert_or_merge(dependent, (), |(), ()| false);
        }
        // Keep indirect users attached to the current representative. Merging
        // the smaller set into the larger bounds total movement of each user.
        if self.inputs.contains_key(&replacement) && !affected.is_empty() {
            let users = self.dependents.entry(replacement).or_default();
            if affected.len() > users.len() {
                std::mem::swap(users, &mut affected);
            }
            users.extend(affected);
        }
    }

    fn strongly_connected_components(&mut self) -> Vec<HashSet<ValueId>> {
        let adjacency = self
            .inputs
            .iter()
            .map(|(&value, arguments)| {
                let dependencies = arguments
                    .iter()
                    .map(|&argument| canonical(argument, &mut self.substitutions))
                    .filter(|&dependency| {
                        dependency != value && self.inputs.contains_key(&dependency)
                    })
                    .collect();
                (value, dependencies)
            })
            .collect();
        Tarjan::new(adjacency).scc()
    }
}

fn canonical(value: ValueId, substitutions: &mut Substitutions) -> ValueId {
    let mut current = value;
    while let Some(&parent) = substitutions.get(&current) {
        debug_assert_ne!(current, parent, "{current} is remapped to itself");
        let Some(&grandparent) = substitutions.get(&parent) else {
            return parent;
        };
        substitutions.insert(current, grandparent);
        current = grandparent;
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::test::prelude::*;

    #[test]
    fn collapses_a_long_forwarding_chain() {
        const LENGTH: usize = 10_000;
        let values: [ValueId; LENGTH + 1] = ids(0);
        let source = values[0];
        let inputs = values
            .windows(2)
            .map(|pair| (pair[1], vec![pair[0]]))
            .collect();

        let substitutions = ParameterSolver::new(inputs).solve();
        assert_eq!(substitutions.len(), LENGTH);
        assert!(substitutions.values().all(|&value| value == source));
    }

    #[test]
    fn revisits_indirect_dependents_after_a_substitution() {
        let [source, first, second, dependent] = ids(0);
        let inputs = HashMap::from([
            (first, vec![source, source]),
            (second, vec![first]),
            (dependent, vec![second, source]),
        ]);

        let substitutions = ParameterSolver::new(inputs).solve();
        assert_eq!(substitutions[&first], source);
        assert_eq!(substitutions[&second], source);
        assert_eq!(substitutions[&dependent], source);
    }

    #[test]
    fn collapses_a_cycle_and_then_its_dependent() {
        let [source, first, second, dependent] = ids(0);
        let inputs = HashMap::from([
            (first, vec![second, source]),
            (second, vec![first, source]),
            (dependent, vec![first, second]),
        ]);

        let substitutions = ParameterSolver::new(inputs).solve();
        assert_eq!(substitutions.len(), 3);
        assert!(substitutions.values().all(|&value| value == source));
    }

    #[test]
    #[expect(
        clippy::should_panic_without_expect,
        reason = "Panic wording is not a contract"
    )]
    #[should_panic]
    fn rejects_a_closed_parameter_cycle() {
        let [a, b] = ids(0);
        ParameterSolver::new(HashMap::from([(a, vec![b]), (b, vec![a])])).solve();
    }
}
