# vetter-macros

The `#[derive(Validate)]` and `#[derive(Code)]` proc macros for
[vetter](https://crates.io/crates/vetter). Use them through `vetter`, which re-exports them behind
its default `derive` feature; generated code names `::vetter`, or the path given by
`#[validate(crate = ...)]`.

This crate is a thin shell: the expansion logic lives in `vetter-macros-core`.

## Features

- `regex`: rejects a `pattern` that is not a valid regular expression at compile time, through
  `vetter-macros-core`'s `regex` feature, which parses it with `regex-syntax`. vetter's own
  `regex` feature turns it on.

## License

Licensed under either of Apache License 2.0 or MIT license, at your option.
