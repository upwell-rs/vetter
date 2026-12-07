//! Nested types less visible than the public type holding them, and user types whose names the
//! generated items must not hide.
//!
//! A nested type that uses the struct's lifetimes, or none of its generics, keeps the error set
//! concrete, so it may be private. One that uses the struct's type parameters names the nested
//! type in the public `RuleTable` impl, which `tests/ui/nested_private_generic.rs` covers.

#![cfg(feature = "derive")]

#[cfg(feature = "async")]
#[path = "common/executor.rs"]
mod executor;

pub use borrowed::Outer;
pub use names::Names;

use std::convert::Infallible;

use vetter::{Code, ErrorKind, Outcome, Resolve, ResolveError, Validator};

/// Codes [`Reserved`] reports.
#[derive(Code)]
pub enum ReservedCode {
    Taken,
}

/// Rejects the handle `root`.
pub struct Reserved;

impl Validator<String> for Reserved {
    type Error = Infallible;
    type Code = ReservedCode;

    fn validate(&self, handle: &String) -> Result<(), Outcome<Self::Error, ReservedCode>> {
        match handle.as_str() {
            "root" => Err(Outcome::Invalid(ErrorKind::Custom(ReservedCode::Taken))),
            _ => Ok(()),
        }
    }
}

/// The context handing out [`Reserved`].
pub struct Registry;

impl Resolve<Reserved> for Registry {
    fn resolve(&self) -> Result<Reserved, ResolveError> {
        Ok(Reserved)
    }
}

/// Private and crate-visible nested types inside a public type, with and without lifetimes.
mod borrowed {
    use vetter::{ErrorKind, Validate, ValidateExt};

    use super::{Registry, Reserved, ReservedCode};

    /// A private nested type borrowing its name, whose validator needs the context.
    #[derive(Validate)]
    struct Private<'a> {
        #[validate(length(min = 1))]
        name: &'a str,
        #[validate(using = Reserved)]
        handle: String,
    }

    /// A crate-visible nested type borrowing its name.
    #[derive(Validate)]
    pub(crate) struct Crate<'a> {
        #[validate(length(min = 1))]
        name: &'a str,
    }

    /// A private nested type without lifetimes.
    #[derive(Validate)]
    struct Owned {
        #[validate(range(max = 10))]
        count: u8,
    }

    /// A crate-visible nested type without lifetimes.
    #[derive(Validate)]
    pub(crate) struct Shared {
        #[validate(non_empty)]
        tags: Vec<u8>,
    }

    /// A public type holding all four, one behind a reference with a lifetime of its own.
    #[derive(Validate)]
    pub struct Outer<'a, 'b> {
        #[validate(nested)]
        private: &'a Private<'b>,
        #[validate(nested)]
        krate: Crate<'b>,
        #[validate(nested)]
        owned: Owned,
        #[validate(nested)]
        shared: Option<Shared>,
    }

    /// A public type holding a private nested type, validated without a context.
    #[derive(Validate)]
    pub struct Plain<'a> {
        #[validate(nested)]
        krate: Crate<'a>,
    }

    fn private<'a>(name: &'a str, handle: &str) -> Private<'a> {
        Private {
            name,
            handle: handle.to_owned(),
        }
    }

    fn outer<'a, 'b>(private: &'a Private<'b>, name: &'b str, count: u8) -> Outer<'a, 'b> {
        Outer {
            private,
            krate: Crate { name },
            owned: Owned { count },
            shared: Some(Shared {
                tags: vec![count; usize::from(count % 2)],
            }),
        }
    }

    #[test]
    fn less_visible_nested_types_report_through_the_public_type() {
        let valid = private("ada", "ada");
        let invalid = private("", "root");

        let first = outer(&invalid, "x", 1)
            .validate_in(&Registry)
            .expect_err("empty name");
        let errors = outer(&invalid, "", 12)
            .validate_all_in(&Registry)
            .expect_err("every field fails");
        let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();

        assert!(outer(&valid, "x", 1).validate_all_in(&Registry).is_ok());
        assert_eq!(first.path().to_string(), "private.name");
        assert_eq!(
            lines,
            [
                "private.name: length out of bounds (at least 1)",
                "private.handle: custom rule `Private(Reserved(Taken))` failed",
                "krate.name: length out of bounds (at least 1)",
                "owned.count: value out of range (at most 10)",
                "shared.tags: length out of bounds (at least 1)",
            ]
        );
    }

    #[test]
    fn a_validator_code_keeps_its_place_in_the_nested_codes() {
        let invalid = private("ada", "root");

        let error = outer(&invalid, "x", 1)
            .validate_in(&Registry)
            .expect_err("reserved handle");

        assert!(matches!(
            error.kind(),
            ErrorKind::Custom(OuterCode::Private(PrivateCode::Reserved(
                ReservedCode::Taken
            )))
        ));
    }

    #[test]
    fn a_context_free_type_validates_alone() {
        assert!(
            Plain {
                krate: Crate { name: "x" }
            }
            .validate()
            .is_ok()
        );
        assert_eq!(
            Plain {
                krate: Crate { name: "" }
            }
            .validate()
            .expect_err("empty name")
            .path()
            .to_string(),
            "krate.name"
        );
    }

    #[cfg(feature = "async")]
    #[test]
    fn the_async_walks_lift_the_same_way() {
        use vetter::ValidateAsync;

        use super::executor::block_on;

        let invalid = private("", "root");
        let value = outer(&invalid, "", 2);

        let first = block_on(value.validate_async_in(&Registry)).expect_err("empty name");
        let errors = block_on(value.validate_all_async_in(&Registry)).expect_err("three failures");
        let paths: Vec<String> = errors
            .iter()
            .map(|error| error.path().to_string())
            .collect();

        assert_eq!(first.path().to_string(), "private.name");
        assert_eq!(
            paths,
            [
                "private.name",
                "private.handle",
                "krate.name",
                "shared.tags"
            ]
        );
    }
}

/// User types named like the generated error-set parameters of older versions, `E0` to `E2`,
/// on a type whose generic nested fields add such parameters.
mod names {
    use vetter::{Code, ErrorKind, Resolve, ResolveError, Validate, ValidateExt};

    use super::Reserved;

    /// A code named like a generated parameter.
    #[derive(Code)]
    pub enum E0 {
        Odd,
    }

    /// A validator named like a generated parameter.
    pub type E1 = Reserved;

    /// A nested type named like a generated parameter.
    #[derive(Validate)]
    pub struct E2 {
        #[validate(range(min = 1))]
        count: u8,
    }

    /// Three generic nested fields, each adding a parameter to the generated types.
    #[derive(Validate)]
    pub struct Names<T> {
        #[validate(nested)]
        first: Vec<T>,
        #[validate(nested)]
        second: Option<T>,
        #[validate(nested)]
        third: Box<T>,
        #[validate(with = even, code = E0::Odd)]
        even: u8,
        #[validate(using = E1)]
        handle: String,
        #[validate(nested)]
        inner: E2,
    }

    fn even(value: &u8) -> bool {
        value.is_multiple_of(2)
    }

    impl Resolve<E1> for () {
        fn resolve(&self) -> Result<E1, ResolveError> {
            Ok(Reserved)
        }
    }

    #[test]
    fn user_types_are_not_shadowed_by_generated_parameters() {
        let names = Names {
            first: vec![E2 { count: 1 }],
            second: None,
            third: Box::new(E2 { count: 0 }),
            even: 3,
            handle: "root".to_owned(),
            inner: E2 { count: 0 },
        };

        let errors = names.validate_all().expect_err("four failures");
        let kinds: Vec<String> = errors.iter().map(ToString::to_string).collect();

        assert!(matches!(
            errors.iter().nth(1).map(|error| error.kind()),
            Some(ErrorKind::Custom(NamesCode::E0(E0::Odd)))
        ));
        assert_eq!(
            kinds,
            [
                "third.count: value out of range (at least 1)",
                "even: custom rule `E0(Odd)` failed",
                "handle: custom rule `E1(Taken)` failed",
                "inner.count: value out of range (at least 1)",
            ]
        );
    }
}
