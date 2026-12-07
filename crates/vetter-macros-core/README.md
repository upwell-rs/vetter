# vetter-macros-core

The expansion logic behind the derives of [vetter](https://crates.io/crates/vetter), as
`proc_macro2` functions: parsing a `#[validate]` container into a model, and expanding it into the
`Validate`, `RuleTable` and code-type impls. It is a separate crate so another proc-macro crate
can reuse it. Most users want `vetter` instead.

Its public types expose `syn` types, so a consumer must use the same `syn` major version.

## Features

- `regex`: rejects a `pattern` that is not a valid regular expression at compile time, parsing
  it with `regex-syntax`. vetter's own `regex` feature turns it on.

## License

Licensed under either of Apache License 2.0 or MIT license, at your option.
