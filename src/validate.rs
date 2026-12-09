//! The [`Validate`] trait and its context-free shorthand.

use std::ops::ControlFlow;

use crate::error::{ErrorSet, RuleEntry, ValidationError, ValidationErrors};

/// A type's static rule table and error set, independent of any validation context.
///
/// Separate from [`Validate`] so a parent type can name a nested type's error set without
/// naming the context it is validated in.
pub trait RuleTable {
    /// The custom codes and unavailable causes this type can report.
    type Errors: ErrorSet;

    /// One entry per rule, emitted at compile time; read by errors, schemas and OpenAPI.
    const RULES: &'static [RuleEntry<<Self::Errors as ErrorSet>::Code>];
}

/// Where a walk reports its violations; returning `Break` stops the walk.
///
/// A sink is passed as `&mut Sink` (a `&mut dyn FnMut`), so a nested value, a collection or a
/// recursive type adds no generic code per level. The call is dynamic only when a violation is
/// reported: a passing walk makes none and allocates nothing.
pub type Sink<'a, E> = dyn FnMut(ValidationError<E>) -> ControlFlow<()> + 'a;

/// A value that can check itself, resolving any validators it uses from the context `C`.
///
/// `C` is `()` when no validator is needed. A type that uses validators implements
/// `Validate<C>` only for contexts that can resolve them, so a missing validator is a compile
/// error.
///
/// The one required method, [`violations_in`](Validate::violations_in), walks every rule in
/// declaration order and hands each violation to a [`Sink`]. [`validate_in`](Validate::validate_in)
/// and [`validate_all_in`](Validate::validate_all_in) are built on it and are not meant to be
/// overridden: overriding either would let the three walks disagree.
pub trait Validate<C: ?Sized = ()>: RuleTable {
    /// Walks every rule in declaration order, handing each violation to `sink`.
    ///
    /// Returns `Break` as soon as the sink does, without running the remaining rules, and
    /// `Continue` when the walk finished. A walk that finds no violation never calls the sink.
    fn violations_in(&self, cx: &C, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()>;

    /// Fails fast: the first violation wins. Not meant to be overridden.
    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
        let mut first = None;

        let _ = self.violations_in(cx, &mut |error| {
            if first.is_none() {
                first = Some(error);
            }

            ControlFlow::Break(())
        });

        first.map_or(Ok(()), Err)
    }

    /// Collects every violation, for config reloads and form-style APIs. Not meant to be
    /// overridden.
    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
        let mut errors = ValidationErrors::new();

        let _ = self.violations_in(cx, &mut |error| {
            errors.push(error);

            ControlFlow::Continue(())
        });

        errors.into_result()
    }
}

/// Context-free shorthand for [`Validate<()>`], implemented for every such type.
pub trait ValidateExt: Validate<()> {
    /// Walks every rule, handing each violation to `sink`; `Break` stops the walk.
    fn violations(&self, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()> {
        self.violations_in(&(), sink)
    }

    /// Fails fast: the first violation wins.
    fn validate(&self) -> Result<(), ValidationError<Self::Errors>> {
        self.validate_in(&())
    }

    /// Collects every violation.
    fn validate_all(&self) -> Result<(), ValidationErrors<Self::Errors>> {
        self.validate_all_in(&())
    }
}

impl<T: Validate<()> + ?Sized> ValidateExt for T {}
