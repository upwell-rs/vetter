//! The walk shared by every container: each entry under its own segment.

use std::ops::ControlFlow;

use crate::error::Segment;
use crate::validate::{Sink, Validate};

/// Walks entries in order, handing each violation to `sink` prefixed with its segment, and
/// stops when the sink does.
///
/// `segment` runs when a violation is reported only, so a passing walk builds and copies nothing.
pub(crate) fn each<'a, C, T, K>(
    entries: impl IntoIterator<Item = (K, &'a T)>,
    cx: &C,
    sink: &mut Sink<'_, T::Errors>,
    segment: impl Fn(K) -> Segment,
) -> ControlFlow<()>
where
    C: ?Sized,
    T: Validate<C> + ?Sized + 'a,
    K: Copy,
{
    entries.into_iter().try_for_each(|(key, item)| {
        item.violations_in(cx, &mut |error| sink(error.at(segment(key))))
    })
}
