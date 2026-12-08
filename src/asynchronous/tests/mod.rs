//! Tests for the async validation traits and their forwarding impls.

pub(super) mod executor;
mod forward;
mod stream;
mod validation;

use std::error::Error;
use std::fmt;
use std::future::Future;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use self::executor::{assert_send, block_on};
use super::*;
use crate::error::{
    Constraint, ErrorKind, ErrorSet, NoCode, RuleEntry, Segment, ValidationError, ValidationErrors,
};
use crate::validate::{RuleTable, Sink, Validate};
use crate::validator::Outcome;

/// The fixture validator could not reach its backend.
#[derive(Debug, PartialEq)]
struct Offline;

impl fmt::Display for Offline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("directory offline")
    }
}

impl Error for Offline {}

/// Uninhabited error set of [`Account`]: no custom codes, validator may be offline.
enum AccountErrors {}

impl ErrorSet for AccountErrors {
    type Code = NoCode;
    type Unavailable = Offline;
}

/// Fixture validator: a directory of taken names that counts its lookups.
struct Directory {
    taken: &'static [&'static str],
    offline: bool,
    lookups: AtomicUsize,
}

impl Directory {
    fn new(taken: &'static [&'static str]) -> Self {
        Self {
            taken,
            offline: false,
            lookups: AtomicUsize::new(0),
        }
    }

    fn offline() -> Self {
        Self {
            offline: true,
            ..Self::new(&[])
        }
    }

    fn lookups(&self) -> usize {
        self.lookups.load(Ordering::SeqCst)
    }
}

impl AsyncValidator<str> for Directory {
    type Error = Offline;
    type Code = NoCode;

    async fn validate(&self, value: &str) -> Result<(), Outcome<Offline, NoCode>> {
        self.lookups.fetch_add(1, Ordering::SeqCst);

        if self.offline {
            return Err(Outcome::Unavailable(Offline));
        }

        if self.taken.contains(&value) {
            return Err(Outcome::Invalid(ErrorKind::Other));
        }

        Ok(())
    }
}

/// Fixture type: a sync rule (non-empty name) and an async one (name not taken).
#[derive(Clone)]
struct Account {
    name: String,
}

impl Account {
    fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
        }
    }

    fn sync_check(&self) -> Result<(), ValidationError<AccountErrors>> {
        if self.name.is_empty() {
            return Err(
                ValidationError::invalid(ErrorKind::Length, "non_empty").at(Segment::Field("name"))
            );
        }

        Ok(())
    }

    async fn async_check(
        &self,
        cx: &Directory,
        permits: &impl Permits,
    ) -> Result<(), ValidationError<AccountErrors>> {
        let _permit = permits.permit().await;
        let outcome = AsyncValidator::<str>::validate(cx, &self.name).await;

        match outcome {
            Ok(()) => Ok(()),
            Err(Outcome::Invalid(kind)) => {
                Err(ValidationError::invalid(kind, "free_name").at(Segment::Field("name")))
            }
            Err(Outcome::Unavailable(cause)) => {
                Err(ValidationError::unavailable_because(cause, "free_name")
                    .at(Segment::Field("name")))
            }
        }
    }
}

impl RuleTable for Account {
    type Errors = AccountErrors;

    const RULES: &'static [RuleEntry<NoCode>] = &[RuleEntry::new(
        "name",
        "non_empty",
        ErrorKind::Length,
        Constraint::Opaque,
    )];
}

impl Validate<Directory> for Account {
    fn violations_in(
        &self,
        _cx: &Directory,
        sink: &mut Sink<'_, AccountErrors>,
    ) -> ControlFlow<()> {
        match self.sync_check() {
            Ok(()) => ControlFlow::Continue(()),
            Err(error) => sink(error),
        }
    }
}

impl AsyncChecks<Directory> for Account {
    async fn check_async_in(
        &self,
        cx: &Directory,
        permits: &impl Permits,
        _passed: SyncPassed,
    ) -> Result<(), ValidationError<AccountErrors>> {
        self.async_check(cx, permits).await
    }

    fn check_all_async_in(
        &self,
        cx: &Directory,
        permits: &impl Permits,
    ) -> impl Future<Output = Result<(), ValidationErrors<AccountErrors>>> + Send {
        let checked = self.sync_check();

        async move {
            checked?;

            Ok(self.async_check(cx, permits).await?)
        }
    }
}

fn path_of(error: &ValidationError<AccountErrors>) -> Vec<Segment> {
    error.path().segments().cloned().collect()
}

fn names(names: &[&str]) -> Vec<Account> {
    names.iter().map(|name| Account::named(name)).collect()
}
