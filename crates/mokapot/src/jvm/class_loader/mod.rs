//! Discovering and loading classes.

use std::{collections::HashSet, ops::Deref};

use super::Class;
use crate::{intrinsics::Cache, types::class_name::ClassName};

/// A class loader that can load classes from a list of class paths.
#[derive(Debug)]
pub struct ClassLoader<P> {
    class_path: Vec<P>,
}

/// An error that can occur while loading a class.
#[derive(thiserror::Error, Debug)]
pub enum Error {
    /// The class could not be found.
    #[error("Class not found: {0}")]
    NotFound(ClassName),
    /// Error occurred while parsing the class bytes.
    #[error("Error parsing class bytes: {0}")]
    Malformed(#[from] super::errors::ParseError),
    /// Error occurred while reading the class bytes or locating the class file.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    /// Other error occurred.
    #[error("Cause: {0}")]
    Other(#[from] Box<dyn std::error::Error + Send + Sync>),
}

/// A class path that can be searched for class files.
pub trait ClassPath {
    /// Reads the class file bytes of a class by its name in JVM internal form.
    ///
    /// # Errors
    /// Returns [`Error::NotFound`] if this class path does not contain the class.
    fn read_class(&self, class_name: &ClassName) -> Result<Vec<u8>, Error>;
}

/// A class path that can enumerate its class names.
pub trait ClassNames {
    /// Lists all classes.
    ///
    /// # Errors
    /// Returns an error if the class path cannot be enumerated.
    fn class_names(&self) -> Result<HashSet<ClassName>, Error>;
}

impl<T> ClassPath for T
where
    T: Deref,
    <T as Deref>::Target: ClassPath,
{
    fn read_class(&self, class_name: &ClassName) -> Result<Vec<u8>, Error> {
        self.deref().read_class(class_name)
    }
}

impl<P> ClassLoader<P> {
    /// Loads a class from the first class path that contains it.
    ///
    /// # Errors
    /// See [`Error`].
    pub fn load_class(&self, class_name: &ClassName) -> Result<Class, Error>
    where
        P: ClassPath,
    {
        for class_path in &self.class_path {
            match class_path.read_class(class_name) {
                Ok(bytes) => return Ok(Class::from_bytes(&bytes)?),
                Err(Error::NotFound(_)) => {}
                Err(err) => return Err(err),
            }
        }
        Err(Error::NotFound(class_name.clone()))
    }

    /// Create a new class loader with the given class paths.
    #[must_use]
    pub fn new<C: IntoIterator<Item = P>>(class_path: C) -> Self {
        let class_path = class_path.into_iter().collect();
        Self { class_path }
    }

    /// Convert this class loader into a [`CachingClassLoader`].
    #[must_use]
    #[deprecated(since = "0.12.0", note = "Use `CachingClassLoader::from` instead")]
    pub fn into_cached(self) -> CachingClassLoader<P> {
        CachingClassLoader::from(self)
    }
}

pub mod class_paths;

/// A class loader that caches loaded classes.
#[derive(Debug)]
#[allow(
    clippy::module_name_repetitions,
    reason = "The type disambiguates the loading strategy from `ClassLoader`."
)]
pub struct CachingClassLoader<P> {
    class_loader: ClassLoader<P>,
    cache: Cache<ClassName, Class>,
}

impl<P> CachingClassLoader<P> {
    /// Loads a class from the class loader's cache, or loads it from the class loader if it is
    /// not.
    ///
    /// # Errors
    /// See [`Error`].
    pub fn load_class(&self, class_name: &ClassName) -> Result<&Class, Error>
    where
        P: ClassPath,
    {
        self.cache
            .get_or_try_put(class_name, |it| self.class_loader.load_class(it))
    }
}

impl<P> From<ClassLoader<P>> for CachingClassLoader<P> {
    fn from(class_loader: ClassLoader<P>) -> Self {
        Self {
            class_loader,
            cache: Cache::new(),
        }
    }
}

#[cfg(test)]
mod tests;
