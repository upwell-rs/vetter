//! The kind of a validation failure and the code types that extend it.

use std::fmt::{self, Debug, Display, Formatter};
use std::hash::Hash;

/// A user-defined code type, reported through [`ErrorKind::Custom`].
///
/// Implemented by `#[derive(vetter::Code)]` on a plain enum, so a rule names a variant and a
/// renamed variant is a compile error, never a stale string.
pub trait Code: Copy + Eq + Hash + Debug + Send + Sync + 'static {}

/// The code type of anything that reports built-in kinds only.
///
/// Uninhabited, so `ErrorKind::<NoCode>::Custom` can never occur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoCode {}

impl Code for NoCode {}

/// What went wrong, as a small `Copy` enum to match on, in the style of `std::io::ErrorKind`.
///
/// The built-in kinds are shared by every type; only [`ErrorKind::Custom`] carries a per-type
/// code, so generic code can match the built-ins without knowing `C`.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorKind<C = NoCode> {
    /// A required value is absent.
    Missing,
    /// A length is outside its bounds.
    Length,
    /// A value is outside its range.
    Range,
    /// A string does not match its pattern.
    Pattern,
    /// A value is not one of the allowed values.
    OneOf,
    /// A user-defined rule failed, identified by its code.
    Custom(C),
    /// A validator could not run, so nothing is known about the value.
    Unavailable,
    /// A failure no other kind describes.
    Other,
}

impl<C> ErrorKind<C> {
    /// Maps the custom code, keeping every built-in kind.
    pub fn map_code<D>(self, map: impl FnOnce(C) -> D) -> ErrorKind<D> {
        match self {
            Self::Missing => ErrorKind::Missing,
            Self::Length => ErrorKind::Length,
            Self::Range => ErrorKind::Range,
            Self::Pattern => ErrorKind::Pattern,
            Self::OneOf => ErrorKind::OneOf,
            Self::Custom(code) => ErrorKind::Custom(map(code)),
            Self::Unavailable => ErrorKind::Unavailable,
            Self::Other => ErrorKind::Other,
        }
    }

    /// Whether the value itself is wrong, as opposed to a check that could not run.
    pub fn is_invalid_input(&self) -> bool {
        !matches!(self, Self::Unavailable)
    }
}

impl<C: Debug> Display for ErrorKind<C> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("required value missing"),
            Self::Length => f.write_str("length out of bounds"),
            Self::Range => f.write_str("value out of range"),
            Self::Pattern => f.write_str("pattern mismatch"),
            Self::OneOf => f.write_str("value not allowed"),
            Self::Custom(code) => write!(f, "custom rule `{code:?}` failed"),
            Self::Unavailable => f.write_str("validator unavailable"),
            Self::Other => f.write_str("invalid value"),
        }
    }
}

#[cfg(test)]
mod tests;
