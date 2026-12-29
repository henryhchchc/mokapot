use crate::types::class_name::ClassName;

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::ir::test::prelude::object_class_bytes;

#[test]
fn loader_exhausts_class_paths_after_not_found() {
    struct Missing<'a>(&'a AtomicUsize);
    impl ClassPath for Missing<'_> {
        fn read_class(&self, name: &ClassName) -> Result<Vec<u8>, Error> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Err(Error::NotFound(name.clone()))
        }
    }
    let missing_calls = AtomicUsize::new(0);
    let second_calls = AtomicUsize::new(0);
    let loader = ClassLoader::new(vec![
        Box::new(Missing(&missing_calls)) as Box<dyn ClassPath>,
        Box::new(Missing(&second_calls)),
    ]);
    let name = "org/mokapot/test/MyClass".parse().unwrap();
    assert!(matches!(loader.load_class(&name), Err(Error::NotFound(missing)) if missing == name));
    assert_eq!(missing_calls.load(Ordering::Relaxed), 1);
    assert_eq!(second_calls.load(Ordering::Relaxed), 1);
}

#[test]
fn loader_propagates_non_not_found_errors() {
    struct Failure;
    impl ClassPath for Failure {
        fn read_class(&self, _: &ClassName) -> Result<Vec<u8>, Error> {
            Err(Error::Other("failure".into()))
        }
    }
    let later_calls = AtomicUsize::new(0);
    let loader = ClassLoader::new(vec![
        Box::new(Failure) as Box<dyn ClassPath>,
        Box::new(MockClassPath {
            counter: &later_calls,
        }),
    ]);
    let error = loader
        .load_class(&"org/mokapot/test/MyClass".parse().unwrap())
        .unwrap_err();
    assert!(matches!(error, Error::Other(_)));
    assert_eq!(later_calls.load(Ordering::Relaxed), 0);
}

struct MockClassPath<'a> {
    counter: &'a AtomicUsize,
}

impl ClassPath for MockClassPath<'_> {
    fn read_class(&self, _: &ClassName) -> Result<Vec<u8>, Error> {
        self.counter.fetch_add(1, Ordering::Relaxed);
        Ok(object_class_bytes())
    }
}

#[test]
fn loader_rejects_mismatched_declared_name() {
    let counter = AtomicUsize::new(0);
    let loader = ClassLoader::new([MockClassPath { counter: &counter }]);
    let name = "example/Other".parse().unwrap();
    assert!(matches!(
        loader.load_class(&name),
        Err(Error::WrongName { expected, actual }) if expected == name && actual == "java/lang/Object"
    ));
}
