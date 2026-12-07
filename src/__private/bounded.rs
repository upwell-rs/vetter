//! The `Bounded` trait behind `range` and integer `one_of`.

use std::rc::Rc;
use std::sync::Arc;

/// The bound type a `range` or integer `one_of` rule on a field of type `Self` compares with.
///
/// Implemented for every primitive number and forwarded through the pointers `Compare` forwards
/// through, so a type alias such as `type Port = u16` works too.
#[diagnostic::on_unimplemented(
    message = "`range` and integer `one_of` need a primitive number field, not `{Self}`",
    label = "not a primitive number",
    note = "the field may be a number behind `&`, `Box`, `Rc` or `Arc`, or an `Option` of one"
)]
pub trait Bounded {
    /// The primitive the bounds are written in.
    type Bound: Copy;

    /// The widened type an integer `one_of` lists its literals in, for the constraint.
    type Wide;
}

/// Implements [`Bounded`] for primitives.
macro_rules! bounded {
    ($($t:ty => $wide:ty),* $(,)?) => {$(
        impl Bounded for $t {
            type Bound = $t;
            type Wide = $wide;
        }
    )*};
}

bounded! {
    i8 => i128, i16 => i128, i32 => i128, i64 => i128, i128 => i128, isize => i128,
    u8 => u128, u16 => u128, u32 => u128, u64 => u128, u128 => u128, usize => u128,
    f32 => f64, f64 => f64,
}

/// Forwards [`Bounded`] through pointers.
macro_rules! bounded_pointer {
    ($($t:ty),* $(,)?) => {$(
        impl<T: Bounded + ?Sized> Bounded for $t {
            type Bound = T::Bound;
            type Wide = T::Wide;
        }
    )*};
}

bounded_pointer!(&T, &mut T, Box<T>, Rc<T>, Arc<T>);
