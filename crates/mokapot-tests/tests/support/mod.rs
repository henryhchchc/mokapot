#![allow(
    dead_code,
    reason = "each integration target uses different fixture helpers"
)]

use std::{fs, path::PathBuf};

fn output_dir() -> PathBuf {
    PathBuf::from(env!("OUT_DIR")).join("mokapot")
}

pub fn classes_dir() -> PathBuf {
    let path = output_dir().join("java_classes");
    assert!(
        path.is_dir(),
        "Java fixture classes are missing: {}",
        path.display()
    );
    path
}

pub fn class_bytes(name: &str) -> Vec<u8> {
    let path = classes_dir().join(format!("{name}.class"));
    fs::read(&path).unwrap_or_else(|error| panic!("Cannot read {}: {error}", path.display()))
}

#[cfg(feature = "jar")]
pub fn jar_path() -> PathBuf {
    let path = output_dir().join("test_classes.jar");
    assert!(
        path.is_file(),
        "Java fixture JAR is missing: {}",
        path.display()
    );
    path
}
