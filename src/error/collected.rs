//! Every violation of one validation, in the order found.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::slice::Iter;
use std::vec::IntoIter;

use crate::error::{Builtin, ErrorSet, Segment, ValidationError};

/// Every violation of one validation, in the order found, each independently matchable.
#[must_use]
pub struct ValidationErrors<E: ErrorSet = Builtin> {
    errors: Vec<ValidationError<E>>,
}

impl<E: ErrorSet> ValidationErrors<E> {
    /// No violations yet.
    pub fn new() -> Self {
        Self { errors: Vec::new() }
    }

    /// Adds one violation.
    pub fn push(&mut self, error: ValidationError<E>) {
        self.errors.push(error);
    }

    /// Adds every violation of `other`, in order.
    pub fn append(&mut self, other: Self) {
        self.errors.extend(other.errors);
    }

    /// `Ok` when no violation was collected, so a collecting walk ends with `errors.into_result()`.
    pub fn into_result(self) -> Result<(), Self> {
        if self.errors.is_empty() {
            return Ok(());
        }

        Err(self)
    }

    /// The first violation found, if any.
    pub fn first(&self) -> Option<&ValidationError<E>> {
        self.errors.first()
    }

    /// The violations, in the order found.
    pub fn iter(&self) -> Iter<'_, ValidationError<E>> {
        self.errors.iter()
    }

    /// How many violations were collected.
    pub fn len(&self) -> usize {
        self.errors.len()
    }

    /// Whether no violation was collected.
    pub fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }

    /// Prefixes every path with `segment`, as the errors unwind out of a field or element.
    pub fn at(self, segment: Segment) -> Self {
        Self {
            errors: self
                .errors
                .into_iter()
                .map(|error| error.at(segment.clone()))
                .collect(),
        }
    }

    /// Converts every error into a parent type's error set.
    pub fn map_errors<F: ErrorSet>(
        self,
        code: impl Fn(E::Code) -> F::Code,
        unavailable: impl Fn(E::Unavailable) -> F::Unavailable,
    ) -> ValidationErrors<F> {
        ValidationErrors {
            errors: self
                .errors
                .into_iter()
                .map(|error| error.map_errors(&code, &unavailable))
                .collect(),
        }
    }
}

impl<E: ErrorSet> Default for ValidationErrors<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: ErrorSet> From<ValidationError<E>> for ValidationErrors<E> {
    fn from(error: ValidationError<E>) -> Self {
        Self {
            errors: vec![error],
        }
    }
}

impl<E: ErrorSet> IntoIterator for ValidationErrors<E> {
    type Item = ValidationError<E>;
    type IntoIter = IntoIter<ValidationError<E>>;

    fn into_iter(self) -> Self::IntoIter {
        self.errors.into_iter()
    }
}

impl<'a, E: ErrorSet> IntoIterator for &'a ValidationErrors<E> {
    type Item = &'a ValidationError<E>;
    type IntoIter = Iter<'a, ValidationError<E>>;

    fn into_iter(self) -> Self::IntoIter {
        self.errors.iter()
    }
}

impl<E: ErrorSet> Display for ValidationErrors<E> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (position, error) in self.errors.iter().enumerate() {
            if position > 0 {
                f.write_str("\n")?;
            }

            Display::fmt(error, f)?;
        }

        Ok(())
    }
}

impl<E: ErrorSet> Debug for ValidationErrors<E> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(&self.errors).finish()
    }
}

impl<E: ErrorSet> Error for ValidationErrors<E> {}

#[cfg(test)]
mod tests;
