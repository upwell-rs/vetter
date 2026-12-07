//! The `pattern` rule's support with the `regex` feature.

pub use regex::Regex;
pub use std::sync::LazyLock;

use crate::rule::Pattern;

/// The rule type of a `pattern` attribute.
pub type PatternRule = Pattern;

/// Compiles the regular expression of a `pattern` rule on first use.
///
/// # Panics
///
/// When `source` is not a valid regular expression. The derive checks the syntax at compile time,
/// so only an expression past the `regex` crate's size limit gets here.
pub fn compile_pattern(source: &str) -> Regex {
    Regex::new(source).expect("a `pattern` attribute holds a valid regular expression")
}

/// Builds the rule of a `pattern` attribute: a `static` compiled regex behind a `Pattern`.
///
/// The value must match as a whole, so the derive passes the expression anchored as
/// `^(?:source)$` to compile, while the rule and its errors keep the source as written.
#[doc(hidden)]
#[macro_export]
macro_rules! __vetter_pattern {
    ($source:literal, $anchored:literal) => {{
        static REGEX: $crate::__private::LazyLock<$crate::__private::Regex> =
            $crate::__private::LazyLock::new(|| $crate::__private::compile_pattern($anchored));

        $crate::rule::Pattern::new($source, &REGEX)
    }};
}
