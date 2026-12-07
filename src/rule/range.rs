//! The `range` rule.

use std::cmp::Ordering;

use crate::error::{Constraint, ErrorKind, NoCode, Number};
use crate::measure::Compare;
use crate::rule::Rule;

/// Requires a value inside inclusive bounds. A value that is unordered against a bound, such as
/// `NaN`, fails; a range with no bounds at all accepts everything.
///
/// The constructors exist per primitive number, so the [`Constraint`] is built in a const
/// context: name the bound type, as in `Range::<u16>::between(1, 65535)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range<B> {
    min: Option<B>,
    max: Option<B>,
    constraint: Constraint,
}

impl<B: Copy> Range<B> {
    /// The smallest allowed value, if bounded below.
    pub const fn min(&self) -> Option<B> {
        self.min
    }

    /// The largest allowed value, if bounded above.
    pub const fn max(&self) -> Option<B> {
        self.max
    }

    /// The constraint, readable in const context for derived rule tables.
    pub(crate) const fn const_constraint(&self) -> Constraint {
        self.constraint
    }
}

macro_rules! impl_range {
    ($($t:ty => $variant:ident as $wide:ty),* $(,)?) => {$(
        impl Range<$t> {
            /// A range with optional inclusive bounds.
            ///
            /// # Panics
            ///
            /// When a given bound is `NaN`, or both bounds are given and `min` is above `max`:
            /// such a range rejects everything. In a `const`, this is a compile error.
            #[allow(
                clippy::eq_op,
                reason = "`bound == bound` is false only for NaN, for every number type"
            )]
            pub const fn new(min: Option<$t>, max: Option<$t>) -> Self {
                if let Some(bound) = min {
                    assert!(bound == bound, "`min` must not be NaN");
                }

                if let Some(bound) = max {
                    assert!(bound == bound, "`max` must not be NaN");
                }

                if let (Some(low), Some(high)) = (min, max) {
                    assert!(low <= high, "`min` must not be above `max`");
                }

                let min_number = match min {
                    Some(value) => Some(Number::$variant(value as $wide)),
                    None => None,
                };
                let max_number = match max {
                    Some(value) => Some(Number::$variant(value as $wide)),
                    None => None,
                };

                Self {
                    min,
                    max,
                    constraint: Constraint::Range {
                        min: min_number,
                        max: max_number,
                    },
                }
            }

            /// A range bounded on both sides, inclusive.
            ///
            /// # Panics
            ///
            /// As [`Range::new`].
            pub const fn between(min: $t, max: $t) -> Self {
                Self::new(Some(min), Some(max))
            }

            /// A range with only a lower bound, inclusive.
            ///
            /// # Panics
            ///
            /// When `min` is `NaN`. In a `const`, this is a compile error.
            pub const fn at_least(min: $t) -> Self {
                Self::new(Some(min), None)
            }

            /// A range with only an upper bound, inclusive.
            ///
            /// # Panics
            ///
            /// When `max` is `NaN`. In a `const`, this is a compile error.
            pub const fn at_most(max: $t) -> Self {
                Self::new(None, Some(max))
            }
        }
    )*};
}

impl_range! {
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
    f32 => F32 as f32,
    f64 => Float as f64,
}

impl<T, B> Rule<T> for Range<B>
where
    T: Compare<B> + ?Sized,
    B: Copy + Send + Sync + 'static,
{
    type Code = NoCode;

    fn kind(&self) -> ErrorKind<NoCode> {
        ErrorKind::Range
    }

    fn constraint(&self) -> Constraint {
        self.const_constraint()
    }

    fn check(&self, value: &T) -> bool {
        let above_min = match &self.min {
            Some(min) => matches!(
                value.compare(min),
                Some(Ordering::Greater | Ordering::Equal)
            ),
            None => true,
        };
        let below_max = match &self.max {
            Some(max) => matches!(value.compare(max), Some(Ordering::Less | Ordering::Equal)),
            None => true,
        };

        above_min && below_max
    }
}

#[cfg(test)]
mod tests;
