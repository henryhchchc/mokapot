//! Discovering and loading classes.

use std::{collections::HashSet, ops::Deref};

use super::Class;
use crate::types::class_name::ClassName;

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
    /// The class file declares a different name from the requested one.
    #[error("expected class {expected}, found {actual}")]
    WrongName {
        /// The name requested from the class path.
        expected: ClassName,
        /// The name declared in the class file.
        actual: ClassName,
    },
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
pub trait ClassNames: ClassPath {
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

impl<T: Deref<Target: ClassNames>> ClassNames for T {
    fn class_names(&self) -> Result<HashSet<ClassName>, Error> {
        self.deref().class_names()
    }
}

impl<P: ClassPath> ClassLoader<P> {
    pub(crate) fn load_from(path: &P, name: &ClassName) -> Result<Class, Error> {
        let class = Class::from_bytes(&path.read_class(name)?)?;
        if class.name() != name {
            return Err(Error::WrongName {
                expected: name.clone(),
                actual: class.name().clone(),
            });
        }
        Ok(class)
    }

    /// Loads a class from the first class path that contains it.
    ///
    /// # Errors
    /// See [`Error`].
    pub fn load_class(&self, class_name: &ClassName) -> Result<Class, Error> {
        for path in &self.class_path {
            match Self::load_from(path, class_name) {
                Err(Error::NotFound(_)) => {}
                result => return result,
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
}

pub mod class_paths;

#[cfg(test)]
mod tests;
