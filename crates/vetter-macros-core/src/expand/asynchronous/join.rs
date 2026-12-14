//! How the units of an async walk are joined: two at a time, in position order.

use proc_macro2::TokenStream;
use quote::quote;

/// `units` joined two at a time by `join`, in order, and awaited; `Ok(())` without units.
pub(super) fn joined(units: Vec<TokenStream>, join: &TokenStream) -> TokenStream {
    let mut units = units.into_iter().rev();
    let Some(last) = units.next() else {
        return quote!(::core::result::Result::Ok(()));
    };
    let joined = units.fold(last, |rest, unit| quote!(#join(#unit, #rest)));

    quote!(#joined.await)
}

/// `units`, streams, merged two at a time by `merge`, in order; `empty` without units.
pub(super) fn merged(
    units: Vec<TokenStream>,
    merge: &TokenStream,
    empty: TokenStream,
) -> TokenStream {
    let mut units = units.into_iter().rev();
    let Some(last) = units.next() else {
        return empty;
    };

    units.fold(last, |rest, unit| quote!(#merge(#unit, #rest)))
}
