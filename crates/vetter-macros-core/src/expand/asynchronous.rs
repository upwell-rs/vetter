//! `AsyncChecks<C>` for a derived type, emitted inside `__private::if_async!`.

use proc_macro2::{Ident, TokenStream};
use quote::{quote, quote_spanned};

use super::checks::{
    Call, Walk, local, nested_check, own_checks, schema_checks, unwrap_optional, validator_check,
};
use super::context::{Derive, FieldPlan, respan};
use super::names::Params;

/// The `AsyncChecks<C>` impl, inside `__private::if_async!` so that it exists exactly when
/// vetter's `async` feature is on, and nothing with `no_async`. Each `async_using` also emits
/// `__private::async_using!()` at its key, a compile error naming the feature when it is off.
pub(super) fn validate_async(derive: &Derive) -> TokenStream {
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
/// Its futures hold `&Self`, `&C` and the permit source, so they are `Send` when all are `Sync`.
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
    let errors = quote!(<Self as #krate::RuleTable>::Errors);
    let empty = match (has_validators(derive), empty.is_empty()) {
        (true, _) => quote!(false),
        (false, true) => quote!(true),
        (false, false) => quote!(#(#empty)&&*),
    };
    let first = ordered_first(derive);
    let all = ordered_all(derive);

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
                #all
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

/// The fail-fast async walk, run once every sync rule has passed.
///
/// Every `async_using` validator and every nested field's async checks run at once, in one
/// join; the first failure to finish wins and drops the rest. Each nested field gets the proof
/// that the sync rules passed, which covers it.
fn ordered_first(derive: &Derive) -> TokenStream {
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
            let check = nested_check(derive, plan, Walk::First, &method, Call::Async);

            units.push(quote!(async { #check #ok }));
        }
    }

    joined(units, &quote!(#krate::__private::first2))
}

/// The collecting async walk, in two phases.
///
/// Before the future is returned, the sync rules run field by field in declaration order: each
/// field's own checks (value rules, `with` functions and `using` validators), then its nested
/// value's sync rules, before the next field; the `schema` functions run last. A field whose own
/// checks failed is not valid whatever it holds, so it gets no async check: neither its
/// `async_using` validators nor any in its nested value, which is walked by its sync rules alone.
/// The future then joins, at once, the `async_using` validators and nested async phases of every
/// field whose own checks passed.
///
/// The errors keep the order of `validate_all_in`: per field in declaration order its own
/// checks, its async validators and its nested errors, then the `schema` functions.
fn ordered_all(derive: &Derive) -> TokenStream {
    let krate = derive.krate;
    let errors = local("__errors");
    let found = quote!(#krate::ValidationErrors<<Self as #krate::RuleTable>::Errors>);
    let mut setup = TokenStream::new();
    let mut units = Vec::new();

    for (index, plan) in derive.fields.iter().enumerate() {
        let own = own_checks(derive, plan, Walk::All);
        let gated = !own.is_empty() && (!plan.async_validators.is_empty() || plan.nested.is_some());
        let checked = local(&format!("__own{index}"));
        let open = local(&format!("__open{index}"));

        if !own.is_empty() {
            setup.extend(quote! {
                let #checked: #found = {
                    let mut #errors: #found = #krate::ValidationErrors::new();

                    #own
                    #errors
                };
            });
            units.push(quote!(::core::future::ready(#checked.into_result())));
        }

        if gated {
            setup.extend(quote!(let #open = #checked.is_empty();));
        }

        for validator in &plan.async_validators {
            let check = validator_check(derive, plan, validator, Walk::All, Call::Async);
            let check = unwrap_optional(plan, check);
            let check = match gated {
                true => quote!(if #open { #check }),
                false => check,
            };

            units.push(quote! {
                async move {
                    let mut #errors: #found = #krate::ValidationErrors::new();

                    #check
                    #errors.into_result()
                }
            });
        }

        if let Some(unit) = nested_all(derive, plan, index, gated.then_some(&open), &mut setup) {
            units.push(unit);
        }
    }

    let schema = schema_checks(derive, Walk::All);

    if !schema.is_empty() {
        let checked = local("__schema");

        setup.extend(quote! {
            let #checked: #found = {
                let mut #errors: #found = #krate::ValidationErrors::new();

                #schema
                #errors
            };
        });
        units.push(quote!(::core::future::ready(#checked.into_result())));
    }

    let joined = joined(units, &quote!(#krate::__private::all2));

    quote! {
        #setup
        async move { #joined }
    }
}

/// A nested field's collecting walk: its sync phase into `setup`, and the unit awaiting the rest.
///
/// With an `open` gate, a field whose own checks failed is walked by `validate_all_in` instead,
/// so its nested sync errors are reported and no async check below it starts. The two walks
/// travel as the `Ok` and `Err` sides of one `Result`.
fn nested_all(
    derive: &Derive,
    plan: &FieldPlan,
    index: usize,
    open: Option<&Ident>,
    setup: &mut TokenStream,
) -> Option<TokenStream> {
    let (span, lift) = plan.nested.as_ref()?;
    let krate = derive.krate;
    let member = &plan.field.member;
    let name = &plan.field.name;
    let (code, unavailable) = (&lift.code, &lift.unavailable);
    let cx = local("__cx");
    let permits = local("__permits");
    let error = local("__error");
    let check = local(&format!("__nested{index}"));
    let lift = quote_spanned! {*span=>
        .map_err(|#error| {
            #error
                .map_errors(#code, #unavailable)
                .at(#krate::Segment::Field(#name))
        })
    };
    let walk = quote_spanned! {*span=>
        #krate::AsyncChecks::<__Cx>::check_all_async_in(&self.#member, #cx, #permits)
    };

    let Some(open) = open else {
        setup.extend(quote_spanned!(*span=> let #check = #walk;));

        return Some(quote_spanned!(*span=> async move { #check.await #lift }));
    };

    setup.extend(quote_spanned! {*span=>
        let #check = match #open {
            true => ::core::result::Result::Ok(#walk),
            false => ::core::result::Result::Err(
                #krate::Validate::<__Cx>::validate_all_in(&self.#member, #cx),
            ),
        };
    });

    Some(quote_spanned! {*span=>
        async move {
            let #check = match #check {
                ::core::result::Result::Ok(#check) => #check.await,
                ::core::result::Result::Err(#check) => #check,
            };

            #check #lift
        }
    })
}

/// `units` joined two at a time by `join`, in order, and awaited; `Ok(())` without units.
fn joined(units: Vec<TokenStream>, join: &TokenStream) -> TokenStream {
    let mut units = units.into_iter().rev();
    let Some(last) = units.next() else {
        return quote!(::core::result::Result::Ok(()));
    };
    let joined = units.fold(last, |rest, unit| quote!(#join(#unit, #rest)));

    quote!(#joined.await)
}
