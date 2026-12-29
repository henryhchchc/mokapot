//! Class inheritance and interface implementation in a resolution context.

use std::collections::{HashMap, HashSet};

use super::ResolutionContext;
use crate::types::class_name::ClassName;

#[derive(Debug, Default)]
struct Node<'ctx> {
    is_interface: bool,
    parents: Vec<&'ctx ClassName>,
    children: Vec<&'ctx ClassName>,
}

/// A graph of declared superclass and interface relationships.
///
/// Edges point from a type to its direct supertypes. Interfaces have no
/// superclass here, even though their class files name `java/lang/Object`.
/// Traversal includes unresolved parents and stops there. Transitive queries
/// yield each reachable name once, excluding the starting type even on cyclic
/// input. Iteration order is unspecified.
#[derive(Debug)]
pub struct TypeHierarchy<'ctx> {
    nodes: HashMap<&'ctx ClassName, Node<'ctx>>,
}

impl<'ctx> TypeHierarchy<'ctx> {
    /// Indexes the classes and interfaces in `context`, borrowing their names.
    #[must_use]
    pub fn new(context: &'ctx ResolutionContext) -> Self {
        let mut hierarchy = Self {
            nodes: HashMap::with_capacity(context.classes().len()),
        };
        for class in context.classes() {
            let name = class.name();
            hierarchy.nodes.entry(name).or_default().is_interface = class.is_interface();
            if !class.is_interface()
                && let Some(parent) = class.super_class()
            {
                hierarchy.add_edge(name, parent, false);
            }
            for interface in class.interfaces() {
                hierarchy.add_edge(name, interface, true);
            }
        }
        hierarchy
    }

    fn add_edge(&mut self, child: &'ctx ClassName, parent: &'ctx ClassName, is_interface: bool) {
        self.nodes.entry(child).or_default().parents.push(parent);
        // Infer the kind of unresolved parents from the referring declaration.
        self.nodes
            .entry(parent)
            .or_insert_with(|| Node {
                is_interface,
                ..Node::default()
            })
            .children
            .push(child);
    }

    /// Returns the declared superclass and direct interfaces of a type.
    #[must_use]
    pub fn direct_supertypes(&self, name: &ClassName) -> &[&'ctx ClassName] {
        self.nodes.get(name).map_or(&[], |node| &node.parents)
    }

    /// Returns direct subclasses, subinterfaces, and implementing classes.
    #[must_use]
    pub fn direct_subtypes(&self, name: &ClassName) -> &[&'ctx ClassName] {
        self.nodes.get(name).map_or(&[], |node| &node.children)
    }

    fn walk<'a>(
        &'a self,
        name: &ClassName,
        adjacent: impl Fn(&'a Node<'ctx>) -> &'a [&'ctx ClassName],
    ) -> impl Iterator<Item = &'ctx ClassName> {
        let mut pending = Vec::new();
        let mut seen = HashSet::new();
        if let Some((&root, node)) = self.nodes.get_key_value(name) {
            seen.insert(root);
            pending.extend_from_slice(adjacent(node));
        }
        std::iter::from_fn(move || {
            while let Some(next) = pending.pop() {
                if seen.insert(next) {
                    pending.extend_from_slice(adjacent(&self.nodes[next]));
                    return Some(next);
                }
            }
            None
        })
    }

    /// Visits all superclass and interface ancestors.
    pub fn supertypes(&self, name: &ClassName) -> impl Iterator<Item = &'ctx ClassName> {
        self.walk(name, |node| &node.parents)
    }

    /// Visits all descendants, including subinterfaces and implementing classes.
    pub fn subtypes(&self, name: &ClassName) -> impl Iterator<Item = &'ctx ClassName> {
        self.walk(name, |node| &node.children)
    }

    /// Visits all superclasses of a class.
    pub fn super_classes(&self, name: &ClassName) -> impl Iterator<Item = &'ctx ClassName> {
        // A superclass, when present, precedes the declared interfaces.
        self.walk(name, |node| match node.parents.as_slice() {
            [first, ..] if !self.nodes[*first].is_interface => std::slice::from_ref(first),
            _ => &[],
        })
    }

    /// Visits all subclasses of a class.
    pub fn subclasses(&self, name: &ClassName) -> impl Iterator<Item = &'ctx ClassName> {
        self.nodes
            .get(name)
            .filter(|node| !node.is_interface)
            .into_iter()
            .flat_map(move |_| self.subtypes(name))
    }

    /// Visits all interfaces declared or inherited through classes and interfaces.
    pub fn implemented_interfaces(
        &self,
        name: &ClassName,
    ) -> impl Iterator<Item = &'ctx ClassName> {
        self.supertypes(name)
            .filter(|parent| self.nodes[*parent].is_interface)
    }

    /// Visits classes implementing an interface, including through inheritance.
    pub fn implementers(&self, name: &ClassName) -> impl Iterator<Item = &'ctx ClassName> {
        self.nodes
            .get(name)
            .filter(|node| node.is_interface)
            .into_iter()
            .flat_map(move |_| self.subtypes(name))
            .filter(|child| !self.nodes[*child].is_interface)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traversal_excludes_the_root_and_stops_on_cycles() {
        let [a, b, c] = ["A", "B", "C"].map(|name| name.parse().unwrap());
        let mut hierarchy = TypeHierarchy {
            nodes: HashMap::new(),
        };
        hierarchy.add_edge(&a, &b, false);
        hierarchy.add_edge(&b, &c, false);
        hierarchy.add_edge(&c, &b, false);
        assert_eq!(hierarchy.super_classes(&a).collect::<Vec<_>>(), [&b, &c]);
        assert_eq!(hierarchy.super_classes(&b).collect::<Vec<_>>(), [&c]);
    }
}
