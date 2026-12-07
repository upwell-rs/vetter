//! Sequences and sets validate each element under an `Index` segment.

use std::collections::{BTreeSet, VecDeque};

use crate::error::{ErrorSet, RuleEntry, Segment, ValidationError, ValidationErrors};
use crate::forward::walk;
use crate::validate::{RuleTable, Validate};

/// Forwards `RuleTable` and `Validate` for a collection whose `iter()` yields `&T` in order.
macro_rules! forward_sequence {
    ($($ty:ty),+ $(,)?) => {$(
        impl<T: RuleTable> RuleTable for $ty {
            type Errors = T::Errors;

            const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
        }

        impl<C: ?Sized, T: Validate<C>> Validate<C> for $ty {
            fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
                walk::first(self.iter().enumerate(), cx, Segment::Index)
            }

            fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
                walk::all(self.iter().enumerate(), cx, Segment::Index)
            }
        }
    )+};
}

forward_sequence!([T], Vec<T>, VecDeque<T>, BTreeSet<T>);

impl<T: RuleTable, const N: usize> RuleTable for [T; N] {
    type Errors = T::Errors;

    const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
}

impl<C: ?Sized, T: Validate<C>, const N: usize> Validate<C> for [T; N] {
    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
        self.as_slice().validate_in(cx)
    }

    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
        self.as_slice().validate_all_in(cx)
    }
}
