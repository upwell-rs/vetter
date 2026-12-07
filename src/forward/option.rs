//! `Option` validates its value when present; `None` passes.

use crate::error::{ErrorSet, RuleEntry, ValidationError, ValidationErrors};
use crate::validate::{RuleTable, Validate};

impl<T: RuleTable> RuleTable for Option<T> {
    type Errors = T::Errors;

    const RULES: &'static [RuleEntry<<T::Errors as ErrorSet>::Code>] = T::RULES;
}

impl<C: ?Sized, T: Validate<C>> Validate<C> for Option<T> {
    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
        match self {
            Some(value) => value.validate_in(cx),
            None => Ok(()),
        }
    }

    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
        match self {
            Some(value) => value.validate_all_in(cx),
            None => Ok(()),
        }
    }
}
