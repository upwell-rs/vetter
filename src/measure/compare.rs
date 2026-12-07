//! The [`Compare`] trait and its implementations.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::rc::Rc;
use std::sync::Arc;

/// A value that can be compared with a bound of type `B`, as `range` and `one_of` do.
pub trait Compare<B: ?Sized> {
    /// How `self` orders against `bound`; `None` when they are unordered, such as `NaN`.
    fn compare(&self, bound: &B) -> Option<Ordering>;
}

macro_rules! impl_total {
    ($($t:ty),* $(,)?) => {$(
        impl Compare<$t> for $t {
            fn compare(&self, bound: &$t) -> Option<Ordering> {
                Some(self.cmp(bound))
            }
        }
    )*};
}

macro_rules! impl_partial {
    ($($t:ty),* $(,)?) => {$(
        impl Compare<$t> for $t {
            fn compare(&self, bound: &$t) -> Option<Ordering> {
                self.partial_cmp(bound)
            }
        }
    )*};
}

impl_total!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, char, bool
);
impl_partial!(f32, f64);

impl Compare<&'static str> for str {
    fn compare(&self, bound: &&'static str) -> Option<Ordering> {
        Some(self.cmp(*bound))
    }
}

impl Compare<&'static str> for String {
    fn compare(&self, bound: &&'static str) -> Option<Ordering> {
        Some(self.as_str().cmp(*bound))
    }
}

impl<T: Compare<B> + ?Sized, B: ?Sized> Compare<B> for &T {
    fn compare(&self, bound: &B) -> Option<Ordering> {
        (**self).compare(bound)
    }
}

impl<T: Compare<B> + ?Sized, B: ?Sized> Compare<B> for &mut T {
    fn compare(&self, bound: &B) -> Option<Ordering> {
        (**self).compare(bound)
    }
}

impl<T: Compare<B> + ?Sized, B: ?Sized> Compare<B> for Box<T> {
    fn compare(&self, bound: &B) -> Option<Ordering> {
        (**self).compare(bound)
    }
}

impl<T: Compare<B> + ?Sized, B: ?Sized> Compare<B> for Rc<T> {
    fn compare(&self, bound: &B) -> Option<Ordering> {
        (**self).compare(bound)
    }
}

impl<T: Compare<B> + ?Sized, B: ?Sized> Compare<B> for Arc<T> {
    fn compare(&self, bound: &B) -> Option<Ordering> {
        (**self).compare(bound)
    }
}

impl<T: Compare<B> + ToOwned + ?Sized, B: ?Sized> Compare<B> for Cow<'_, T> {
    fn compare(&self, bound: &B) -> Option<Ordering> {
        (**self).compare(bound)
    }
}

#[cfg(test)]
mod tests;
