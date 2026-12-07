//! `#[derive(Validate)]`: the error set, the rule table, `Validate` and `AsyncChecks`.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, parse_quote};

use super::asynchronous::validate_async;
use super::checks::{Call, Walk, body, local, nested_check, own_checks, schema_checks};
use super::context::Derive;
use crate::parse_validate;

/// Expands `#[derive(Validate)]` on `input`.
///
/// Emits the type's error set (`vetter::Builtin`, or a generated `<Type>Errors` with
/// `<Type>Code` and `<Type>Unavailable`), its `RuleTable`, `Validate<C>` for every context `C`
/// that resolves its validators, and `AsyncChecks<C>` inside `__private::if_async!`, so vetter's
/// `async` feature decides whether it exists.
pub fn expand_validate(input: &DeriveInput) -> syn::Result<TokenStream> {
    let container = parse_validate(input)?;
    let derive = Derive::new(&container)?;
    let error_set = derive.set.items(&container);
    let consts = derive.table.consts(&container);
    let rule_table = rule_table(&derive);
    let validate = validate(&derive);
    let validate_async = validate_async(&derive);

    Ok(quote! {
        #error_set
        #consts
        #rule_table
        #validate
        #validate_async
    })
}

/// The `RuleTable` impl.
///
/// A nested field type with the struct's type parameters is bound `RuleTable`; one with its
/// lifetimes alone needs no bound, as its error set is named with them erased.
fn rule_table(derive: &Derive) -> TokenStream {
    let krate = derive.krate;
    let ident = &derive.container.ident;
    let mut generics = derive.container.generics.clone();
    let where_clause = generics.make_where_clause();

    for bound in derive.set.table_bounds() {
        where_clause.predicates.push(parse_quote!(#bound));
    }

    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    let errors = derive.set.errors_item();
    let entries = derive.table.entries();

    quote! {
        impl #impl_generics #krate::RuleTable for #ident #type_generics #where_clause {
            #errors

            const RULES: &'static [#krate::RuleEntry<<Self::Errors as #krate::ErrorSet>::Code>] =
                #entries;
        }
    }
}

/// The `Validate<C>` impl: every field in declaration order, then the `schema` functions.
fn validate(derive: &Derive) -> TokenStream {
    let krate = derive.krate;
    let ident = &derive.container.ident;
    let generics = derive.generics_with_context(derive.validate_bounds());
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let (_, type_generics, _) = derive.container.generics.split_for_impl();
    let cx = local("__cx");
    let errors = quote!(<Self as #krate::RuleTable>::Errors);
    let steps = |walk| {
        let fields: TokenStream = derive
            .fields
            .iter()
            .map(|plan| {
                let method = match walk {
                    Walk::First => quote!(Validate::<__Cx>::validate_in),
                    Walk::All => quote!(Validate::<__Cx>::validate_all_in),
                };
                let own = own_checks(derive, plan, walk);
                let nested = nested_check(derive, plan, walk, &method, Call::Sync);

                quote!(#own #nested)
            })
            .collect();
        let schema = schema_checks(derive, walk);

        body(derive, walk, &quote!(#fields #schema))
    };
    let first = steps(Walk::First);
    let all = steps(Walk::All);

    quote! {
        impl #impl_generics #krate::Validate<__Cx> for #ident #type_generics #where_clause {
            fn validate_in(
                &self,
                #cx: &__Cx,
            ) -> ::core::result::Result<(), #krate::ValidationError<#errors>> {
                #first
            }

            fn validate_all_in(
                &self,
                #cx: &__Cx,
            ) -> ::core::result::Result<(), #krate::ValidationErrors<#errors>> {
                #all
            }
        }
    }
}
