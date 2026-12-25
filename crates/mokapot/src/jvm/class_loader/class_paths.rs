//! Implementations of [`ClassPath`].

use std::{
    collections::HashSet,
    io::{self, ErrorKind},
    path::PathBuf,
};
#[cfg(feature = "jar")]
use std::{
    fs::File,
    io::{BufReader, Read},
};

#[cfg(feature = "jar")]
use zip::{ZipArchive, result::ZipError};

use super::{ClassNames, ClassPath, Error};
use crate::types::class_name::ClassName;

/// A placeholder for an empty collection of class paths. See [`NopClassPath::EMPTY`].
#[derive(Debug)]
pub struct NopClassPath;

impl NopClassPath {
    /// An empty class path.
    pub const EMPTY: [NopClassPath; 0] = [];
}

impl ClassPath for NopClassPath {
    fn read_class(&self, class_name: &ClassName) -> Result<Vec<u8>, Error> {
        Err(Error::NotFound(class_name.clone()))
    }
}

impl ClassNames for NopClassPath {
    fn class_names(&self) -> Result<HashSet<ClassName>, Error> {
        Ok(HashSet::new())
    }
}

/// A class path that searches for classes in a directory.
#[derive(Debug)]
pub struct DirectoryClassPath {
    directory: PathBuf,
}

impl ClassPath for DirectoryClassPath {
    fn read_class(&self, class_name: &ClassName) -> Result<Vec<u8>, Error> {
        let name = class_name
            .as_java_str()
            .to_str()
            .map_err(|error| io::Error::new(ErrorKind::InvalidInput, error))?;
        let class_file_path = self.directory.join(&*name).with_extension("class");
        std::fs::read(class_file_path).map_err(|error| match error.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory => Error::NotFound(class_name.clone()),
            _ => Error::Io(error),
        })
    }
}

impl DirectoryClassPath {
    /// Create a new directory class path.
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }
}

impl ClassNames for DirectoryClassPath {
    fn class_names(&self) -> Result<HashSet<ClassName>, Error> {
        let mut names = HashSet::new();
        for entry in walkdir::WalkDir::new(&self.directory) {
            let entry = entry.map_err(|error| Error::Other(Box::new(error)))?;
            if entry.path().extension().is_none_or(|ext| ext != "class") {
                continue;
            }
            let relative = entry
                .path()
                .strip_prefix(&self.directory)
                .map_err(|error| Error::Other(Box::new(error)))?
                .with_extension("");
            let name = relative.to_str().ok_or_else(|| {
                io::Error::new(ErrorKind::InvalidData, "class path is not valid UTF-8")
            })?;
            if let Ok(name) = name.parse() {
                names.insert(name);
            }
        }
        Ok(names)
    }
}

/// A class path that searches for classes in a JAR file.
#[derive(Debug)]
#[cfg(feature = "jar")]
pub struct JarClassPath {
    jar_file: PathBuf,
}

#[cfg(feature = "jar")]
impl JarClassPath {
    /// Create a new JAR class path.
    pub fn new(jar_file: impl Into<PathBuf>) -> Self {
        Self {
            jar_file: jar_file.into(),
        }
    }

    fn open(&self) -> Result<ZipArchive<BufReader<File>>, Error> {
        let reader = BufReader::new(File::open(&self.jar_file)?);
        ZipArchive::new(reader).map_err(|error| match error {
            ZipError::Io(error) => Error::Io(error),
            error => Error::Other(Box::new(error)),
        })
    }
}

#[cfg(feature = "jar")]
impl ClassPath for JarClassPath {
    fn read_class(&self, class_name: &ClassName) -> Result<Vec<u8>, Error> {
        let name = class_name
            .as_java_str()
            .to_str()
            .map_err(|error| io::Error::new(ErrorKind::InvalidInput, error))?;
        let mut jar_archive = self.open()?;
        let mut class_file =
            jar_archive
                .by_name(&format!("{name}.class"))
                .map_err(|e| match e {
                    ZipError::FileNotFound => Error::NotFound(class_name.clone()),
                    ZipError::Io(io_err) => Error::Io(io_err),
                    e => Error::Other(Box::new(e)),
                })?;
        let mut bytes = Vec::new();
        class_file.read_to_end(&mut bytes)?;
        Ok(bytes)
    }
}

#[cfg(feature = "jar")]
impl ClassNames for JarClassPath {
    fn class_names(&self) -> Result<HashSet<ClassName>, Error> {
        let jar_archive = self.open()?;
        let mut names = HashSet::new();
        for name in jar_archive.file_names() {
            let name = name.map_err(|error| Error::Other(Box::new(error)))?;
            if let Some(name) = name.strip_suffix(".class")
                && let Ok(name) = name.parse()
            {
                names.insert(name);
            }
        }
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_class_path_reports_absent_class() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let class = "org/pkg/MyAbsentClass".parse().unwrap();
        for path in [root.join("Cargo.toml"), root] {
            let result = DirectoryClassPath::new(path).read_class(&class);
            assert!(matches!(result, Err(Error::NotFound(name)) if name == class));
        }
    }

    #[cfg(feature = "jar")]
    #[test]
    fn jar_class_path_rejects_non_jar_file() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
        let result =
            JarClassPath::new(path).read_class(&"org/mokapot/test/MyClass".parse().unwrap());
        assert!(matches!(result, Err(Error::Other(_))));
    }
}
