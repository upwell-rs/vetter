//! The `#[derive(Validate)]` and `#[derive(Code)]` macros; use them through `vetter`.

use proc_macro::TokenStream;
use syn::{DeriveInput, parse_macro_input};

/// Implements `vetter::Validate` from `#[validate(...)]` attributes.
///
/// On the type:
///
/// - `crate = path`: the path to vetter, `::vetter` by default.
/// - `schema = path`: a `fn(&Self) -> Result<(), ValidationError<_>>` run after the fields;
///   repeatable.
/// - `no_async`: no `AsyncChecks` impl with vetter's `async` feature, for a type that is never
///   validated asynchronously. A type whose fields are not `Sync` gets none anyway.
///
/// On a field: `range(min, max)`, `length(min, max)` or `length(equal)`, `one_of(literals)`,
/// `non_empty`, `pattern = "regex"`, `with = function` with an optional `code = Type::Variant`,
/// `using = Validator`, `async_using = Validator` and `nested`.
///
/// A `nested` field whose type uses the type's generic parameters, such as `Vec<T>`, makes the
/// generated error set and its code and unavailable enums generic over that field's error set; one
/// that uses its lifetimes alone, such as `Inner<'a>` or `&'a Inner<'b>`, does not. Name the sets
/// through the type rather than spelling out their parameters, which follow from the fields:
/// `<Outer<'static, T> as RuleTable>::Errors`, and its `<… as ErrorSet>::Code` and
/// `<… as ErrorSet>::Unavailable`.
///
/// A `nested` field's type may be less visible than the type holding it, unless it uses the
/// type's generic parameters: `Vec<Private<T>>` in a `pub` type names `Private` in the public
/// `RuleTable` impl, a compile error (E0446) at `nested`.
///
/// A `pattern` must match the whole value: it is compiled anchored as `^(?:regex)$`, while errors
/// show it as written. With vetter's `regex` feature, an invalid expression is a compile error;
/// one past the `regex` crate's size limit still compiles, and panics the first time it is used.
#[proc_macro_derive(Validate, attributes(validate))]
pub fn derive_validate(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    vetter_macros_core::expand_validate(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Implements `vetter::Code` and its supertraits for a fieldless enum.
///
/// `#[validate(crate = path)]` names vetter when it is not `::vetter`.
#[proc_macro_derive(Code, attributes(validate))]
pub fn derive_code(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    vetter_macros_core::expand_code(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
