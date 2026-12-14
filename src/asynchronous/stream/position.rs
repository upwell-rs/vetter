//! The positions a streaming walk numbers its units with.

use std::mem;

/// The next position of a streaming walk, which the walk's next unit takes.
///
/// Positions rise in declaration order, so sorting a walk's violations by their `key` gives the
/// order of `validate_all_in`. Only this crate makes and advances one: a walk starts at
/// [`FIRST`](Self::FIRST), and `AsyncChecks::check_each_async_in` takes one and returns the
/// position after its units. A usize at run time, reachable from outside only through
/// `__private`.
#[derive(Debug)]
pub struct Position(usize);

impl Position {
    /// Where a walk starts.
    pub const FIRST: Self = Self(0);

    /// Takes the position for one unit and moves on to the next.
    pub(crate) fn take(&mut self) -> usize {
        let next = self.0 + 1;

        mem::replace(&mut self.0, next)
    }

    /// Runs the walk `walk` from here and moves on to the position after its units.
    pub(crate) fn walk<S>(&mut self, walk: impl FnOnce(Self) -> (S, Self)) -> S {
        let (walked, rest) = walk(Self(self.0));

        *self = rest;

        walked
    }

    /// [`walk`](Self::walk) for a walk that may not run: on `Err` it stays where it was.
    pub(crate) fn try_walk<S, X>(
        &mut self,
        walk: impl FnOnce(Self) -> Result<(S, Self), X>,
    ) -> Result<S, X> {
        let (walked, rest) = walk(Self(self.0))?;

        *self = rest;

        Ok(walked)
    }
}

/// The key the violations of the unit at `position` carry: the position doubled, plus one for an
/// async check's, so ordering by key orders by position, and [`is_check`] tells the two apart.
pub(crate) const fn key(position: usize, check: bool) -> usize {
    position << 1 | check as usize
}

/// Whether `key` is an async check's rather than a sync unit's; see [`key`].
pub(crate) const fn is_check(key: usize) -> bool {
    key & 1 == 1
}

/// Puts sync violations, each with its key, in position order. The sort is stable, so the
/// violations of one unit keep the order it found them in; nothing is sorted, or allocated, when
/// they are in order already.
pub(crate) fn in_position_order<T>(found: &mut [(usize, T)]) {
    if !found.is_sorted_by_key(|(key, _)| *key) {
        found.sort_by_key(|(key, _)| *key);
    }
}
