//! Tests for resolving compiled Java fixtures.

#![cfg(java_fixture_tests)]
#![allow(missing_docs)]

use mokapot::{
    analysis::{ClassOrigin, ResolutionContext},
    jvm::class_loader::class_paths::DirectoryClassPath,
};

mod support;

#[test]
fn resolve_internal_names_without_requiring_dependencies() {
    let classes = DirectoryClassPath::new(support::classes_dir());
    let context = ResolutionContext::builder()
        .application_path(classes)
        .build()
        .unwrap();
    let name = "org/mokapot/test/Anno$Middle$Inner".parse().unwrap();
    let class = context.resolve_class(&name).unwrap();
    assert_eq!(class.name(), &name);
    assert_eq!(context.origin(&name), Some(ClassOrigin::Application));
    assert!(
        context
            .resolve_class(class.super_class().unwrap())
            .is_none()
    );
}

#[cfg(feature = "jar")]
#[test]
fn first_path_determines_classification() {
    use mokapot::jvm::class_loader::class_paths::JarClassPath;

    let libraries = [JarClassPath::new(support::jar_path())];
    let applications = [DirectoryClassPath::new(support::classes_dir())];
    let context = ResolutionContext::builder()
        .library_paths(&libraries)
        .application_paths(&applications)
        .build()
        .unwrap();
    let name = "org/mokapot/test/MyClass".parse().unwrap();
    assert_eq!(context.origin(&name), Some(ClassOrigin::Library));
    assert_eq!(context.application_classes().count(), 0);
    assert_eq!(context.library_classes().count(), context.classes().len());
}

#[cfg(feature = "petgraph")]
#[test]
fn interfaces_impl() {
    use mokapot::analysis::InterfaceImplHierarchy;

    let classes = DirectoryClassPath::new(support::classes_dir());
    let context = ResolutionContext::builder()
        .application_path(classes)
        .build()
        .unwrap();
    let hierarchy = InterfaceImplHierarchy::from_classes(context.classes());
    let my_class = "org/mokapot/test/MyClass".parse().unwrap();
    let implements = hierarchy.implemented_interfaces(&my_class);
    assert!(implements.contains(&"java/io/Closeable".parse().unwrap()));
}
