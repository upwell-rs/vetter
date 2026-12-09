//! The streams behind [`ValidateAsync::violations_async_in`](crate::ValidateAsync): each unit of
//! a walk hands out its violations as soon as it finishes.
//!
//! A unit is a sync check whose violations are already known ([`Errors`]), an async check
//! ([`Finished`]) or a nested value's own stream ([`Gated`], [`Lifted`]). A struct merges its
//! units two at a time with [`Merge`], which allocates nothing; a collection merges its elements
//! with [`Unordered`], one boxed stream and one waker each. Both first poll their units in
//! position order, so permits are asked for in the same order as by the fail-fast joins.
//!
//! Each violation travels with the key of its unit: the unit's [`Position`], numbered in
//! declaration order as the walk is built, marked as a sync unit's or an async check's.
//! [`collected`] puts a whole walk's sync violations first, as [`SyncFirst`] does for the stream,
//! then the rest in the order the walk hands them out; [`sorted`] puts them all back in position
//! order.

mod collect;
mod merge;
mod position;
mod sync_first;
mod units;

#[cfg(test)]
mod tests;

pub use collect::collected;
pub(crate) use collect::sorted;
pub use merge::Merge;
pub(crate) use merge::Unordered;
pub use position::Position;
pub(crate) use sync_first::SyncFirst;
pub use units::{Errors, Finished, Gated, Lifted};
