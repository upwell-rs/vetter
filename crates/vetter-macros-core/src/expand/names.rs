//! Generated names, and the syntactic type inspection the expansion relies on.

use proc_macro2::{Group, Ident, Punct, Spacing, Span, TokenStream, TokenTree};
use quote::{ToTokens, format_ident};
use syn::{GenericArgument, GenericParam, Generics, Lifetime, Path, PathArguments, Type};

use crate::model::Field;

/// The struct's own generic parameters, to spot field types that depend on them.
pub(super) struct Params {
    /// Lifetime names, without the apostrophe.
    lifetimes: Vec<Ident>,
    /// Type and const parameters, as the user wrote them.
    types: Vec<Ident>,
}

impl Params {
    /// Collects the parameters of `generics`.
    pub(super) fn new(generics: &Generics) -> Self {
        let mut lifetimes = Vec::new();
        let mut types = Vec::new();

        for param in &generics.params {
            match param {
                GenericParam::Lifetime(param) => lifetimes.push(param.lifetime.ident.clone()),
                GenericParam::Type(param) => types.push(param.ident.clone()),
                GenericParam::Const(param) => types.push(param.ident.clone()),
            }
        }

        Self { lifetimes, types }
    }

    /// Whether `tokens` name a type or const parameter of the struct.
    pub(super) fn mentions_type(&self, tokens: &impl ToTokens) -> bool {
        mentions(tokens.to_token_stream(), &|ident| {
            self.types.contains(ident)
        })
    }

    /// Whether `tokens` name a lifetime of the struct.
    pub(super) fn mentions_lifetime(&self, tokens: &impl ToTokens) -> bool {
        mentions_lifetime(tokens.to_token_stream(), &self.lifetimes)
    }

    /// `tokens` with every lifetime of the struct replaced by `'static`, so a generated item
    /// outside the struct's generics can name the type. Sound only where the trait is implemented
    /// for every lifetime and no `where` bound of the impl names the type, so the projection
    /// normalizes through that impl.
    pub(super) fn erase_lifetimes(&self, tokens: &impl ToTokens) -> TokenStream {
        replace(tokens.to_token_stream(), &self.lifetimes, &|_, span| {
            Ident::new("static", span)
        })
    }

    /// `tokens` with the struct's `n`th lifetime replaced by `'__v<n>`, and the names of those
    /// lifetimes, `'__v0` alone when the struct has none, to bind them in a `for<...>`.
    pub(super) fn bind_lifetimes(&self, tokens: &impl ToTokens) -> (Vec<Lifetime>, TokenStream) {
        let count = self.lifetimes.len().max(1);
        let names = (0..count)
            .map(|index| Lifetime {
                apostrophe: Span::call_site(),
                ident: bound_lifetime(index, Span::call_site()),
            })
            .collect();
        let replaced = replace(tokens.to_token_stream(), &self.lifetimes, &bound_lifetime);

        (names, replaced)
    }
}

/// The identifier of the `index`th lifetime bound by [`Params::bind_lifetimes`].
fn bound_lifetime(index: usize, span: Span) -> Ident {
    format_ident!("__v{index}", span = span)
}

/// Whether any identifier in `tokens` satisfies `matches`.
fn mentions(tokens: TokenStream, matches: &dyn Fn(&Ident) -> bool) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => matches(&ident),
        TokenTree::Group(group) => mentions(group.stream(), matches),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// Whether `tokens` name one of `lifetimes`.
fn mentions_lifetime(tokens: TokenStream, lifetimes: &[Ident]) -> bool {
    let mut apostrophe = false;

    for tree in tokens {
        match &tree {
            TokenTree::Ident(ident) if apostrophe && lifetimes.contains(ident) => return true,
            TokenTree::Group(group) if mentions_lifetime(group.stream(), lifetimes) => return true,
            _ => {}
        }

        apostrophe = matches!(&tree, TokenTree::Punct(punct) if is_apostrophe(punct));
    }

    false
}

/// Replaces each lifetime named in `lifetimes` by the name `rename` gives its index there.
fn replace(
    tokens: TokenStream,
    lifetimes: &[Ident],
    rename: &dyn Fn(usize, Span) -> Ident,
) -> TokenStream {
    let mut output = Vec::new();
    let mut apostrophe = false;

    for tree in tokens {
        let index = match &tree {
            TokenTree::Ident(ident) if apostrophe => {
                lifetimes.iter().position(|lifetime| lifetime == ident)
            }
            _ => None,
        };

        match (tree, index) {
            (TokenTree::Ident(ident), Some(index)) => {
                output.push(TokenTree::Ident(rename(index, ident.span())));
            }
            (TokenTree::Group(group), _) => {
                let mut replaced = Group::new(
                    group.delimiter(),
                    replace(group.stream(), lifetimes, rename),
                );

                replaced.set_span(group.span());
                output.push(TokenTree::Group(replaced));
            }
            (other, _) => output.push(other),
        }

        apostrophe = matches!(output.last(), Some(TokenTree::Punct(punct)) if is_apostrophe(punct));
    }

    output.into_iter().collect()
}

/// Whether `punct` starts a lifetime.
fn is_apostrophe(punct: &Punct) -> bool {
    punct.as_char() == '\'' && punct.spacing() == Spacing::Joint
}

/// Whether `tokens` mention `Self` or the identifier `name`, as a recursive field type does.
pub(super) fn mentions_self(tokens: &impl ToTokens, name: &Ident) -> bool {
    mentions(tokens.to_token_stream(), &|ident| {
        ident == "Self" || ident == name
    })
}

/// `snake_case` to `PascalCase`, for generated variants; a tuple index `0` becomes `Field0`,
/// and a raw `r#type` becomes `Type`.
pub(super) fn pascal(name: &str) -> String {
    let joined: String = name
        .strip_prefix("r#")
        .unwrap_or(name)
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();

            match chars.next() {
                Some(first) => first.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        })
        .collect();

    if joined.starts_with(|first: char| first.is_ascii_digit()) {
        return format!("Field{joined}");
    }

    joined
}

/// The variant `PascalCase(name)`, spanned at `span`.
pub(super) fn variant(name: &str, span: Span) -> Ident {
    format_ident!("{}", pascal(name), span = span)
}

/// The last identifier of `path`.
pub(super) fn last_ident(path: &Path) -> &Ident {
    &path
        .segments
        .last()
        .expect("a parsed path has at least one segment")
        .ident
}

/// The last identifier of a path type, such as `SkuKnown` in `checks::SkuKnown`.
pub(super) fn type_ident(ty: &Type) -> Option<&Ident> {
    match ty {
        Type::Path(path) if path.qself.is_none() => Some(last_ident(&path.path)),
        Type::Group(group) => type_ident(&group.elem),
        Type::Paren(paren) => type_ident(&paren.elem),
        _ => None,
    }
}

/// `T` when `ty` is `Option<T>`, spelled `Option`, `std::option::Option` or
/// `core::option::Option`.
pub(super) fn option_inner(ty: &Type) -> Option<&Type> {
    let path = match ty {
        Type::Path(path) if path.qself.is_none() => &path.path,
        Type::Group(group) => return option_inner(&group.elem),
        Type::Paren(paren) => return option_inner(&paren.elem),
        _ => return None,
    };
    let names: Vec<String> = path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect();
    let is_option = matches!(
        names
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .as_slice(),
        ["Option"] | ["std" | "core", "option", "Option"]
    );
    let last = path.segments.last()?;

    if !is_option {
        return None;
    }

    let PathArguments::AngleBracketed(arguments) = &last.arguments else {
        return None;
    };

    match arguments.args.first() {
        Some(GenericArgument::Type(inner)) if arguments.args.len() == 1 => Some(inner),
        _ => None,
    }
}

/// The type value rules and validators check: `T` for an `Option<T>` field, else the field type.
pub(super) fn value_type(field: &Field) -> &Type {
    option_inner(&field.ty).unwrap_or(&field.ty)
}
