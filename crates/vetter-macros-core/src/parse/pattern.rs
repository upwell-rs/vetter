//! The `pattern` rule's expression: anchored to the whole value, and checked at compile time.

use syn::LitStr;

/// `source` anchored to match the whole value: `^(?:source)$`.
///
/// When `source` ends in a verbose-mode (`x` flag) comment, a newline goes before the `)`, or the
/// comment would swallow it; in that mode the newline is whitespace, which the regex ignores.
/// This is the one place both the compile-time check and the emitted literal anchor a pattern.
pub(crate) fn anchored(source: &str) -> String {
    match ends_in_comment(source) {
        true => format!("^(?:{source}\n)$"),
        false => format!("^(?:{source})$"),
    }
}

/// Whether `source` ends in a verbose-mode comment; `false` when it does not parse, which
/// [`check_pattern`] reports.
#[cfg(feature = "regex")]
fn ends_in_comment(source: &str) -> bool {
    regex_syntax::ast::parse::Parser::new()
        .parse_with_comments(source)
        .is_ok_and(|parsed| {
            parsed
                .comments
                .iter()
                .any(|comment| comment.span.end.offset == source.len())
        })
}

/// Without the `regex` feature a `pattern` is a compile error anyway, so plain anchoring does.
#[cfg(not(feature = "regex"))]
fn ends_in_comment(_source: &str) -> bool {
    false
}

/// Rejects a `pattern` that is not a valid regular expression, alone or anchored, at its literal.
#[cfg(feature = "regex")]
pub(super) fn check_pattern(source: &LitStr) -> syn::Result<()> {
    let value = source.value();
    let invalid = |error| syn::Error::new(source.span(), format!("invalid `pattern`: {error}"));

    regex_syntax::parse(&value).map_err(invalid)?;
    regex_syntax::parse(&anchored(&value)).map_err(invalid)?;

    Ok(())
}

/// Without the `regex` feature a `pattern` is a compile error anyway, so nothing is checked.
#[cfg(not(feature = "regex"))]
pub(super) fn check_pattern(_source: &LitStr) -> syn::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests;
