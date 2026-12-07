//! Typed, declarative validation with static dispatch and no allocation on success.
//!
//! Rules are attributes on types (`#[derive(Validate)]`) that expand to direct comparisons.
//! Errors follow `std::io::Error`: a small kind to match on, plus a constraint to display. They
//! never contain the offending value.
