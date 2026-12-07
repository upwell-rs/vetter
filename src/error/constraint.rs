//! What a rule requires, described for errors, schemas and OpenAPI.

use std::fmt::{self, Display, Formatter};

/// What a rule requires. Built in const contexts, and never holds a validated value.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Constraint {
    /// Inclusive bounds on a value.
    Range {
        /// The smallest allowed value.
        min: Option<Number>,
        /// The largest allowed value.
        max: Option<Number>,
    },
    /// Inclusive bounds on a length.
    Length {
        /// The shortest allowed length.
        min: Option<usize>,
        /// The longest allowed length.
        max: Option<usize>,
    },
    /// The allowed values.
    OneOf(Literals),
    /// The regular expression a string must match.
    Pattern(&'static str),
    /// A check that describes no constraint, such as a custom function.
    Opaque,
}

/// A numeric bound, widened so one type describes every primitive.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    /// A signed integer bound.
    Int(i128),
    /// An unsigned integer bound.
    UInt(u128),
    /// A single-precision bound, kept as written so it displays as written.
    F32(f32),
    /// A double-precision bound.
    Float(f64),
}

/// A static list of allowed literal values.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Literals {
    /// Allowed strings.
    Str(&'static [&'static str]),
    /// Allowed signed integers.
    Int(&'static [i128]),
    /// Allowed unsigned integers.
    UInt(&'static [u128]),
    /// Allowed characters.
    Char(&'static [char]),
}

impl Display for Number {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(value) => Display::fmt(value, f),
            Self::UInt(value) => Display::fmt(value, f),
            Self::F32(value) => Display::fmt(value, f),
            Self::Float(value) => Display::fmt(value, f),
        }
    }
}

impl Display for Literals {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Str(items) => write_list(f, items),
            Self::Int(items) => write_list(f, items),
            Self::UInt(items) => write_list(f, items),
            Self::Char(items) => write_list(f, items),
        }
    }
}

/// Writes `[a, b, c]`.
fn write_list<T: Display>(f: &mut Formatter<'_>, items: &[T]) -> fmt::Result {
    f.write_str("[")?;

    for (position, item) in items.iter().enumerate() {
        if position > 0 {
            f.write_str(", ")?;
        }

        Display::fmt(item, f)?;
    }

    f.write_str("]")
}

impl Display for Constraint {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Range {
                min: Some(min),
                max: Some(max),
            } => write!(f, "between {min} and {max}"),
            Self::Range {
                min: Some(min),
                max: None,
            } => write!(f, "at least {min}"),
            Self::Range {
                min: None,
                max: Some(max),
            } => write!(f, "at most {max}"),
            Self::Range {
                min: None,
                max: None,
            } => f.write_str("any value"),
            Self::Length {
                min: Some(min),
                max: Some(max),
            } if min == max => write!(f, "exactly {min}"),
            Self::Length {
                min: Some(min),
                max: Some(max),
            } => write!(f, "between {min} and {max}"),
            Self::Length {
                min: Some(min),
                max: None,
            } => write!(f, "at least {min}"),
            Self::Length {
                min: None,
                max: Some(max),
            } => write!(f, "at most {max}"),
            Self::Length {
                min: None,
                max: None,
            } => f.write_str("any length"),
            Self::OneOf(literals) => write!(f, "one of {literals}"),
            Self::Pattern(source) => write!(f, "matching /{source}/"),
            Self::Opaque => f.write_str("custom check"),
        }
    }
}

#[cfg(test)]
mod tests;
