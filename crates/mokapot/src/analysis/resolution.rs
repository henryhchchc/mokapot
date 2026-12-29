use std::{
    collections::{HashMap, hash_map::Entry},
    fmt,
};

use crate::{
    jvm::{
        Class, ClassLoader,
        class_loader::{ClassNames, Error as ClassPathError},
    },
    types::class_name::ClassName,
};

/// How an analysis classifies classes supplied by a class path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassOrigin {
    /// A class belonging to the application under analysis.
    Application,
    /// A dependency of the application.
    Library,
}

/// An immutable collection of classes in a single namespace.
///
/// Classes are identified by their JVM internal names, such as `java/util/Map$Entry`.
/// The first path containing a name determines both its definition and its origin.
/// Referenced classes can be absent. Each analysis decides how to handle them.
///
/// ```no_run
/// use mokapot::{
///     analysis::{ClassHierarchy, ResolutionContext},
///     jvm::class_loader::class_paths::DirectoryClassPath,
/// };
///
/// let context = ResolutionContext::builder()
///     .application_path(DirectoryClassPath::new("classes"))
///     .library_paths(["dependencies", "platform"].map(DirectoryClassPath::new))
///     .build()?;
/// let hierarchy = ClassHierarchy::from_classes(context.classes());
/// # Ok::<_, mokapot::analysis::InitError>(())
/// ```
#[derive(Debug)]
pub struct ResolutionContext {
    classes: HashMap<ClassName, (ClassOrigin, Class)>,
}

impl ResolutionContext {
    /// Starts with an empty class path.
    pub fn builder<'a>() -> ResolutionContextBuilder<'a> {
        ResolutionContextBuilder::default()
    }

    /// Looks up a class by its JVM internal name.
    #[must_use]
    pub fn resolve_class(&self, name: &ClassName) -> Option<&Class> {
        self.classes.get(name).map(|(_, class)| class)
    }

    /// Returns the classification of the path that supplied the class, if present.
    #[must_use]
    pub fn origin(&self, name: &ClassName) -> Option<ClassOrigin> {
        self.classes.get(name).map(|(origin, _)| *origin)
    }

    /// Iterates over all resolved classes in arbitrary order.
    pub fn classes(&self) -> impl ExactSizeIterator<Item = &Class> {
        self.classes.values().map(|(_, class)| class)
    }

    /// Iterates over application classes in arbitrary order.
    pub fn application_classes(&self) -> impl Iterator<Item = &Class> {
        self.classes_with_origin(ClassOrigin::Application)
    }

    /// Iterates over library classes in arbitrary order.
    pub fn library_classes(&self) -> impl Iterator<Item = &Class> {
        self.classes_with_origin(ClassOrigin::Library)
    }

    fn classes_with_origin(&self, origin: ClassOrigin) -> impl Iterator<Item = &Class> {
        self.classes
            .values()
            .filter_map(move |(kind, class)| (*kind == origin).then_some(class))
    }
}

/// Collects ordered paths for a [`ResolutionContext`].
///
/// Paths are visited in insertion order across both application and library entries.
/// The built context owns the classes and retains no references to the paths.
#[derive(Default)]
#[must_use]
pub struct ResolutionContextBuilder<'a> {
    paths: Vec<(ClassOrigin, Box<dyn ClassNames + 'a>)>,
}

impl fmt::Debug for ResolutionContextBuilder<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolutionContextBuilder")
            .field("path_count", &self.paths.len())
            .finish_non_exhaustive()
    }
}

impl<'a> ResolutionContextBuilder<'a> {
    /// Appends one application class path.
    pub fn application_path(self, path: impl ClassNames + 'a) -> Self {
        self.application_paths([path])
    }

    /// Appends application class paths in iteration order.
    pub fn application_paths(self, paths: impl IntoIterator<Item: ClassNames + 'a>) -> Self {
        self.extend(ClassOrigin::Application, paths)
    }

    /// Appends one library class path.
    pub fn library_path(self, path: impl ClassNames + 'a) -> Self {
        self.library_paths([path])
    }

    /// Appends library class paths in iteration order.
    pub fn library_paths(self, paths: impl IntoIterator<Item: ClassNames + 'a>) -> Self {
        self.extend(ClassOrigin::Library, paths)
    }

    fn extend(
        mut self,
        origin: ClassOrigin,
        paths: impl IntoIterator<Item: ClassNames + 'a>,
    ) -> Self {
        for path in paths {
            self.paths.push((origin, Box::new(path)));
        }
        self
    }

    /// Loads each distinct class from the first path that advertises its name.
    ///
    /// # Errors
    /// Returns [`InitError`] if a path cannot be enumerated or a selected class cannot be loaded.
    pub fn build(self) -> Result<ResolutionContext, InitError> {
        let mut classes = HashMap::new();
        for (origin, path) in self.paths {
            for name in path.class_names().map_err(InitError::Discovery)? {
                if let Entry::Vacant(entry) = classes.entry(name) {
                    let class = ClassLoader::load_from(&path, entry.key()).map_err(|source| {
                        InitError::Load {
                            name: entry.key().clone(),
                            source,
                        }
                    })?;
                    entry.insert((origin, class));
                }
            }
        }
        Ok(ResolutionContext { classes })
    }
}

/// An error that occurs during initialization of a [`ResolutionContext`].
#[derive(Debug, thiserror::Error)]
pub enum InitError {
    /// A class path could not be enumerated.
    #[error("failed to enumerate class path: {0}")]
    Discovery(#[source] ClassPathError),
    /// A discovered class could not be loaded.
    #[error("failed to load class {name}: {source}")]
    Load {
        /// The discovered class name.
        name: ClassName,
        /// The underlying loading error.
        #[source]
        source: ClassPathError,
    },
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::{
        ir::test::prelude::object_class_bytes,
        jvm::class_loader::{ClassPath, class_paths::DirectoryClassPath},
    };

    enum ObjectPath {
        Present,
        Missing,
    }

    impl ClassNames for ObjectPath {
        fn class_names(&self) -> Result<HashSet<ClassName>, ClassPathError> {
            Ok(["java/lang/Object".parse().unwrap()].into())
        }
    }

    impl ClassPath for ObjectPath {
        fn read_class(&self, name: &ClassName) -> Result<Vec<u8>, ClassPathError> {
            match self {
                Self::Present => Ok(object_class_bytes()),
                Self::Missing => Err(ClassPathError::NotFound(name.clone())),
            }
        }
    }

    #[test]
    fn shadowed_definitions_are_not_read() {
        let context = ResolutionContext::builder()
            .application_paths([ObjectPath::Present, ObjectPath::Missing])
            .build()
            .unwrap();
        assert_eq!(context.classes().len(), 1);
    }

    #[test]
    fn selected_class_loading_failure_is_not_masked_by_later_paths() {
        let result = ResolutionContext::builder()
            .application_paths([ObjectPath::Missing, ObjectPath::Present])
            .build();
        assert!(
            matches!(result, Err(InitError::Load { name, source: ClassPathError::NotFound(_) }) if name == "java/lang/Object")
        );
    }

    #[test]
    fn context_reports_discovery_failure() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml/missing");
        let result = ResolutionContext::builder()
            .library_path(DirectoryClassPath::new(path))
            .build();
        assert!(matches!(result, Err(InitError::Discovery(_))));
    }
}
