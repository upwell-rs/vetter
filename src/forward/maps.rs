//! Maps validate each value under a `Key` segment; keys are copied on failure only.

use std::collections::{BTreeMap, HashMap};
use std::ops::ControlFlow;

use crate::error::{ErrorSet, PathKey, RuleEntry};
use crate::forward::walk;
use crate::validate::{RuleTable, Sink, Validate};

impl<K: PathKey, V: RuleTable> RuleTable for BTreeMap<K, V> {
    type Errors = V::Errors;

    const RULES: &'static [RuleEntry<<V::Errors as ErrorSet>::Code>] = V::RULES;
}

impl<C: ?Sized, K: PathKey, V: Validate<C>> Validate<C> for BTreeMap<K, V> {
    fn violations_in(&self, cx: &C, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()> {
        walk::each(self.iter(), cx, sink, |key| key.to_segment())
    }
}

impl<K: PathKey, V: RuleTable, S> RuleTable for HashMap<K, V, S> {
    type Errors = V::Errors;

    const RULES: &'static [RuleEntry<<V::Errors as ErrorSet>::Code>] = V::RULES;
}

impl<C: ?Sized, K: PathKey, V: Validate<C>, S> Validate<C> for HashMap<K, V, S> {
    fn violations_in(&self, cx: &C, sink: &mut Sink<'_, Self::Errors>) -> ControlFlow<()> {
        walk::each(self.iter(), cx, sink, |key| key.to_segment())
    }
}
