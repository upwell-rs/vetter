//! References and smart pointers validate their pointee and add no path segment.

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::Arc;

use crate::error::{ErrorSet, RuleEntry, ValidationError, ValidationErrors};
use crate::validate::{RuleTable, Validate};

/// Forwards `RuleTable` and `Validate` through a type that dereferences twice to `T`.
macro_rules! forward_pointer {
    ($($ty:ty),+ $(,)?) => {$(
        impl<T: RuleTable + ?Sized> RuleTable for $ty {
            type Errors = T::Errors;

            const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
        }

        impl<C: ?Sized, T: Validate<C> + ?Sized> Validate<C> for $ty {
            fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
                T::validate_in(&**self, cx)
            }

            fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
                T::validate_all_in(&**self, cx)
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
    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
        T::validate_in(&**self, cx)
    }

    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
        T::validate_all_in(&**self, cx)
    }
}
