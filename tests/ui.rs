//! Compile-fail cases for every misuse the derives reject, with the default `derive` feature.
//!
//! The expected messages depend on `async` and `regex` being off, so the cases run only then.
//! Compiler output changes between releases, so they run on the pinned MSRV toolchain alone, as
//! `just ui` and the CI MSRV job do; everywhere else they are ignored.

#![cfg(all(feature = "derive", not(feature = "async"), not(feature = "regex")))]

#[test]
#[ignore = "pinned to the MSRV toolchain: run `just ui`"]
fn misuse_is_rejected() {
    let cases = trybuild::TestCases::new();

    cases.compile_fail("tests/ui/*.rs");
}
