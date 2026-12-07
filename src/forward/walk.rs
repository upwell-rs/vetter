//! The two walks shared by every container: fail fast and collect all.

use crate::error::{Segment, ValidationError, ValidationErrors};
use crate::validate::Validate;

/// Validates entries in order and returns the first failure, prefixed with its segment.
///
/// `segment` runs on failure only, so a passing walk builds and copies nothing.
pub(crate) fn first<'a, C, T, K>(
    entries: impl IntoIterator<Item = (K, &'a T)>,
    cx: &C,
    segment: impl Fn(K) -> Segment,
) -> Result<(), ValidationError<T::Errors>>
where
    C: ?Sized,
    T: Validate<C> + ?Sized + 'a,
{
    for (key, item) in entries {
        if let Err(error) = item.validate_in(cx) {
            return Err(error.at(segment(key)));
        }
    }

    Ok(())
}

/// Validates every entry and collects the failures in order, each prefixed with its segment.
pub(crate) fn all<'a, C, T, K>(
    entries: impl IntoIterator<Item = (K, &'a T)>,
    cx: &C,
    segment: impl Fn(K) -> Segment,
) -> Result<(), ValidationErrors<T::Errors>>
where
    C: ?Sized,
    T: Validate<C> + ?Sized + 'a,
{
    let mut errors = ValidationErrors::new();

    for (key, item) in entries {
        if let Err(inner) = item.validate_all_in(cx) {
            errors.append(inner.at(segment(key)));
        }
    }

    errors.into_result()
}
