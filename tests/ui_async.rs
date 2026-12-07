//! Compile-fail cases for misuses that only the `async` feature can reject.
//!
//! Like `tests/ui.rs`, they run on the pinned MSRV toolchain alone, as `just ui` and the CI MSRV
//! job do; everywhere else they are ignored.

#![cfg(all(feature = "derive", feature = "async", not(feature = "regex")))]

#[test]
#[ignore = "pinned to the MSRV toolchain: run `just ui`"]
fn async_misuse_is_rejected() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui-async/*.rs");
}
