//! The statements that check one field, failing fast or collecting.

use proc_macro2::{Ident, Span, TokenStream};
use quote::{quote, quote_spanned};

use super::context::{Derive, FieldPlan, Validator, respan};
use super::names::{last_ident, value_type};
use super::rules::Check;

/// Whether a check returns the first failure or collects every one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Walk {
    /// Return the first failure.
    First,
    /// Push every failure into `__errors`.
    All,
}

/// Whether a check calls the sync or the async side of a validator or nested value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Call {
    /// Call and return.
    Sync,
    /// Call with the permit source, and for a nested value the proof that the sync rules
    /// passed, and `.await`.
    Async,
}

/// A local of the generated bodies, hygienic so it cannot clash with user code.
pub(super) fn local(name: &str) -> Ident {
    Ident::new(name, Span::mixed_site())
}

/// Reports `error`: returns it, or pushes it into `__errors`.
pub(super) fn report(walk: Walk, error: &TokenStream) -> TokenStream {
    let errors = local("__errors");

    match walk {
        Walk::First => quote!(return ::core::result::Result::Err(#error);),
        Walk::All => quote!(#errors.push(#error);),
    }
}

/// The body of a validation: `steps`, then `Ok`, collecting into `__errors` for [`Walk::All`].
pub(super) fn body(derive: &Derive, walk: Walk, steps: &TokenStream) -> TokenStream {
    let krate = derive.krate;
    let errors = local("__errors");

    if walk == Walk::First || steps.is_empty() {
        return quote!(#steps ::core::result::Result::Ok(()));
    }

    quote! {
        let mut #errors: #krate::ValidationErrors<<Self as #krate::RuleTable>::Errors> =
            #krate::ValidationErrors::new();

        #steps
        #errors.into_result()
    }
}

/// A field's value rules, then its `using` validators. Collecting, the validators run only
/// when the field's rules passed, so a malformed value never reaches a validator.
pub(super) fn own_checks(derive: &Derive, plan: &FieldPlan, walk: Walk) -> TokenStream {
    let value = value(plan);
    let rules: TokenStream = plan
        .rules
        .iter()
        .map(|(rule, placed)| {
            let krate = derive.krate;
            let index = placed.index;
            let passes = match &placed.check {
                Check::Rule(ident) => {
                    let check = respan(quote!(#krate::__private::check), rule.span);

                    quote_spanned!(rule.span=> #check(&Self::#ident, #value))
                }
                Check::Function(function) => quote!(#function(#value)),
            };
            let error = quote! {
                #krate::ValidationError::from_entry(&<Self as #krate::RuleTable>::RULES[#index])
            };
            let report = report(walk, &error);

            quote_spanned!(rule.span=> if !#passes { #report })
        })
        .collect();
    let validators: TokenStream = plan
        .validators
        .iter()
        .map(|validator| validator_check(derive, plan, validator, walk, Call::Sync))
        .collect();
    let errors = local("__errors");
    let before = local("__before");
    let checks = match walk {
        Walk::All if !rules.is_empty() && !validators.is_empty() => quote! {
            let #before = #errors.len();

            #rules

            if #errors.len() == #before {
                #validators
            }
        },
        _ => quote!(#rules #validators),
    };

    unwrap_optional(plan, checks)
}

/// One validator call.
///
/// The value type is named, not inferred: inferred, it would follow the validator's only impl
/// when that impl is for another type, and report a mismatch beside the error set's bound.
pub(super) fn validator_check(
    derive: &Derive,
    plan: &FieldPlan,
    validator: &Validator,
    walk: Walk,
    call: Call,
) -> TokenStream {
    let krate = derive.krate;
    let ty = validator.ty;
    let id = &validator.id;
    let name = &plan.field.name;
    let (code, unavailable) = (&validator.lift.code, &validator.lift.unavailable);
    let value = value(plan);
    let value_ty = value_type(plan.field);
    let cx = local("__cx");
    let error = local("__error");
    let report = report(walk, &quote!(#error));
    let (helper, permits, wait) = match call {
        Call::Async => {
            let permits = local("__permits");

            (
                quote!(validate_async_with),
                quote!(#permits,),
                quote!(.await),
            )
        }
        Call::Sync => (
            quote!(validate_with),
            TokenStream::new(),
            TokenStream::new(),
        ),
    };

    quote_spanned! {validator.span=>
        if let ::core::result::Result::Err(#error) = #krate::__private::#helper::<_, #value_ty, _>(
            #permits
            #krate::Resolve::<#ty>::resolve(#cx),
            #value,
            #id,
            #name,
            #code,
            #unavailable,
        )#wait {
            #report
        }
    }
}

/// A nested field, validated in the same context, its errors lifted and prefixed with its name.
///
/// `method` is the nested type's method to call, with the permit source and the proof that the
/// sync rules passed, and `await`ed, for [`Call::Async`].
pub(super) fn nested_check(
    derive: &Derive,
    plan: &FieldPlan,
    walk: Walk,
    method: &TokenStream,
    call: Call,
) -> TokenStream {
    let Some((span, lift)) = &plan.nested else {
        return TokenStream::new();
    };
    let krate = derive.krate;
    let member = &plan.field.member;
    let name = &plan.field.name;
    let (code, unavailable) = (&lift.code, &lift.unavailable);
    let cx = local("__cx");
    let error = local("__error");
    let errors = local("__errors");
    let (permits, wait) = match call {
        Call::Async => {
            let permits = local("__permits");
            let passed = local("__passed");

            (quote!(, #permits, #passed), quote!(.await))
        }
        Call::Sync => (TokenStream::new(), TokenStream::new()),
    };
    let lifted = quote!(#error.map_errors(#code, #unavailable));
    let report = match walk {
        Walk::First => {
            let at = quote!(#lifted.at(#krate::Segment::Field(#name)));

            report(walk, &at)
        }
        Walk::All => quote!(#errors.append(#lifted.at(#krate::Segment::Field(#name)));),
    };

    quote_spanned! {*span=>
        if let ::core::result::Result::Err(#error) = #krate::#method(&self.#member, #cx #permits)#wait {
            #report
        }
    }
}

/// The `schema` functions, run on the whole value after its fields.
pub(super) fn schema_checks(derive: &Derive, walk: Walk) -> TokenStream {
    let error = local("__error");
    let report = report(walk, &quote!(#error));

    derive
        .container
        .schema
        .iter()
        .map(|function| {
            quote_spanned! {last_ident(function).span()=>
                if let ::core::result::Result::Err(#error) = #function(self) {
                    #report
                }
            }
        })
        .collect()
}

/// The expression rules and validators check: the field, or the inside of its `Option`.
fn value(plan: &FieldPlan) -> TokenStream {
    let member = &plan.field.member;

    match plan.optional {
        true => {
            let value = local("__value");

            quote!(#value)
        }
        false => quote!(&self.#member),
    }
}

/// Runs `checks` on the inside of an `Option` field when it is `Some`.
pub(super) fn unwrap_optional(plan: &FieldPlan, checks: TokenStream) -> TokenStream {
    let member = &plan.field.member;
    let value = local("__value");

    if checks.is_empty() || !plan.optional {
        return checks;
    }

    quote! {
        if let ::core::option::Option::Some(#value) = &self.#member {
            #checks
        }
    }
}
