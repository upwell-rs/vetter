//! Typed, declarative validation with static dispatch and no allocation on success.
//!
//! Rules are attributes on types (`#[derive(Validate)]`) that expand to direct comparisons.
//! Errors follow `std::io::Error`: a small [`ErrorKind`] to match on, plus a [`Path`] and a
//! [`Constraint`] to display. They never contain the offending value.
//!
//! # Implementing `Validate` by hand
//!
//! The derive writes one method, [`Validate::violations_in`]: it walks every rule in declaration
//! order and hands each violation to a [`Sink`], which returns `Break` to stop the walk.
//! [`validate_in`](Validate::validate_in) and [`validate_all_in`](Validate::validate_all_in) are
//! provided over it and not meant to be overridden. A nested value is walked with a sink that adds
//! the field's segment to each violation.
//!
//! Before `violations_in`, a hand-written impl wrote both walks:
//!
//! ```ignore
//! impl Validate for Port {
//!     fn validate_in(&self, _cx: &()) -> Result<(), ValidationError<Builtin>> {
//!         match self.0 {
//!             0 => Err(ValidationError::from_entry(&Self::RULES[0])),
//!             _ => Ok(()),
//!         }
//!     }
//!
//!     fn validate_all_in(&self, cx: &()) -> Result<(), ValidationErrors<Builtin>> {
//!         self.validate_in(cx).map_err(Into::into)
//!     }
//! }
//! ```
//!
//! Now it writes the one walk:
//!
//! ```
//! use std::ops::ControlFlow;
//!
//! use vetter::{
//!     Builtin, Constraint, ErrorKind, ErrorSet, RuleEntry, RuleTable, Segment, Sink, Validate,
//!     ValidateExt, ValidationError,
//! };
//!
//! struct Port(u16);
//!
//! impl RuleTable for Port {
//!     type Errors = Builtin;
//!
//!     const RULES: &'static [RuleEntry<<Builtin as ErrorSet>::Code>] =
//!         &[RuleEntry::new("port", "range", ErrorKind::Range, Constraint::Opaque)];
//! }
//!
//! impl Validate for Port {
//!     fn violations_in(&self, _cx: &(), sink: &mut Sink<'_, Builtin>) -> ControlFlow<()> {
//!         if self.0 == 0 {
//!             sink(ValidationError::from_entry(&Self::RULES[0]))?;
//!         }
//!
//!         ControlFlow::Continue(())
//!     }
//! }
//!
//! struct Ports(Vec<Port>);
//!
//! impl RuleTable for Ports {
//!     type Errors = Builtin;
//!
//!     const RULES: &'static [RuleEntry<<Builtin as ErrorSet>::Code>] = Port::RULES;
//! }
//!
//! impl Validate for Ports {
//!     fn violations_in(&self, cx: &(), sink: &mut Sink<'_, Builtin>) -> ControlFlow<()> {
//!         self.0
//!             .violations_in(cx, &mut |error| sink(error.at(Segment::Field("ports"))))
//!     }
//! }
//!
//! let ports = Ports(vec![Port(80), Port(0), Port(0)]);
//!
//! assert_eq!(ports.validate().expect_err("zero").path().to_string(), "ports[1].port");
//! assert_eq!(ports.validate_all().expect_err("zeros").len(), 2);
//! ```

mod error;
mod forward;
mod measure;
mod resolve;
pub mod rule;
mod validate;
mod validator;

#[cfg(feature = "async")]
mod asynchronous;

#[doc(hidden)]
pub mod __private;

pub use error::{
    Builtin, Code, Constraint, ErrorKind, ErrorSet, Literals, NoCode, Number, Path, PathKey,
    RuleEntry, Segment, ValidationError, ValidationErrors,
};
pub use measure::{Compare, Len};
pub use resolve::{Cause, Resolve, ResolveError};
pub use rule::Rule;
pub use validate::{RuleTable, Sink, Validate, ValidateExt};
pub use validator::{Outcome, Validator};

#[cfg(feature = "async")]
pub use asynchronous::{
    AsyncChecks, AsyncValidator, DEFAULT_ASYNC_LIMIT, Limit, Permits, SyncPassed, Unbounded,
    ValidateAsync,
};

#[cfg(feature = "derive")]
pub use vetter_macros::{Code, Validate};

/// Compiles and runs the README's example as a doctest.
#[cfg(all(doctest, feature = "derive"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
