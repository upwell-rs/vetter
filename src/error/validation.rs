//! One validation failure.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::io;

use crate::error::{Builtin, Constraint, ErrorKind, ErrorSet, Path, RuleEntry, Segment};

/// One validation failure: a kind to match on, plus the path and constraint to display.
///
/// Pointer-sized, so `Result<(), ValidationError>` costs nothing on success. It is `'static`,
/// `Send` and `Sync`, and never holds or prints the validated value. `Display` and `Debug` show
/// the rule (the validator's name) and that a check was unavailable, never the validator's own
/// error: that stays reachable through [`unavailable`](Self::unavailable) and `source()`.
#[must_use]
pub struct ValidationError<E: ErrorSet = Builtin> {
    inner: Box<Inner<E>>,
}

/// The boxed internals of a [`ValidationError`].
struct Inner<E: ErrorSet> {
    kind: ErrorKind<E::Code>,
    rule: &'static str,
    constraint: Option<Constraint>,
    path: Path,
    unavailable: Option<E::Unavailable>,
}

impl<E: ErrorSet> ValidationError<E> {
    /// A failure of the rule described by `entry`, at the entry's field.
    pub fn from_entry(entry: &'static RuleEntry<E::Code>) -> Self {
        let error = Self::new(entry.kind, entry.rule, Some(entry.constraint), None);

        if entry.field.is_empty() {
            return error;
        }

        error.at(Segment::Field(entry.field))
    }

    /// A failure of `kind` reported by `rule`, with no constraint to show.
    ///
    /// [`ErrorKind::Unavailable`] describes a check that could not run, which this constructor
    /// cannot carry a cause for, so it becomes [`ErrorKind::Other`]; use
    /// [`unavailable_because`](Self::unavailable_because) for that case.
    pub fn invalid(kind: ErrorKind<E::Code>, rule: &'static str) -> Self {
        let kind = match kind {
            ErrorKind::Unavailable => ErrorKind::Other,
            kind => kind,
        };

        Self::new(kind, rule, None, None)
    }

    /// A check by `rule` that could not run because of `cause`.
    pub fn unavailable_because(cause: E::Unavailable, rule: &'static str) -> Self {
        Self::new(ErrorKind::Unavailable, rule, None, Some(cause))
    }

    fn new(
        kind: ErrorKind<E::Code>,
        rule: &'static str,
        constraint: Option<Constraint>,
        unavailable: Option<E::Unavailable>,
    ) -> Self {
        Self {
            inner: Box::new(Inner {
                kind,
                rule,
                constraint,
                path: Path::default(),
                unavailable,
            }),
        }
    }

    /// Prefixes the path with `segment`, as the error unwinds out of a field or element.
    pub fn at(mut self, segment: Segment) -> Self {
        self.inner.path.push_outer(segment);
        self
    }

    /// Converts into a parent type's error set, as a nested field reports into its parent.
    pub fn map_errors<F: ErrorSet>(
        self,
        code: impl FnOnce(E::Code) -> F::Code,
        unavailable: impl FnOnce(E::Unavailable) -> F::Unavailable,
    ) -> ValidationError<F> {
        let Inner {
            kind,
            rule,
            constraint,
            path,
            unavailable: cause,
        } = *self.inner;

        ValidationError {
            inner: Box::new(Inner {
                kind: kind.map_code(code),
                rule,
                constraint,
                path,
                unavailable: cause.map(unavailable),
            }),
        }
    }

    /// What went wrong.
    pub fn kind(&self) -> ErrorKind<E::Code> {
        self.inner.kind
    }

    /// The identifier of the rule or validator that failed.
    pub fn rule(&self) -> &'static str {
        self.inner.rule
    }

    /// Where the failure happened, relative to the validated value.
    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    /// What the failed rule requires, when it describes one.
    pub fn constraint(&self) -> Option<&Constraint> {
        self.inner.constraint.as_ref()
    }

    /// Why a validator could not run, typed, when the kind is [`ErrorKind::Unavailable`].
    pub fn unavailable(&self) -> Option<&E::Unavailable> {
        self.inner.unavailable.as_ref()
    }
}

impl<E: ErrorSet> Display for ValidationError<E> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let inner = &*self.inner;

        if !inner.path.is_empty() {
            write!(f, "{}: ", inner.path)?;
        }

        write!(f, "{}", inner.kind)?;

        match inner.constraint {
            Some(Constraint::Opaque) | None => Ok(()),
            Some(constraint) => write!(f, " ({constraint})"),
        }
    }
}

impl<E: ErrorSet> Debug for ValidationError<E> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("ValidationError")
            .field("kind", &self.inner.kind)
            .field("rule", &self.inner.rule)
            .field("constraint", &self.inner.constraint)
            .field("path", &self.inner.path)
            .field("unavailable", &self.inner.unavailable.is_some())
            .finish()
    }
}

impl<E: ErrorSet> Error for ValidationError<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner
            .unavailable
            .as_ref()
            .map(|cause| cause as &(dyn Error + 'static))
    }
}

impl<E: ErrorSet> From<ValidationError<E>> for io::Error {
    fn from(error: ValidationError<E>) -> Self {
        let kind = if error.kind().is_invalid_input() {
            io::ErrorKind::InvalidInput
        } else {
            io::ErrorKind::Other
        };

        Self::new(kind, error)
    }
}

#[cfg(test)]
mod tests;
