//! The `one_of` rule.

use std::cmp::Ordering;

use crate::error::{Constraint, ErrorKind, Literals, NoCode};
use crate::measure::Compare;
use crate::rule::Rule;

/// Requires a value equal to one of a static list.
///
/// The constructors exist per literal type, so the [`Constraint`] is built in a const context:
/// `OneOf::<&str>::new(&["a", "b"])`, `OneOf::<char>::new(&['a'])`, and for integers
/// `OneOf::<u16>::new(&[80, 443], &[80, 443])`. An integer list is given twice because the
/// constraint holds it widened to `i128` or `u128`, and a const fn cannot widen a slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OneOf<A: 'static> {
    values: &'static [A],
    literals: Literals,
}

impl<A: 'static> OneOf<A> {
    /// The allowed values.
    pub const fn values(&self) -> &'static [A] {
        self.values
    }

    /// The constraint, readable in const context for derived rule tables.
    pub(crate) const fn const_constraint(&self) -> Constraint {
        Constraint::OneOf(self.literals)
    }
}

impl OneOf<&'static str> {
    /// A rule allowing exactly `values`.
    pub const fn new(values: &'static [&'static str]) -> Self {
        Self {
            values,
            literals: Literals::Str(values),
        }
    }
}

impl OneOf<char> {
    /// A rule allowing exactly `values`.
    pub const fn new(values: &'static [char]) -> Self {
        Self {
            values,
            literals: Literals::Char(values),
        }
    }
}

macro_rules! impl_one_of {
    ($($t:ty => $variant:ident as $wide:ty),* $(,)?) => {$(
        impl OneOf<$t> {
            /// A rule allowing exactly `values`; `literals` is the same list widened, for the
            /// constraint.
            ///
            /// # Panics
            ///
            /// When `literals` is not `values` widened, item for item. In a `const`, this is a
            /// compile error.
            pub const fn new(values: &'static [$t], literals: &'static [$wide]) -> Self {
                assert!(
                    values.len() == literals.len(),
                    "`literals` must list the same values as `values`"
                );

                let mut position = 0;

                while position < values.len() {
                    assert!(
                        values[position] as $wide == literals[position],
                        "`literals` must list the same values as `values`"
                    );
                    position += 1;
                }

                Self {
                    values,
                    literals: Literals::$variant(literals),
                }
            }
        }
    )*};
}

impl_one_of! {
    i8 => Int as i128,
    i16 => Int as i128,
    i32 => Int as i128,
    i64 => Int as i128,
    i128 => Int as i128,
    isize => Int as i128,
    u8 => UInt as u128,
    u16 => UInt as u128,
    u32 => UInt as u128,
    u64 => UInt as u128,
    u128 => UInt as u128,
    usize => UInt as u128,
}

impl<T, A> Rule<T> for OneOf<A>
where
    T: Compare<A> + ?Sized,
    A: Copy + Send + Sync + 'static,
{
    type Code = NoCode;

    fn kind(&self) -> ErrorKind<NoCode> {
        ErrorKind::OneOf
    }

    fn constraint(&self) -> Constraint {
        self.const_constraint()
    }

    fn check(&self, value: &T) -> bool {
        self.values
            .iter()
            .any(|allowed| value.compare(allowed) == Some(Ordering::Equal))
    }
}

#[cfg(test)]
mod tests;
