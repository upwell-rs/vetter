//! `#[derive(Code)]`, and the `Code` impls shared with generated code enums.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Generics, Ident, Path};

use crate::parse_code;

/// What a code enum's variant holds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    /// Nothing: a code of its own.
    Unit,
    /// One code of another type, such as a nested field's.
    Wraps,
}

/// Expands `#[derive(Code)]`: `Clone`, `Copy`, `PartialEq`, `Eq`, `Hash`, `Debug` and
/// `vetter::Code` for a fieldless enum, naming vetter through `#[validate(crate = path)]` when
/// given.
pub fn expand_code(input: &DeriveInput) -> syn::Result<TokenStream> {
    let code = parse_code(input)?;
    let shapes: Vec<(Ident, Shape)> = code
        .variants
        .iter()
        .map(|variant| (variant.clone(), Shape::Unit))
        .collect();

    Ok(code_impls(
        &code.crate_path,
        &code.ident,
        &code.generics,
        &shapes,
    ))
}

/// The impls `vetter::Code` needs, for an enum whose variants are unit or hold one code each.
///
/// Written out rather than derived, so a generic code enum is not bound on its parameters.
pub(super) fn code_impls(
    krate: &Path,
    ident: &Ident,
    generics: &Generics,
    variants: &[(Ident, Shape)],
) -> TokenStream {
    let (impl_generics, type_generics, where_clause) = generics.split_for_impl();
    let wrapping: Vec<&Ident> = variants
        .iter()
        .filter(|(_, shape)| *shape == Shape::Wraps)
        .map(|(variant, _)| variant)
        .collect();
    let debug_arms = variants.iter().map(|(variant, shape)| {
        let label = variant.to_string();

        match shape {
            Shape::Wraps => {
                quote!(Self::#variant(ref inner) => f.debug_tuple(#label).field(inner).finish(),)
            }
            Shape::Unit => quote!(Self::#variant => f.write_str(#label),),
        }
    });
    let hash_inner = (!wrapping.is_empty()).then(|| {
        quote! {
            #[allow(unreachable_patterns)]
            match self {
                #(Self::#wrapping(inner) => ::core::hash::Hash::hash(inner, state),)*
                _ => {}
            }
        }
    });

    quote! {
        impl #impl_generics ::core::clone::Clone for #ident #type_generics #where_clause {
            fn clone(&self) -> Self {
                *self
            }
        }

        impl #impl_generics ::core::marker::Copy for #ident #type_generics #where_clause {}

        impl #impl_generics ::core::cmp::PartialEq for #ident #type_generics #where_clause {
            #[allow(unreachable_patterns)]
            fn eq(&self, other: &Self) -> bool {
                match (self, other) {
                    #((Self::#wrapping(left), Self::#wrapping(right)) => left == right,)*
                    _ => ::core::mem::discriminant(self) == ::core::mem::discriminant(other),
                }
            }
        }

        impl #impl_generics ::core::cmp::Eq for #ident #type_generics #where_clause {}

        impl #impl_generics ::core::hash::Hash for #ident #type_generics #where_clause {
            fn hash<H: ::core::hash::Hasher>(&self, state: &mut H) {
                ::core::hash::Hash::hash(&::core::mem::discriminant(self), state);
                #hash_inner
            }
        }

        impl #impl_generics ::core::fmt::Debug for #ident #type_generics #where_clause {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                match *self {
                    #(#debug_arms)*
                }
            }
        }

        impl #impl_generics #krate::Code for #ident #type_generics #where_clause {}
    }
}
