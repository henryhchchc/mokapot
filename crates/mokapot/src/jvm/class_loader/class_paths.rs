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
    sync::Mutex,
};

#[cfg(feature = "jar")]
use zip::{ZipArchive, result::ZipError};

use super::{ClassNames, ClassPath, Error};
use crate::types::class_name::ClassName;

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
            #[cfg(windows)]
            let name = &name.replace('\\', "/");
            if let Some(name) = class_name(name) {
                names.insert(name);
            }
        }
        Ok(names)
    }
}

// A multi-release JAR can provide several versions of the same class.
// We expose only base entries, also when the archive has been extracted.
fn class_name(name: &str) -> Option<ClassName> {
    if name.starts_with("META-INF/versions/") {
        return None;
    }
    name.parse().ok()
}

#[cfg(feature = "jar")]
type Archive = ZipArchive<BufReader<File>>;

/// A class path that searches the base entries of a JAR file.
///
/// The first successful open retains the archive for the lifetime of this path.
#[derive(Debug)]
#[cfg(feature = "jar")]
pub struct JarClassPath {
    jar_file: PathBuf,
    archive: Mutex<Option<Archive>>,
}

#[cfg(feature = "jar")]
impl JarClassPath {
    /// Create a new JAR class path.
    pub fn new(jar_file: impl Into<PathBuf>) -> Self {
        Self {
            jar_file: jar_file.into(),
            archive: Mutex::new(None),
        }
    }

    fn with_archive<T>(
        &self,
        read: impl FnOnce(&mut Archive) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut archive = self
            .archive
            .lock()
            .map_err(|_| io::Error::other("JAR lock poisoned"))?;
        let archive = if let Some(archive) = &mut *archive {
            archive
        } else {
            let reader = BufReader::new(File::open(&self.jar_file)?);
            let opened = ZipArchive::new(reader).map_err(|error| match error {
                ZipError::Io(error) => Error::Io(error),
                error => Error::Other(Box::new(error)),
            })?;
            archive.insert(opened)
        };
        read(archive)
    }
}

#[cfg(feature = "jar")]
impl ClassPath for JarClassPath {
    fn read_class(&self, class_name: &ClassName) -> Result<Vec<u8>, Error> {
        let name = class_name
            .as_java_str()
            .to_str()
            .map_err(|error| io::Error::new(ErrorKind::InvalidInput, error))?;
        self.with_archive(|archive| {
            let mut class_file =
                archive
                    .by_name(&format!("{name}.class"))
                    .map_err(|e| match e {
                        ZipError::FileNotFound => Error::NotFound(class_name.clone()),
                        ZipError::Io(io_err) => Error::Io(io_err),
                        e => Error::Other(Box::new(e)),
                    })?;
            let mut bytes = Vec::new();
            class_file.read_to_end(&mut bytes)?;
            Ok(bytes)
        })
    }
}

#[cfg(feature = "jar")]
impl ClassNames for JarClassPath {
    fn class_names(&self) -> Result<HashSet<ClassName>, Error> {
        self.with_archive(|archive| {
            let mut names = HashSet::new();
            for name in archive.file_names() {
                let name = name.map_err(|error| Error::Other(Box::new(error)))?;
                if let Some(name) = name.strip_suffix(".class").and_then(class_name) {
                    names.insert(name);
                }
            }
            Ok(names)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versioned_entries_are_not_separate_classes() {
        assert!(class_name("META-INF/versions/17/example/Foo").is_none());
    }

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
