//! What a derived type's error set holds, decided from its attributes.

use proc_macro2::{Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::{Ident, Path};

use super::super::context::respan;
use super::super::names::{Params, last_ident, value_type, variant};
use super::nested::{Detached, Parameter};
use super::variants::{add, code_type, lift_variant, mode, validator_variant};
use crate::model::{Container, Field, RuleKind};

/// What a derived type's `Errors` is.
pub(super) enum Mode {
    /// No `with`, validator or nested field: `vetter::Builtin`.
    Builtin,
    /// Generated `<Type>Code`, and `<Type>Unavailable` when a cause can occur. A `with` that names
    /// its own code is wrapped too, so the shape never depends on the other fields.
    Generated,
}

/// One generated enum variant.
pub(super) struct Variant {
    pub(super) ident: Ident,
    pub(super) payload: Option<TokenStream>,
    /// What the variant stands for, such as the `with` function's full path: two rules share a
    /// variant only when their origins are equal too.
    pub(super) origin: String,
    pub(super) doc: String,
}

/// How a rule's failures are lifted into the type's error set.
pub(in super::super) struct Lift {
    /// The code variant's constructor, or the const holding it for a [`Detached`] field.
    pub(in super::super) code: TokenStream,
    /// The unavailable variant's constructor, or the const holding it for a [`Detached`] field.
    pub(in super::super) unavailable: TokenStream,
}

/// The error set of one derived type.
pub(in super::super) struct ErrorSet {
    pub(super) krate: Path,
    pub(super) mode: Mode,
    pub(super) errors: Ident,
    pub(super) code: Ident,
    pub(super) unavailable: Ident,
    pub(super) code_variants: Vec<Variant>,
    pub(super) unavailable_variants: Vec<Variant>,
    /// Parameters standing for the error sets of nested fields whose types use the struct's
    /// type parameters.
    pub(super) params: Vec<Parameter>,
    /// Nested fields whose types use the struct's lifetimes alone; see [`Detached`].
    pub(super) detached: Vec<Detached>,
    /// `Validator: Validator<Value>` (or `AsyncValidator`) for every validator whose codes and
    /// causes the set wraps, spanned at the validator's key; see [`ErrorSet::validator_bounds`].
    pub(super) bounds: Vec<TokenStream>,
}

impl ErrorSet {
    /// Decides the error set of `container` and registers every generated variant.
    pub(in super::super) fn new(container: &Container, params: &Params) -> syn::Result<Self> {
        let ident = &container.ident;
        let mut set = Self {
            krate: container.crate_path.clone(),
            mode: mode(container)?,
            errors: format_ident!("{ident}Errors"),
            code: format_ident!("{ident}Code"),
            unavailable: format_ident!("{ident}Unavailable"),
            code_variants: Vec::new(),
            unavailable_variants: Vec::new(),
            params: Vec::new(),
            detached: Vec::new(),
            bounds: Vec::new(),
        };

        if matches!(set.mode, Mode::Generated) {
            for field in &container.fields {
                for rule in &field.rules {
                    set.register(container, params, field, &rule.kind, rule.span)?;
                }
            }
        }

        Ok(set)
    }

    /// The `RuleTable` impl's `type Errors = ...;`.
    ///
    /// With parameters it is spanned at the first parameter field's `nested` key, and each
    /// parameter's projection at its own: a nested type less visible than the struct cannot be
    /// named in the public impl (E0446), and the compiler reports that at the item.
    pub(in super::super) fn errors_item(&self) -> TokenStream {
        let krate = &self.krate;
        let errors = &self.errors;
        let args = self.params.iter().map(|param| {
            let ty = &param.ty;

            respan(quote!(<#ty as #krate::RuleTable>::Errors), param.span)
        });

        match (&self.mode, self.params.first()) {
            (Mode::Builtin, _) => quote!(type Errors = #krate::Builtin;),
            (Mode::Generated, None) => quote!(type Errors = #errors;),
            (Mode::Generated, Some(first)) => {
                let item = respan(quote!(type Errors =), first.span);
                let end = respan(quote!(;), first.span);

                quote!(#item #errors<#(#args),*> #end)
            }
        }
    }

    /// The `where` bounds that every generated item naming a validator's codes or causes carries,
    /// the generated enums and every impl of the type included.
    ///
    /// When a validator does not check the field's type, each such item would otherwise report
    /// the unmet bound on its own, at the derive. A trivially false bound reports itself at the
    /// validator's key instead, and since every copy has the same span and message the compiler
    /// shows it once; within the items it holds by assumption, so nothing else is reported.
    ///
    /// A validator whose value type or own type has the struct's lifetimes gets no bound: its
    /// codes are named with those lifetimes erased to `'static`, and a bound on that erased form
    /// keeps Rust 1.91 from normalizing them through the validator's impl when it evaluates
    /// `RULES`. Such a validator on the wrong type still reports the unmet bound at the derive,
    /// once per generated item that names it.
    pub(in super::super) fn validator_bounds(&self) -> &[TokenStream] {
        &self.bounds
    }

    /// The `where` bounds of the `RuleTable` impl: `Field: RuleTable` for every nested field type
    /// whose error set is a parameter, then the [validator bounds](Self::validator_bounds).
    pub(in super::super) fn table_bounds(&self) -> Vec<TokenStream> {
        let krate = &self.krate;
        let nested = self.params.iter().map(|param| {
            let ty = &param.ty;

            quote!(#ty: #krate::RuleTable)
        });

        nested.chain(self.bounds.iter().cloned()).collect()
    }

    /// The `ErrorKind` a failed `with` reports.
    pub(in super::super) fn with_kind(&self, function: &Path, code: Option<&Path>) -> TokenStream {
        let krate = &self.krate;
        let code_enum = &self.code;
        let custom = match code.and_then(code_type) {
            Some(ty) => {
                let variant = last_ident(&ty);

                quote!(#code_enum::#variant(#code))
            }
            None => {
                let variant = variant(
                    &last_ident(function).to_string(),
                    last_ident(function).span(),
                );

                quote!(#code_enum::#variant)
            }
        };

        quote!(#krate::ErrorKind::Custom(#custom))
    }

    /// The constructors lifting a validator's or a nested field's failures; for a [`Detached`]
    /// field, the consts holding them.
    pub(in super::super) fn lift(&self, field: &Field, kind: &RuleKind) -> Lift {
        let name = lift_variant(field, kind).expect("validators and nested fields have a variant");
        let code = &self.code;
        let unavailable = &self.unavailable;
        let detached = self
            .detached
            .iter()
            .position(|detached| detached.field == field.name);

        if let (RuleKind::Nested, Some(index)) = (kind, detached) {
            let (code, unavailable) = Self::detached_lifts(index);

            return Lift {
                code: quote!(Self::#code),
                unavailable: quote!(Self::#unavailable),
            };
        }

        Lift {
            code: quote!(#code::#name),
            unavailable: quote!(#unavailable::#name),
        }
    }

    /// Registers the variants `kind` on `field` needs.
    fn register(
        &mut self,
        container: &Container,
        params: &Params,
        field: &Field,
        kind: &RuleKind,
        span: Span,
    ) -> syn::Result<()> {
        let krate = self.krate.clone();

        match kind {
            RuleKind::With {
                function,
                code: None,
            } => {
                let doc = format!("`{}` rejected the value.", last_ident(function));
                let ident = variant(
                    &last_ident(function).to_string(),
                    last_ident(function).span(),
                );

                add(
                    &mut self.code_variants,
                    Variant {
                        ident,
                        payload: None,
                        origin: function.to_token_stream().to_string(),
                        doc,
                    },
                    span,
                )
            }
            RuleKind::With {
                code: Some(code), ..
            } => {
                let Some(ty) = code_type(code) else {
                    return Ok(());
                };
                let doc = format!("A code of type `{}`.", last_ident(&ty));
                let ident = last_ident(&ty).clone();
                let payload = ty.to_token_stream();

                add(
                    &mut self.code_variants,
                    Variant {
                        ident,
                        origin: payload.to_string(),
                        payload: Some(payload),
                        doc,
                    },
                    span,
                )
            }
            RuleKind::Using(validator) | RuleKind::AsyncUsing(validator) => {
                let ident = validator_variant(validator, span)?;
                let value = value_type(field);

                if params.mentions_type(validator) || params.mentions_type(value) {
                    return Err(syn::Error::new(
                        span,
                        "a validator on a field whose type uses the type's generic parameters is \
                         not supported yet",
                    ));
                }

                let bounded =
                    !params.mentions_lifetime(value) && !params.mentions_lifetime(validator);
                let value = params.erase_lifetimes(value);
                let validator = params.erase_lifetimes(validator);
                let trait_path = match kind {
                    RuleKind::Using(_) => quote!(#krate::Validator),
                    _ => quote!(#krate::__private::AsyncValidator),
                };
                let bound = respan(quote!(#validator: #trait_path<#value>), span);
                let source = quote!(<#validator as #trait_path<#value>>);
                let doc = format!("Reported by the `{ident}` validator.");
                let code = quote!(#source::Code);
                let unavailable = quote!(#krate::Cause<#source::Error>);
                let code = Variant {
                    ident: ident.clone(),
                    origin: code.to_string(),
                    payload: Some(code),
                    doc: doc.clone(),
                };
                let unavailable = Variant {
                    ident,
                    origin: unavailable.to_string(),
                    payload: Some(unavailable),
                    doc,
                };

                let known = self
                    .bounds
                    .iter()
                    .any(|known| known.to_string() == bound.to_string());

                if bounded && !known {
                    self.bounds.push(bound);
                }

                add(&mut self.code_variants, code, span)?;
                add(&mut self.unavailable_variants, unavailable, span)
            }
            RuleKind::Nested => {
                let ident = variant(&field.name, field.span);
                let doc = format!("Reported by the nested field `{}`.", field.name);
                let errors = self.nested_errors(container, params, field, &ident, span)?;
                let code = quote!(<#errors as #krate::ErrorSet>::Code);
                let unavailable = quote!(<#errors as #krate::ErrorSet>::Unavailable);
                let code = Variant {
                    ident: ident.clone(),
                    origin: code.to_string(),
                    payload: Some(code),
                    doc: doc.clone(),
                };
                let unavailable = Variant {
                    ident,
                    origin: unavailable.to_string(),
                    payload: Some(unavailable),
                    doc,
                };

                add(&mut self.code_variants, code, span)?;
                add(&mut self.unavailable_variants, unavailable, span)
            }
            _ => Ok(()),
        }
    }
}
