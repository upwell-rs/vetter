use std::error::Error;

use super::*;

/// A container failure, with a marker the tests look for.
#[derive(Debug)]
struct ContainerDown;

impl fmt::Display for ContainerDown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("container-marker")
    }
}

impl Error for ContainerDown {}

/// A validator that ran and failed, with a marker the tests look for.
#[derive(Debug)]
struct CatalogueDown;

impl fmt::Display for CatalogueDown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("catalogue-marker")
    }
}

impl Error for CatalogueDown {}

/// Walks `error` and its sources, outermost first, as their `Display` text.
fn chain(error: &(dyn Error + 'static)) -> Vec<String> {
    let mut lines = vec![error.to_string()];
    let mut next = error.source();

    while let Some(source) = next {
        lines.push(source.to_string());
        next = source.source();
    }

    lines
}

#[test]
fn unresolved_chain_ends_at_the_containers_error() {
    let cause: Cause<CatalogueDown> =
        Cause::Unresolved(ResolveError::of::<CatalogueDown>().with_source(ContainerDown));

    let lines = chain(&cause);

    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("could not be resolved"));
    assert!(lines[0].contains("CatalogueDown"));
    assert_eq!(lines[1], "container-marker");
}

#[test]
fn unresolved_without_a_source_ends_at_the_resolve_error() {
    let cause: Cause<CatalogueDown> = Cause::Unresolved(ResolveError::of::<CatalogueDown>());

    let lines = chain(&cause);

    assert_eq!(lines.len(), 1);
    assert!(lines[0].contains("could not be resolved"));
}

#[test]
fn failed_displays_the_validators_error_once() {
    let cause = Cause::Failed(CatalogueDown);

    let lines = chain(&cause);

    assert_eq!(lines, ["catalogue-marker"]);
}

#[test]
fn failed_chain_continues_with_the_validators_source() {
    let cause = Cause::Failed(ResolveError::of::<CatalogueDown>().with_source(ContainerDown));

    let lines = chain(&cause);

    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("could not be resolved"));
    assert_eq!(lines[1], "container-marker");
}

#[test]
fn debug_and_unresolved_display_never_print_the_inner_errors() {
    let unresolved: Cause<CatalogueDown> =
        Cause::Unresolved(ResolveError::of::<CatalogueDown>().with_source(ContainerDown));
    let failed = Cause::Failed(CatalogueDown);
    let resolve = ResolveError::of::<CatalogueDown>().with_source(ContainerDown);

    for text in [
        unresolved.to_string(),
        format!("{unresolved:?}"),
        format!("{failed:?}"),
        resolve.to_string(),
        format!("{resolve:?}"),
    ] {
        assert!(!text.contains("marker"), "leaked: {text}");
    }
}

#[test]
fn resolve_error_names_its_validator() {
    let error = ResolveError::of::<CatalogueDown>();

    assert!(error.validator().ends_with("CatalogueDown"));
}
