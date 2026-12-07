//! Map keys that can name a [`Segment::Key`].

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

use crate::error::Segment;

/// A map key that can appear in an error path.
///
/// Keys are names, not values, so they may appear in errors. They are copied only when an error
/// unwinds through the map.
pub trait PathKey {
    /// The key as a path segment.
    fn to_segment(&self) -> Segment;
}

impl PathKey for str {
    fn to_segment(&self) -> Segment {
        Segment::Key(self.into())
    }
}

/// Implements `PathKey` for string wrappers that dereference to `str`.
macro_rules! path_key_str {
    ($($ty:ty),+ $(,)?) => {$(
        impl PathKey for $ty {
            fn to_segment(&self) -> Segment {
                Segment::Key((**self).into())
            }
        }
    )+};
}

path_key_str!(String, Box<str>, Arc<str>, Rc<str>, Cow<'_, str>);

impl<T: PathKey + ?Sized> PathKey for &T {
    fn to_segment(&self) -> Segment {
        T::to_segment(self)
    }
}

/// Implements `PathKey` for types whose `Display` form is the key.
macro_rules! path_key_display {
    ($($ty:ty),+ $(,)?) => {$(
        impl PathKey for $ty {
            fn to_segment(&self) -> Segment {
                Segment::Key(self.to_string().into_boxed_str())
            }
        }
    )+};
}

path_key_display!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, char, bool
);

#[cfg(test)]
mod tests;
