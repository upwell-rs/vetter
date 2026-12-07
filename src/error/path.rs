//! Where in a value a failure happened, such as `server.tls.port` or `items[3].name`.

use std::fmt::{self, Debug, Display, Formatter, Write};

/// The most characters of a map key that `Display` shows.
const KEY_DISPLAY_LIMIT: usize = 64;

/// One step of a [`Path`].
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Segment {
    /// A named field.
    Field(&'static str),
    /// A position in a sequence.
    Index(usize),
    /// A map key, copied only when an error unwinds through the map.
    ///
    /// `Display` shows an identifier-like key bare, as `key`, and any other as `["key"]`, escaped
    /// and cut to 64 characters; the segment itself keeps the exact key. Inside a [`Path`] an
    /// identifier-like key is joined with a dot like a field (`servers.web`), and a quoted key
    /// follows its parent directly (`servers["a.b"]`).
    Key(Box<str>),
}

/// Where in a value a failure happened, from the outermost field to the innermost.
///
/// Built only on failure, one segment at a time while the error unwinds, so the innermost
/// segment is pushed first.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Path {
    reversed: Vec<Segment>,
}

impl Path {
    /// The segments, outermost first.
    pub fn segments(&self) -> impl DoubleEndedIterator<Item = &Segment> + ExactSizeIterator {
        self.reversed.iter().rev()
    }

    /// Whether the failure is on the validated value itself.
    pub fn is_empty(&self) -> bool {
        self.reversed.is_empty()
    }

    /// Adds `segment` as the new outermost step.
    pub(crate) fn push_outer(&mut self, segment: Segment) {
        self.reversed.push(segment);
    }
}

impl Segment {
    /// Whether a [`Path`] separates this segment from the one before it with a dot.
    fn joins_with_dot(&self) -> bool {
        match self {
            Self::Field(_) => true,
            Self::Index(_) => false,
            Self::Key(key) => is_identifier(key),
        }
    }
}

impl Display for Segment {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(name) => f.write_str(name),
            Self::Index(position) => write!(f, "[{position}]"),
            Self::Key(key) if is_identifier(key) => f.write_str(key),
            Self::Key(key) => write_quoted_key(f, key),
        }
    }
}

/// Whether `key` reads as a field name: ASCII letters, digits and `_`, not starting with a digit,
/// and short enough to show whole.
fn is_identifier(key: &str) -> bool {
    let mut chars = key.chars();
    let starts_well = chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');

    starts_well
        && key.len() <= KEY_DISPLAY_LIMIT
        && chars.all(|next| next.is_ascii_alphanumeric() || next == '_')
}

/// Writes `["key"]` with the key escaped and cut to the display limit.
fn write_quoted_key(f: &mut Formatter<'_>, key: &str) -> fmt::Result {
    f.write_str("[\"")?;

    for character in key.chars().take(KEY_DISPLAY_LIMIT) {
        write!(f, "{}", character.escape_debug())?;
    }

    if key.chars().nth(KEY_DISPLAY_LIMIT).is_some() {
        f.write_char('…')?;
    }

    f.write_str("\"]")
}

impl Display for Path {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (position, segment) in self.segments().enumerate() {
            if position > 0 && segment.joins_with_dot() {
                f.write_str(".")?;
            }

            Display::fmt(segment, f)?;
        }

        Ok(())
    }
}

/// Prints the `Display` form, outermost first, as `Path("servers.web.port")`.
impl Debug for Path {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Path").field(&self.to_string()).finish()
    }
}

#[cfg(test)]
mod tests;
