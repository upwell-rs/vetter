//! The collecting async walk of `check_each_async_in`, which `check_all_async_in` collects with
//! its sync violations first.

use proc_macro2::{Ident, TokenStream};
use quote::{quote, quote_spanned};

use super::super::checks::{
    Call, Walk, local, own_checks, schema_checks, unwrap_optional, validator_check,
};
use super::super::context::{Derive, FieldPlan};
use super::join::merged;

/// A collecting async walk, in two phases.
///
/// Before the stream is returned, the sync rules run field by field in declaration order: each
/// field's own checks (value rules, `with` functions and `using` validators), then its nested
/// value's sync rules, before the next field; the `schema` functions run last. A field whose own
/// checks failed is not valid whatever it holds, so it gets no async check: neither its
/// `async_using` validators nor any in its nested value, which is walked by its sync rules alone.
/// The units, the `async_using` validators and nested async phases of every field whose own checks
/// passed, then run at once, each unit's errors handed out as soon as the unit finishes.
///
/// Each unit takes the next position as it is built, in the order of `validate_all_in`: per field
/// in declaration order its own checks, its async validators and its nested units, then the
/// `schema` functions. Sorting the errors by position gives that order back.
///
/// The merge tree puts the sync units ahead of the async checks and nested walks, each group in
/// position order. A sync unit hands out its violations without waiting, so an async check is
/// first polled only once they are all out, and never polled again before a wakeup: behind a sync
/// sibling, the merge would re-poll it when that sibling hands out a violation. The checks still
/// start in position order, nested walks among them, since a nested walk starts its own checks
/// when first polled: ahead of the struct's checks, it would ask for permits before checks
/// declared earlier. So a nested walk's sync violations come out after those of later fields;
/// every sync violation is out before the walk first waits, and the collector sorts them back
/// into position order then.
pub(super) fn collecting(derive: &Derive) -> TokenStream {
    let krate = derive.krate;
    let errors = local("__errors");
    let position = local("__position");
    let set = quote!(<Self as #krate::RuleTable>::Errors);
    let found = quote!(#krate::ValidationErrors<#set>);
    let mut setup = TokenStream::new();
    let mut units = Vec::new();
    let mut unit = |setup: &mut TokenStream, group: Group, built: TokenStream| {
        let name = local(&format!("__unit{}", units.len()));

        setup.extend(quote!(let #name = #built;));
        units.push((group, quote!(#name)));
    };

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

            if gated {
                setup.extend(quote!(let #open = #checked.is_empty();));
            }

            unit(
                &mut setup,
                Group::Sync,
                quote!(#krate::__private::errors(&mut #position, #checked)),
            );
        }

        for validator in &plan.async_validators {
            let check = validator_check(derive, plan, validator, Walk::All, Call::Async);
            let check = unwrap_optional(plan, check);
            let check = match gated {
                true => quote!(if #open { #check }),
                false => check,
            };

            unit(
                &mut setup,
                Group::Checks,
                quote! {
                    #krate::__private::finished(&mut #position, async move {
                        let mut #errors: #found = #krate::ValidationErrors::new();

                        #check
                        #errors.into_result()
                    })
                },
            );
        }

        if let Some(nested) = nested(derive, plan, gated.then_some(&open)) {
            unit(&mut setup, Group::Checks, nested);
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
        unit(
            &mut setup,
            Group::Sync,
            quote!(#krate::__private::errors(&mut #position, #checked)),
        );
    }

    let (sync, checks): (Vec<_>, Vec<_>) = units
        .into_iter()
        .partition(|(group, _)| *group == Group::Sync);
    let walk = merged(
        sync.into_iter()
            .chain(checks)
            .map(|(_, unit)| unit)
            .collect(),
        &quote!(#krate::__private::merge2),
        quote!(#krate::__private::errors(&mut #position, #krate::ValidationErrors::<#set>::new())),
    );

    quote! {
        #setup
        (#walk, #position)
    }
}

/// Where a unit goes in a struct's merge tree.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    /// Violations already found: a field's own checks or the `schema` functions.
    Sync,
    /// An async check or a nested value's walk, whose checks start when first polled.
    Checks,
}

/// A nested field's unit: built in setup, it runs the nested value's sync phase there, and its
/// units take the positions from the parent walk's next one on.
///
/// With an `open` gate, a field whose own checks failed is walked by `validate_all_in` instead,
/// so its nested sync errors are reported and no async check below it starts; they take one
/// position. The two walks travel as the `Ok` and `Err` sides of one `Result`.
fn nested(derive: &Derive, plan: &FieldPlan, open: Option<&Ident>) -> Option<TokenStream> {
    let (span, lift) = plan.nested.as_ref()?;
    let krate = derive.krate;
    let member = &plan.field.member;
    let name = &plan.field.name;
    let (code, unavailable) = (&lift.code, &lift.unavailable);
    let cx = local("__cx");
    let permits = local("__permits");
    let position = local("__position");
    let from = local("__from");
    let error = local("__error");
    let set = quote!(<Self as #krate::RuleTable>::Errors);
    let walk = quote_spanned! {*span=>
        #krate::AsyncChecks::<__Cx>::check_each_async_in(&self.#member, #cx, #permits, #from)
    };
    let walked = match open {
        Some(open) => quote_spanned! {*span=>
            match #open {
                true => ::core::result::Result::Ok(#walk),
                false => ::core::result::Result::Err(
                    #krate::Validate::<__Cx>::validate_all_in(&self.#member, #cx)
                        .err()
                        .unwrap_or_default(),
                ),
            }
        },
        None => quote!(::core::result::Result::Ok(#walk)),
    };

    Some(quote_spanned! {*span=>
        #krate::__private::nested(
            &mut #position,
            move |#from| #walked,
            |#error| -> #krate::ValidationError<#set> {
                #error
                    .map_errors(#code, #unavailable)
                    .at(#krate::Segment::Field(#name))
            },
        )
    })
}
