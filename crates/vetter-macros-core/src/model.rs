//! The typed model of a `#[derive(Validate)]` and `#[derive(Code)]` input.
//!
//! Nothing here is stringly typed: every node stores the user's own syntax and spans.
//!
//! Every type is `#[non_exhaustive]`: other crates read the model, and new attributes add fields
//! and variants without breaking them.

use proc_macro2::Span;
use syn::{Expr, Generics, Ident, LitStr, Member, Path, Type, Visibility};

/// A struct carrying `#[derive(Validate)]`.
#[derive(Clone)]
#[non_exhaustive]
pub struct Container {
    /// The type's name.
    pub ident: Ident,
    /// The type's visibility, which the generated items mirror.
    pub vis: Visibility,
    /// The type's generics and lifetimes.
    pub generics: Generics,
    /// The path to the vetter crate: `::vetter` unless `#[validate(crate = ...)]` says otherwise.
    pub crate_path: Path,
    /// The `#[validate(schema = path)]` functions, in source order.
    pub schema: Vec<Path>,
    /// The span of `#[validate(no_async)]`, which suppresses the async impl, when given.
    pub no_async: Option<Span>,
    /// Every field in declaration order, including those without rules.
    pub fields: Vec<Field>,
}

/// One field of a [`Container`].
#[derive(Clone)]
#[non_exhaustive]
pub struct Field {
    /// How to access the field: a name for named structs, an index for tuple structs.
    pub member: Member,
    /// The field's declared type.
    pub ty: Type,
    /// The name in the rule table: the identifier, or the index as a string such as `"0"`.
    pub name: String,
    /// Where the field is declared.
    pub span: Span,
    /// The field's rules in source order, across all of its `#[validate]` attributes.
    pub rules: Vec<Rule>,
}

/// One rule on a field, with the span of the key that introduced it.
#[derive(Clone)]
#[non_exhaustive]
pub struct Rule {
    /// The span of the rule's key, such as `range`.
    pub span: Span,
    /// What the rule requires.
    pub kind: RuleKind,
}

/// What a [`Rule`] requires.
#[derive(Clone)]
#[non_exhaustive]
pub enum RuleKind {
    /// `range(min = a, max = b)`: at least one bound.
    #[non_exhaustive]
    Range {
        /// The inclusive lower bound.
        min: Option<Expr>,
        /// The inclusive upper bound.
        max: Option<Expr>,
    },
    /// `length(min = a, max = b)` or `length(equal = n)`: at least one bound.
    #[non_exhaustive]
    Length {
        /// The inclusive lower bound.
        min: Option<Expr>,
        /// The inclusive upper bound.
        max: Option<Expr>,
        /// The exact length, never combined with `min` or `max`.
        equal: Option<Expr>,
    },
    /// `one_of(a, b, ...)`: one or more literals.
    OneOf(Vec<Expr>),
    /// `non_empty`.
    NonEmpty,
    /// `pattern = "regex"`: the whole value must match, as written; the expansion anchors it.
    Pattern(LitStr),
    /// `with = function`, optionally with `code = Code::Variant`.
    #[non_exhaustive]
    With {
        /// The `fn(&T) -> bool` to call.
        function: Path,
        /// The typed custom code a failure reports.
        code: Option<Path>,
    },
    /// `using = Type`: a synchronous validator resolved from the context.
    Using(Type),
    /// `async_using = Type`: an asynchronous validator. Without vetter's `async` feature the
    /// expansion turns it into a compile error.
    AsyncUsing(Type),
    /// `nested`: delegate to the field type's own `Validate` impl.
    Nested,
}

impl RuleKind {
    /// The attribute key that introduces the rule.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Range { .. } => "range",
            Self::Length { .. } => "length",
            Self::OneOf(_) => "one_of",
            Self::NonEmpty => "non_empty",
            Self::Pattern(_) => "pattern",
            Self::With { .. } => "with",
            Self::Using(_) => "using",
            Self::AsyncUsing(_) => "async_using",
            Self::Nested => "nested",
        }
    }
}

/// A fieldless enum carrying `#[derive(Code)]`.
#[derive(Clone)]
#[non_exhaustive]
pub struct CodeEnum {
    /// The enum's name.
    pub ident: Ident,
    /// The path to the vetter crate: `::vetter` unless `#[validate(crate = ...)]` says otherwise.
    pub crate_path: Path,
    /// The enum's visibility.
    pub vis: Visibility,
    /// The enum's generics.
    pub generics: Generics,
    /// The variants in declaration order.
    pub variants: Vec<Ident>,
}
