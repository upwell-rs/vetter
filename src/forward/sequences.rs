//! Sequences and sets validate each element under an `Index` segment.

use std::collections::{BTreeSet, VecDeque};
use std::ops::ControlFlow;

use crate::error::{ErrorSet, RuleEntry, Segment};
use crate::forward::walk;
use crate::validate::{RuleTable, Sink, Validate};

/// Forwards `RuleTable` and `Validate` for a collection whose `iter()` yields `&T` in order.
macro_rules! forward_sequence {
    ($($ty:ty),+ $(,)?) => {$(
        impl<T: RuleTable> RuleTable for $ty {
            type Errors = T::Errors;

            const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
        }

        impl<C: ?Sized, T: Validate<C>> Validate<C> for $ty {
            fn violations_in(
                &self,
                cx: &C,
                sink: &mut Sink<'_, Self::Errors>,
            ) -> ControlFlow<()> {
                walk::each(self.iter().enumerate(), cx, sink, Segment::Index)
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
    fn violations_in(&self, cx: &C, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()> {
        self.as_slice().violations_in(cx, sink)
    }
}
