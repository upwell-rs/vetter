//! The fail-fast async walk of `check_async_in`.

use proc_macro2::TokenStream;
use quote::quote;

use super::super::checks::{Call, Walk, nested_check, unwrap_optional, validator_check};
use super::super::context::Derive;
use super::join::joined;

/// The fail-fast async walk, run once every sync rule has passed.
///
/// Every `async_using` validator and every nested field's async checks run at once, in one
/// join; the first failure to finish wins and drops the rest. Each nested field gets the proof
/// that the sync rules passed, which covers it.
pub(super) fn ordered_first(derive: &Derive) -> TokenStream {
    let krate = derive.krate;
    let ok = quote!(::core::result::Result::Ok(()));
    let mut units = Vec::new();

    for plan in &derive.fields {
        for validator in &plan.async_validators {
            let check = validator_check(derive, plan, validator, Walk::First, Call::Async);
            let check = unwrap_optional(plan, check);

            units.push(quote!(async { #check #ok }));
        }

        if plan.nested.is_some() {
            let method = quote!(AsyncChecks::<__Cx>::check_async_in);
            let check = nested_check(derive, plan, &method);

            units.push(quote!(async { #check #ok }));
        }
    }

    joined(units, &quote!(#krate::__private::first2))
}
