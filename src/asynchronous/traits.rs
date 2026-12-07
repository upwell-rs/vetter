//! The async validation traits.

use std::error::Error;

use crate::asynchronous::limit::{Limit, Permits};
use crate::error::{Code, ValidationError, ValidationErrors};
use crate::validate::Validate;
use crate::validator::Outcome;

/// A [`Validator`](crate::Validator) whose check awaits, such as a lookup over the network.
///
/// A derived type calls it only with a value whose own sync rules passed: the value rules, `with`
/// functions and `using` validators of the same field, and those of every nested field it sits
/// in. Its calls may run concurrently with each other, each holding a permit of the validation
/// call's [`Permits`] source.
pub trait AsyncValidator<T: ?Sized>: Send + Sync {
    /// Why the check could not run.
    type Error: Error + Send + Sync + 'static;

    /// The custom codes it reports; [`NoCode`](crate::NoCode) for built-in kinds only.
    type Code: Code;

    /// Checks `value`. The future borrows the value and the validator while it runs.
    fn validate(
        &self,
        value: &T,
    ) -> impl Future<Output = Result<(), Outcome<Self::Error, Self::Code>>> + Send;
}

/// A value whose validation includes async checks.
///
/// Implemented for every [`AsyncChecks`] type that is `Sync`, in a `Sync` context.
///
/// The contract is per field: an async check sees a value only after that value's own sync
/// rules, the value rules, `with` functions and `using` validators of the same field, accepted
/// it. A nested field, such as a collection, is a field like any other: when its own rules fail,
/// nothing inside it gets an async check. Async checks of different fields and elements run
/// concurrently, each async validator call holding a permit: at most
/// [`DEFAULT_ASYNC_LIMIT`](crate::DEFAULT_ASYNC_LIMIT) at once per call by default, or as many as
/// the [`Permits`] source passed to a `_limited` method allows.
pub trait ValidateAsync<C: ?Sized = ()>: Validate<C> {
    /// Fails fast: the first violation wins.
    ///
    /// Every sync rule runs first, and any failure ends validation before an async check starts.
    /// Otherwise the async checks run concurrently; the first failure to finish wins, and the
    /// checks still running are dropped. Which failure that is can depend on timing.
    ///
    /// At most [`DEFAULT_ASYNC_LIMIT`](crate::DEFAULT_ASYNC_LIMIT) async validator calls run at
    /// once, counted by a [`Limit`] made for this call.
    fn validate_async_in(
        &self,
        cx: &C,
    ) -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send;

    /// Collects every violation.
    ///
    /// Every sync rule runs, nested values included. Then the async checks of every field and
    /// element whose own sync rules passed, and those of every nested field it sits in, run even
    /// when other fields failed. A nested field that failed its own rules is still walked for
    /// sync errors, but nothing inside it gets an async check. The violations come in position
    /// order, the order of [`validate_all_in`](Validate::validate_all_in), whatever order the
    /// checks finish in.
    ///
    /// At most [`DEFAULT_ASYNC_LIMIT`](crate::DEFAULT_ASYNC_LIMIT) async validator calls run at
    /// once, counted by a [`Limit`] made for this call.
    fn validate_all_async_in(
        &self,
        cx: &C,
    ) -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send;

    /// [`validate_async_in`](Self::validate_async_in), each async validator call holding a
    /// permit of `permits`: a [`Limit`] of another size, [`Unbounded`](crate::Unbounded), or a
    /// source shared with other validations.
    fn validate_async_limited_in(
        &self,
        cx: &C,
        permits: &impl Permits,
    ) -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send;

    /// [`validate_all_async_in`](Self::validate_all_async_in), each async validator call holding
    /// a permit of `permits`.
    fn validate_all_async_limited_in(
        &self,
        cx: &C,
        permits: &impl Permits,
    ) -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send;
}

/// Proof that the sync rules passed: [`AsyncChecks::check_async_in`] takes one, so its async
/// checks never see a value that failed them.
///
/// Only a passing [`validate_in`](Validate::validate_in) inside
/// [`ValidateAsync::validate_async_in`] and its `_limited` form makes one. It covers the value
/// and everything nested in it, so an implementation passes it on to the nested values it
/// checks.
///
/// It is not tied to that value by type, and it is `Copy`: pass a token only to the
/// `check_async_in` of the value it came from, or of that value's own fields and the values
/// nested in them. Handed to any other value, it would let that value's async checks run
/// without its sync rules having passed.
#[derive(Clone, Copy, Debug)]
pub struct SyncPassed(());

impl SyncPassed {
    /// Runs the sync rules of `value`, failing fast; the proof when they pass.
    pub(super) fn check<T, C>(value: &T, cx: &C) -> Result<Self, ValidationError<T::Errors>>
    where
        T: Validate<C> + ?Sized,
        C: ?Sized,
    {
        value.validate_in(cx)?;

        Ok(Self(()))
    }
}

/// The async checks of a value, as nested values and collections forward them.
///
/// `#[derive(Validate)]` implements it with the `async` feature; implement it by hand for a type
/// with hand-written validation. [`ValidateAsync`] follows for every `Sync` implementor.
pub trait AsyncChecks<C: ?Sized = ()>: Validate<C> {
    /// Whether the type has no async check, nested values included. Collections then skip their
    /// join and allocate nothing.
    ///
    /// Not public API: only `#[derive(Validate)]` and vetter's own forwarding impls set it. The
    /// contract is that `true` means both methods run no async check at all: `check_async_in`
    /// always passes and `check_all_async_in` returns what
    /// [`validate_all_in`](Validate::validate_all_in) does. Collections of a type that sets it
    /// call neither method, so a wrong `true` skips async checks silently. A hand-written impl
    /// keeps the default.
    #[doc(hidden)]
    const EMPTY: bool = false;

    /// The async checks of `self` and everything nested in it, without the sync rules, run
    /// concurrently; the first failure to finish wins. Each async validator call holds a permit
    /// of `permits` while it runs.
    ///
    /// `passed` proves that [`validate_in`](Validate::validate_in) accepted `self`, so the sync
    /// rules have run and are not repeated here. Pass on only a token that came from `self`, or
    /// from a value `self` is a field of or nested in, as forwarding to fields does; see
    /// [`SyncPassed`].
    fn check_async_in(
        &self,
        cx: &C,
        permits: &impl Permits,
        passed: SyncPassed,
    ) -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send;

    /// Every sync rule of `self` and everything nested in it, collecting, before this returns:
    /// unlike [`check_async_in`](Self::check_async_in), it includes the sync rules.
    ///
    /// The future then runs the async checks of every field and element whose own sync rules
    /// passed, concurrently, and returns the sync and async violations in position order. A
    /// nested field that failed its own rules is walked by
    /// [`validate_all_in`](Validate::validate_all_in) alone, so nothing below it is checked
    /// asynchronously.
    fn check_all_async_in(
        &self,
        cx: &C,
        permits: &impl Permits,
    ) -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send;
}

impl<T, C> ValidateAsync<C> for T
where
    T: AsyncChecks<C> + Sync + ?Sized,
    C: Sync + ?Sized,
{
    async fn validate_async_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
        self.validate_async_limited_in(cx, &Limit::default()).await
    }

    async fn validate_all_async_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
        self.validate_all_async_limited_in(cx, &Limit::default())
            .await
    }

    async fn validate_async_limited_in(
        &self,
        cx: &C,
        permits: &impl Permits,
    ) -> Result<(), ValidationError<Self::Errors>> {
        let passed = SyncPassed::check(self, cx)?;

        self.check_async_in(cx, permits, passed).await
    }

    async fn validate_all_async_limited_in(
        &self,
        cx: &C,
        permits: &impl Permits,
    ) -> Result<(), ValidationErrors<Self::Errors>> {
        self.check_all_async_in(cx, permits).await
    }
}
