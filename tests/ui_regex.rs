//! Compile-fail cases for the `regex` feature: an invalid `pattern` is rejected at compile time,
//! which needs the chain `vetter/regex` → `vetter-macros/regex` → `vetter-macros-core/regex`.
//!
//! Like `tests/ui.rs`, they run on the pinned MSRV toolchain alone, as `just ui` and the CI MSRV
//! job do, package-scoped so that only that chain enables the check; everywhere else they are
//! ignored.

#![cfg(all(feature = "derive", feature = "regex", not(feature = "async")))]

#[test]
#[ignore = "pinned to the MSRV toolchain: run `just ui`"]
fn invalid_patterns_are_rejected() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui-regex/*.rs");
}
