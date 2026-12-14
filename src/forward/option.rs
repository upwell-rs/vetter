//! `Option` validates its value when present; `None` passes.

use std::ops::ControlFlow;

use crate::error::{ErrorSet, RuleEntry};
use crate::validate::{RuleTable, Sink, Validate};

impl<T: RuleTable> RuleTable for Option<T> {
    type Errors = T::Errors;

    const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
}

impl<C: ?Sized, T: Validate<C>> Validate<C> for Option<T> {
    fn violations_in(&self, cx: &C, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()> {
        match self {
            Some(value) => value.violations_in(cx, sink),
            None => ControlFlow::Continue(()),
        }
    }
}
