# vetter

Typed, declarative validation with static dispatch and no allocation on success. Rules are
attributes on types that expand to direct comparisons, and errors follow the style of
`std::io::Error`: a small kind to match on, plus a path and a constraint to display. An error never
contains or prints the validated value.

```rust
use vetter::{Validate, ValidateExt};

#[derive(Validate)]
struct Server {
    #[validate(length(min = 1, max = 253))]
    host: String,
    #[validate(range(min = 1, max = 65535))]
    port: u16,
}

let server = Server { host: String::new(), port: 8080 };
let error = server.validate().expect_err("the host is empty");

assert_eq!(error.path().to_string(), "host");
```

`validate()` stops at the first violation; `validate_all()` collects every one. Nested structs,
`Option`, sequences and maps report their position, such as `servers.web.port` or `items[3].name`.

[`examples/order.rs`](https://github.com/upwell-rs/vetter/blob/master/examples/order.rs) walks through the rest on a shop's order form: custom
codes to match on, and validators that check against state the caller holds, such as a catalogue.
Run it with `cargo run --example order`.

## Features

- `derive` (default): `#[derive(Validate)]` and `#[derive(Code)]`, through `vetter-macros`.
- `regex`: the `pattern` rule, through the `regex` crate. A pattern matches the whole value, and
  the derive rejects an invalid one at compile time. A pattern past the `regex` crate's size limit
  is not caught there and panics on first use.
- `async`: `AsyncValidator` and `ValidateAsync`. It pulls in no runtime.

Features only add API: enabling one never changes an existing signature or behaviour.

## License

Licensed under either of Apache License 2.0 or MIT license, at your option.
