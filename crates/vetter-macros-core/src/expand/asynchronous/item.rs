//! The `AsyncChecks<C>` impl of a derived type and the markers of its `async_using` keys.

use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};

use super::super::checks::local;
use super::super::context::{Derive, respan};
use super::super::names::Params;
use super::collect::collecting;
use super::fail_fast::ordered_first;

/// The `AsyncChecks<C>` impl, inside `__private::if_async!` so that it exists exactly when
/// vetter's `async` feature is on, and nothing with `no_async`. Each `async_using` also emits
/// `__private::async_using!()` at its key, a compile error naming the feature when it is off.
pub(in super::super) fn validate_async(derive: &Derive) -> TokenStream {
    let krate = derive.krate;
    let markers: TokenStream = derive
        .fields
        .iter()
        .flat_map(|plan| {
            plan.async_validators.iter().map(|validator| {
                let marker = respan(quote!(#krate::__private::async_using), validator.span);

                quote_spanned!(validator.span=> #marker!{})
            })
        })
        .collect();

    if derive.container.no_async.is_some() {
        return markers;
    }

    let checks = async_checks(derive);

    quote! {
        #markers

        #krate::__private::if_async! {
            #checks
        }
    }
}

/// The `AsyncChecks<C>` impl itself; `ValidateAsync<C>` follows from it.
///
/// Its futures and its stream hold `&Self`, `&C` and the permit source, so they are `Send` when
/// all are `Sync`.
fn async_checks(derive: &Derive) -> TokenStream {
    let krate = derive.krate;
    let ident = &derive.container.ident;
    let mut bounds = derive.validate_bounds();
    let mut empty = Vec::new();

    bounds.push(quote!(__Cx: ::core::marker::Sync));
    bounds.extend(sync_bounds(derive));

    for plan in &derive.fields {
        let field = &plan.field.ty;

        if let Some((span, _)) = &plan.nested {
            let checks = respan(quote!(#krate::AsyncChecks), *span);

            bounds.push(quote_spanned!(*span=> #field: #checks<__Cx>));
            empty.push(quote!(<#field as #krate::AsyncChecks<__Cx>>::EMPTY));
        }

        for validator in &plan.async_validators {
            let ty = validator.ty;
            let resolve = respan(quote!(#krate::Resolve), validator.span);

            bounds.push(quote_spanned!(validator.span=> __Cx: #resolve<#ty>));
        }
    }

    let generics = derive.generics_with_context(bounds);
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let (_, type_generics, _) = derive.container.generics.split_for_impl();
    let cx = local("__cx");
    let permits = local("__permits");
    let passed = local("__passed");
    let position = local("__position");
    let errors = quote!(<Self as #krate::RuleTable>::Errors);
    let empty = match (has_validators(derive), empty.is_empty()) {
        (true, _) => quote!(false),
        (false, true) => quote!(true),
        (false, false) => quote!(#(#empty)&&*),
    };
    let first = ordered_first(derive);
    let each = collecting(derive);

    quote! {
        impl #impl_generics #krate::AsyncChecks<__Cx> for #ident #type_generics #where_clause {
            const EMPTY: bool = #empty;

            async fn check_async_in(
                &self,
                #cx: &__Cx,
                #permits: &impl #krate::Permits,
                #passed: #krate::SyncPassed,
            ) -> ::core::result::Result<(), #krate::ValidationError<#errors>> {
                #first
            }

            fn check_all_async_in(
                &self,
                #cx: &__Cx,
                #permits: &impl #krate::Permits,
            ) -> impl ::core::future::Future<
                Output = ::core::result::Result<(), #krate::ValidationErrors<#errors>>,
            > + ::core::marker::Send {
                #krate::__private::collected(
                    #krate::AsyncChecks::<__Cx>::check_each_async_in(
                        self,
                        #cx,
                        #permits,
                        #krate::__private::Position::FIRST,
                    )
                    .0,
                )
            }

            fn check_each_async_in(
                &self,
                #cx: &__Cx,
                #permits: &impl #krate::Permits,
                mut #position: #krate::__private::Position,
            ) -> (
                impl #krate::__private::Stream<
                    Item = (::core::primitive::usize, #krate::ValidationError<#errors>),
                > + ::core::marker::Send,
                #krate::__private::Position,
            ) {
                #each
            }
        }
    }
}

/// Whether any field has an `async_using` validator.
fn has_validators(derive: &Derive) -> bool {
    derive
        .fields
        .iter()
        .any(|plan| !plan.async_validators.is_empty())
}

/// Bounds making `Self` `Sync`, field by field, so a type that is not `Sync` has no async impl
/// rather than failing to compile when the `async` feature is turned on.
///
/// Each bound is higher-ranked, `for<'__v0, ...> Field: Sync` with each of the struct's
/// lifetimes replaced by its own bound lifetime: the compiler does not reject it as trivially
/// false, and the future's `Send` check can use it, which a bound naming the struct's own
/// lifetimes would defeat. One bound lifetime per struct lifetime keeps `&'a Inner<'b>` apart
/// from `&'a Inner<'a>`.
fn sync_bounds(derive: &Derive) -> Vec<TokenStream> {
    let params = Params::new(&derive.container.generics);

    derive
        .fields
        .iter()
        .map(|plan| {
            let (lifetimes, ty) = params.bind_lifetimes(&plan.field.ty);

            quote!(for<#(#lifetimes),*> #ty: ::core::marker::Sync)
        })
        .collect()
}
