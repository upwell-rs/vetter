//! References and smart pointers validate their pointee and add no path segment.

use std::borrow::Cow;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;

use crate::error::{ErrorSet, RuleEntry};
use crate::validate::{RuleTable, Sink, Validate};

/// Forwards `RuleTable` and `Validate` through a type that dereferences twice to `T`.
macro_rules! forward_pointer {
    ($($ty:ty),+ $(,)?) => {$(
        impl<T: RuleTable + ?Sized> RuleTable for $ty {
            type Errors = T::Errors;

            const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
        }

        impl<C: ?Sized, T: Validate<C> + ?Sized> Validate<C> for $ty {
            fn violations_in(
                &self,
                cx: &C,
                sink: &mut Sink<'_, Self::Errors>,
            ) -> ControlFlow<()> {
                T::violations_in(&**self, cx, sink)
            }
        }
    )+};
}

forward_pointer!(&T, &mut T, Box<T>, Rc<T>, Arc<T>);

impl<T: RuleTable + ToOwned + ?Sized> RuleTable for Cow<'_, T> {
    type Errors = T::Errors;

    const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
}

impl<C: ?Sized, T: Validate<C> + ToOwned + ?Sized> Validate<C> for Cow<'_, T> {
    fn violations_in(&self, cx: &C, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()> {
        T::violations_in(&**self, cx, sink)
    }
}
