//! `AsyncChecks` for references, smart pointers, `Option`, sequences and maps.
//!
//! Mirrors the sync forwarding impls: the same wrappers, the same path segments. The elements of
//! a collection are checked concurrently, one boxed future and one waker each. A collection whose
//! element type has no async check runs only the sync walk and allocates nothing more. The proof
//! that the sync rules passed covers the wrapper's contents, so it is passed on unchanged.
//!
//! Every future is created before the returned one is first polled and holds no borrow of the
//! wrapper itself, so these impls need no `Sync` bounds: the derived impls they forward to
//! carry them.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;

use crate::asynchronous::join::{All, First};
use crate::asynchronous::limit::Permits;
use crate::asynchronous::traits::{AsyncChecks, SyncPassed};
use crate::error::{PathKey, Segment, ValidationError, ValidationErrors};
use crate::forward::walk;

/// Forwards `AsyncChecks` through a type that dereferences to `T`, adding no segment.
macro_rules! forward_pointer {
    ($ty:ty $(, $bound:path)?) => {
        impl<T, C> AsyncChecks<C> for $ty
        where
            T: AsyncChecks<C> $(+ $bound)? + ?Sized,
            C: ?Sized,
        {
            const EMPTY: bool = T::EMPTY;

            fn check_async_in(
                &self,
                cx: &C,
                permits: &impl Permits,
                passed: SyncPassed,
            ) -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send {
                T::check_async_in(&**self, cx, permits, passed)
            }

            fn check_all_async_in(
                &self,
                cx: &C,
                permits: &impl Permits,
            ) -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send {
                T::check_all_async_in(&**self, cx, permits)
            }
        }
    };
}

forward_pointer!(&T);
forward_pointer!(&mut T);
forward_pointer!(Box<T>);
forward_pointer!(Rc<T>);
forward_pointer!(Arc<T>);
forward_pointer!(Cow<'_, T>, ToOwned);

impl<T: AsyncChecks<C>, C: ?Sized> AsyncChecks<C> for Option<T> {
    const EMPTY: bool = T::EMPTY;

    fn check_async_in(
        &self,
        cx: &C,
        permits: &impl Permits,
        passed: SyncPassed,
    ) -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send {
        let check = self
            .as_ref()
            .map(|value| value.check_async_in(cx, permits, passed));

        async move {
            match check {
                Some(check) => check.await,
                None => Ok(()),
            }
        }
    }

    fn check_all_async_in(
        &self,
        cx: &C,
        permits: &impl Permits,
    ) -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send {
        let check = self
            .as_ref()
            .map(|value| value.check_all_async_in(cx, permits));

        async move {
            match check {
                Some(check) => check.await,
                None => Ok(()),
            }
        }
    }
}

/// Forwards `AsyncChecks` for a collection whose `iter()` yields `&T` in order, under `Index`
/// segments.
macro_rules! forward_sequence {
    ($ty:ty $(, const $n:ident)?) => {
        impl<T: AsyncChecks<C>, C: ?Sized $(, const $n: usize)?> AsyncChecks<C> for $ty {
            const EMPTY: bool = T::EMPTY;

            fn check_async_in(
                &self,
                cx: &C,
                permits: &impl Permits,
                passed: SyncPassed,
            ) -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send {
                first(self.iter().enumerate(), cx, permits, passed, Segment::Index)
            }

            fn check_all_async_in(
                &self,
                cx: &C,
                permits: &impl Permits,
            ) -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send {
                all(self.iter().enumerate(), cx, permits, Segment::Index)
            }
        }
    };
}

forward_sequence!([T]);
forward_sequence!([T; N], const N);
forward_sequence!(Vec<T>);
forward_sequence!(VecDeque<T>);
forward_sequence!(BTreeSet<T>);

/// Forwards `AsyncChecks` for a map, checking its values under `Key` segments.
macro_rules! forward_map {
    ($ty:ident $(, $state:ident)?) => {
        impl<K, V, C $(, $state)?> AsyncChecks<C> for $ty<K, V $(, $state)?>
        where
            K: PathKey + Sync,
            V: AsyncChecks<C>,
            C: ?Sized,
        {
            const EMPTY: bool = V::EMPTY;

            fn check_async_in(
                &self,
                cx: &C,
                permits: &impl Permits,
                passed: SyncPassed,
            ) -> impl Future<Output = Result<(), ValidationError<Self::Errors>>> + Send {
                first(self.iter(), cx, permits, passed, |key: &K| key.to_segment())
            }

            fn check_all_async_in(
                &self,
                cx: &C,
                permits: &impl Permits,
            ) -> impl Future<Output = Result<(), ValidationErrors<Self::Errors>>> + Send {
                all(self.iter(), cx, permits, |key: &K| key.to_segment())
            }
        }
    };
}

forward_map!(BTreeMap);
forward_map!(HashMap, S);

/// Every entry's async checks at once; the first failure to finish wins, under its segment.
///
/// `segment` runs on failure only.
fn first<'a, 'c, C, T, K>(
    entries: impl Iterator<Item = (K, &'a T)>,
    cx: &'c C,
    permits: &impl Permits,
    passed: SyncPassed,
    segment: fn(K) -> Segment,
) -> impl Future<Output = Result<(), ValidationError<T::Errors>>> + Send
where
    C: ?Sized,
    T: AsyncChecks<C> + ?Sized + 'a,
    K: Send,
{
    let checks = (!T::EMPTY).then(|| {
        entries.map(|(key, item)| {
            let check = item.check_async_in(cx, permits, passed);

            async move { check.await.map_err(|error| error.at(segment(key))) }
        })
    });

    First::new(checks.into_iter().flatten())
}

/// Every entry's sync rules now, then their async checks at once; every failure, in entry order,
/// under its segment.
fn all<'a, 'c, C, T, K>(
    entries: impl Iterator<Item = (K, &'a T)>,
    cx: &'c C,
    permits: &impl Permits,
    segment: fn(K) -> Segment,
) -> impl Future<Output = Result<(), ValidationErrors<T::Errors>>> + Send
where
    C: ?Sized,
    T: AsyncChecks<C> + ?Sized + 'a,
    K: Copy + Send,
{
    let checks = match T::EMPTY {
        true => {
            let mut errors = ValidationErrors::new();
            let _ = walk::each(
                entries,
                cx,
                &mut |error| {
                    errors.push(error);

                    ControlFlow::Continue(())
                },
                segment,
            );

            Err(errors.into_result())
        }
        false => Ok(All::new(entries.map(|(key, item)| {
            let check = item.check_all_async_in(cx, permits);

            async move { check.await.map_err(|errors| errors.at(segment(key))) }
        }))),
    };

    async move {
        match checks {
            Ok(join) => join.await,
            Err(checked) => checked,
        }
    }
}
