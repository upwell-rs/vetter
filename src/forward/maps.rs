//! Maps validate each value under a `Key` segment; keys are copied on failure only.

use std::collections::{BTreeMap, HashMap};

use crate::error::{ErrorSet, PathKey, RuleEntry, ValidationError, ValidationErrors};
use crate::forward::walk;
use crate::validate::{RuleTable, Validate};

impl<K: PathKey, V: RuleTable> RuleTable for BTreeMap<K, V> {
    type Errors = V::Errors;

    const RULES: &'static [RuleEntry<<V::Errors as ErrorSet>::Code>] = V::RULES;
}

impl<C: ?Sized, K: PathKey, V: Validate<C>> Validate<C> for BTreeMap<K, V> {
    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
        walk::first(self.iter(), cx, |key| key.to_segment())
    }

    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
        walk::all(self.iter(), cx, |key| key.to_segment())
    }
}

impl<K: PathKey, V: RuleTable, S> RuleTable for HashMap<K, V, S> {
    type Errors = V::Errors;

    const RULES: &'static [RuleEntry<<V::Errors as ErrorSet>::Code>] = V::RULES;
}

impl<C: ?Sized, K: PathKey, V: Validate<C>, S> Validate<C> for HashMap<K, V, S> {
    fn validate_in(&self, cx: &C) -> Result<(), ValidationError<Self::Errors>> {
        walk::first(self.iter(), cx, |key| key.to_segment())
    }

    fn validate_all_in(&self, cx: &C) -> Result<(), ValidationErrors<Self::Errors>> {
        walk::all(self.iter(), cx, |key| key.to_segment())
    }
}
