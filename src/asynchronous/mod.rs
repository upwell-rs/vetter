//! Async validators, for the occasional check that needs I/O.
//!
//! Native `async fn` in traits with `Send` futures and no runtime. Sync rules run first; async
//! checks then run concurrently through hand-written joins and streams, bounded by a [`Permits`]
//! source.

mod forward;
pub(crate) mod join;
mod limit;
mod optional;
mod slots;
pub(crate) mod stream;
mod traits;

#[cfg(test)]
mod tests;

pub use limit::{DEFAULT_ASYNC_LIMIT, Limit, Permits, Unbounded};
pub use traits::{AsyncChecks, AsyncValidator, SyncPassed, ValidateAsync};
