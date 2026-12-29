//! APIs for static analysis.

pub mod fixed_point;
pub mod path_condition;
mod resolution;
pub mod type_hierarchy;

pub use resolution::{ClassOrigin, InitError, ResolutionContext, ResolutionContextBuilder};
pub use type_hierarchy::{ClassHierarchy, InterfaceImplHierarchy};
