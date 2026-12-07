//! How a validation context hands out validators.

use std::any::type_name;
use std::error::Error;
use std::fmt;

/// A context that can hand out the validator `V`.
///
/// `()` implements none. Integrations implement it on a context type they own, such as a DI
/// scope newtype: `impl<V: FromContainer> Resolve<V> for ValidationScope`.
pub trait Resolve<V> {
    /// Produces the validator for one validation.
    fn resolve(&self) -> Result<V, ResolveError>;
}

/// A validator could not be produced by its context.
///
/// Names the validator's type, never a value. The source is the context's own error, boxed
/// because the core cannot know which DI container produced it. `Display` and `Debug` leave the
/// source out; it stays reachable through [`Error::source`].
#[must_use]
pub struct ResolveError {
    validator: &'static str,
    source: Option<Box<dyn Error + Send + Sync + 'static>>,
}

impl ResolveError {
    /// The validator `V` could not be resolved.
    pub fn of<V: ?Sized>() -> Self {
        Self {
            validator: type_name::<V>(),
            source: None,
        }
    }

    /// Attaches the context's own error as the source.
    pub fn with_source(mut self, source: impl Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }

    /// The type name of the validator that could not be resolved.
    pub fn validator(&self) -> &'static str {
        self.validator
    }
}

impl fmt::Debug for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolveError")
            .field("validator", &self.validator)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "validator `{}` could not be resolved", self.validator)
    }
}

impl Error for ResolveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn Error + 'static))
    }
}

/// Why a field's validator could not run: it was not resolved, or it ran and failed.
///
/// `Debug` never prints the validator's own error. Both variants are transparent in `Display` and
/// [`Error::source`]: [`Cause::Unresolved`] displays as its [`ResolveError`] and
/// [`Cause::Failed`] as the validator's error, and each has that error's source as its own, so a
/// chain reporter prints the message once. The validator's error stays reachable by matching
/// [`Cause::Failed`].
#[must_use]
pub enum Cause<E> {
    /// The context could not produce the validator.
    Unresolved(ResolveError),
    /// The validator ran and could not complete its check.
    Failed(E),
}

impl<E> fmt::Debug for Cause<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unresolved(error) => f.debug_tuple("Unresolved").field(error).finish(),
            Self::Failed(_) => f.write_str("Failed(..)"),
        }
    }
}

impl<E: fmt::Display> fmt::Display for Cause<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unresolved(error) => fmt::Display::fmt(error, f),
            Self::Failed(error) => fmt::Display::fmt(error, f),
        }
    }
}

impl<E: Error + 'static> Error for Cause<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unresolved(error) => error.source(),
            Self::Failed(error) => error.source(),
        }
    }
}

#[cfg(test)]
mod tests;
