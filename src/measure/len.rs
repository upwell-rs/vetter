//! The [`Len`] trait and its implementations.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;

/// A value with a length, as the `length` and `non_empty` rules measure it.
pub trait Len {
    /// The length; a string counts `char`s.
    fn length(&self) -> usize;
}

macro_rules! impl_len {
    ($([$($g:tt)*] $t:ty => |$s:ident| $body:expr;)*) => {$(
        impl<$($g)*> Len for $t {
            fn length(&self) -> usize {
                let $s = self;

                $body
            }
        }
    )*};
}

impl_len! {
    [] str => |s| s.chars().count();
    [] String => |s| s.chars().count();
    [T] [T] => |s| s.len();
    [T, const N: usize] [T; N] => |_s| N;
    [T] Vec<T> => |s| s.len();
    [T] VecDeque<T> => |s| s.len();
    [K, V, S] HashMap<K, V, S> => |s| s.len();
    [K, V] BTreeMap<K, V> => |s| s.len();
    [T, S] HashSet<T, S> => |s| s.len();
    [T] BTreeSet<T> => |s| s.len();
}

macro_rules! impl_forward {
    ($($t:ty),* $(,)?) => {$(
        impl<T: Len + ?Sized> Len for $t {
            fn length(&self) -> usize {
                (**self).length()
            }
        }
    )*};
}

impl_forward!(&T, &mut T, Box<T>, Rc<T>, Arc<T>);

impl<T: Len + ToOwned + ?Sized> Len for Cow<'_, T> {
    fn length(&self) -> usize {
        (**self).length()
    }
}

#[cfg(test)]
mod tests;
