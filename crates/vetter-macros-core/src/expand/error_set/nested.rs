//! The error sets of nested fields: the field type's own, a parameter of the generated types, or
//! the field type's own with the struct's lifetimes erased and lifted outside the impls' bounds.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::{Ident, Type, parse_quote};

use super::super::names::{Params, mentions_self};
use super::set::ErrorSet;
use crate::model::{Container, Field};

/// A nested field whose type uses the struct's lifetimes but none of its type parameters, such as
/// `Inner<'a>` or `&'a Inner<'b>`.
///
/// Its variants name its error set with those lifetimes erased to `'static`, so the set stays
/// concrete. Inside the `Validate` and `AsyncChecks` impls the field's `Field: Validate<C>` bound
/// shadows the field type's own impl, so the compiler cannot normalize that erased name there
/// and asks for `'a: 'static`. Its failures are therefore lifted through two consts of an inherent
/// impl without that bound, `Self::__VETTER_CODE_{n}` and `Self::__VETTER_UNAVAILABLE_{n}`: the
/// variants' constructors as function pointers, typed where the field's error set and the erased
/// one normalize to the same type.
pub(super) struct Detached {
    /// The field's name.
    pub(super) field: String,
    /// The field's type, with its lifetimes.
    pub(super) ty: Type,
    /// The variant its failures are lifted into.
    pub(super) variant: Ident,
}

/// A parameter of the generated types, standing for the error set of a nested field whose type
/// uses the struct's type parameters.
pub(super) struct Parameter {
    /// The parameter, `__VetterE{n}`.
    pub(super) name: Ident,
    /// The field's type, whose error set the parameter is.
    pub(super) ty: Type,
    /// The span of the field's `nested` key.
    pub(super) span: Span,
}

impl ErrorSet {
    /// The error set a nested field's variants wrap: a new parameter when the field's type uses
    /// the struct's type parameters, the field type's own error set with the struct's lifetimes
    /// erased when it uses them alone (a [`Detached`] field), and otherwise the field type's own
    /// error set.
    pub(super) fn nested_errors(
        &mut self,
        container: &Container,
        params: &Params,
        field: &Field,
        ident: &Ident,
        span: Span,
    ) -> syn::Result<TokenStream> {
        let krate = &self.krate;
        let ty = &field.ty;

        if mentions_self(ty, &container.ident) {
            return Err(syn::Error::new(
                span,
                "`nested` on a field of the type's own type is not supported yet",
            ));
        }

        if params.mentions_type(ty) {
            let name = format_ident!("__VetterE{}", self.params.len());

            self.params.push(Parameter {
                name: name.clone(),
                ty: ty.clone(),
                span,
            });

            return Ok(name.to_token_stream());
        }

        if !params.mentions_lifetime(ty) {
            return Ok(quote!(<#ty as #krate::RuleTable>::Errors));
        }

        let erased = params.erase_lifetimes(ty);
        let errors = quote!(<#erased as #krate::RuleTable>::Errors);

        self.detached.push(Detached {
            field: field.name.clone(),
            ty: ty.clone(),
            variant: ident.clone(),
        });

        Ok(errors)
    }

    /// The names of the consts lifting the failures of the `index`th [`Detached`] field.
    pub(super) fn detached_lifts(index: usize) -> (Ident, Ident) {
        (
            format_ident!("__VETTER_CODE_{index}"),
            format_ident!("__VETTER_UNAVAILABLE_{index}"),
        )
    }

    /// The inherent impl of the derived type holding the constructors, as function pointers, that
    /// lift the failures of each [`Detached`] field, under the `RuleTable` impl's bounds alone.
    pub(super) fn detached_impl(&self, container: &Container) -> TokenStream {
        if self.detached.is_empty() {
            return TokenStream::new();
        }

        let krate = &self.krate;
        let ident = &container.ident;
        let code = &self.code;
        let unavailable = &self.unavailable;
        let errors = quote!(<Self as #krate::RuleTable>::Errors);
        let mut generics = container.generics.clone();
        let lifts = self.detached.iter().enumerate().map(|(index, detached)| {
            let ty = &detached.ty;
            let variant = &detached.variant;
            let set = quote!(<#ty as #krate::RuleTable>::Errors);
            let (code_lift, unavailable_lift) = Self::detached_lifts(index);

            quote! {
                #[doc(hidden)]
                const #code_lift: fn(
                    <#set as #krate::ErrorSet>::Code,
                ) -> <#errors as #krate::ErrorSet>::Code = #code::#variant;
                #[doc(hidden)]
                const #unavailable_lift: fn(
                    <#set as #krate::ErrorSet>::Unavailable,
                ) -> <#errors as #krate::ErrorSet>::Unavailable = #unavailable::#variant;
            }
        });

        for bound in self.table_bounds() {
            generics
                .make_where_clause()
                .predicates
                .push(parse_quote!(#bound));
        }

        let (impl_generics, type_generics, where_clause) = generics.split_for_impl();

        quote! {
            impl #impl_generics #ident #type_generics #where_clause {
                #(#lifts)*
            }
        }
    }
}
