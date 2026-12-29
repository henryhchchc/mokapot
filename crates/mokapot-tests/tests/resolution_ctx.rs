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

#[test]
fn inherited_interfaces_and_unresolved_parents() {
    use mokapot::analysis::TypeHierarchy;
    use mokapot::types::class_name::ClassName;
    use std::collections::HashSet;

    let context = ResolutionContext::builder()
        .application_path(DirectoryClassPath::new(support::classes_dir()))
        .build()
        .unwrap();
    let hierarchy = TypeHierarchy::new(&context);
    let [base, child, both, left, right] = ["Base", "Child", "Both", "Left", "Right"].map(|name| {
        format!("org/mokapot/test/Hierarchy${name}")
            .parse::<ClassName>()
            .unwrap()
    });
    let closeable = "java/io/Closeable".parse().unwrap();
    let object = "java/lang/Object".parse().unwrap();

    assert_eq!(hierarchy.direct_supertypes(&child), [&base]);
    assert_eq!(hierarchy.direct_subtypes(&both), [&base]);
    assert_eq!(hierarchy.direct_supertypes(&both), [&left, &right]);
    assert_eq!(
        hierarchy.super_classes(&child).collect::<Vec<_>>(),
        [&base, &object]
    );
    assert_eq!(hierarchy.subclasses(&base).collect::<Vec<_>>(), [&child]);
    let interfaces = hierarchy.implemented_interfaces(&child).collect::<Vec<_>>();
    assert_eq!(interfaces.len(), 4);
    assert_eq!(
        HashSet::from_iter(interfaces),
        HashSet::from([&both, &left, &right, &closeable])
    );
    assert_eq!(
        hierarchy.implementers(&left).collect::<HashSet<_>>(),
        HashSet::from([&base, &child])
    );
    assert!(hierarchy.subtypes(&closeable).any(|name| name == &child));
    assert_eq!(hierarchy.direct_supertypes(&closeable).len(), 0);
}
