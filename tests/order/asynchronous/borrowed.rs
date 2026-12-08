//! Async validators on borrowed fields, beside a `schema` check, and nested through lifetimes.

use vetter::{NoCode, ValidationError};

use super::*;

/// Asks a remote service whether a borrowed note is calm, rejecting one that shouts.
struct NoteCalm;

impl<'a> AsyncValidator<&'a str> for NoteCalm {
    type Error = CatalogueDown;
    type Code = NoCode;

    async fn validate(&self, note: &&'a str) -> Result<(), Outcome<CatalogueDown>> {
        if note.contains('!') {
            return Err(Outcome::Invalid(ErrorKind::Other));
        }

        Ok(())
    }
}

impl Resolve<NoteCalm> for Checkout {
    fn resolve(&self) -> Result<NoteCalm, ResolveError> {
        Ok(NoteCalm)
    }
}

/// A redemption whose fields have async validators and no sync rule, one of them on a borrowed
/// field, plus a `schema` check.
#[derive(Validate)]
#[validate(schema = note_is_not_the_coupon)]
struct Redeem<'a> {
    #[validate(async_using = CouponLive)]
    coupon: String,
    #[validate(async_using = NoteCalm)]
    note: &'a str,
}

fn note_is_not_the_coupon(redeem: &Redeem<'_>) -> Result<(), ValidationError<RedeemErrors>> {
    if redeem.note == redeem.coupon {
        return Err(ValidationError::invalid(ErrorKind::Other, "note"));
    }

    Ok(())
}

/// Borrowed redemptions: one behind a reference with a lifetime of its own, one held by value.
#[derive(Validate)]
struct Redeems<'a, 'b> {
    #[validate(nested)]
    first: &'a Redeem<'b>,
    #[validate(nested)]
    second: Redeem<'b>,
}

#[test]
fn async_only_fields_and_schema_collect_around_the_sync_errors() {
    let cx = Checkout::new();
    let redeem = Redeem {
        coupon: "LOUD!".to_owned(),
        note: "LOUD!",
    };

    let sync = redeem.validate_all_in(&cx).expect_err("the schema fails");
    let all = block_on(redeem.validate_all_async_sorted_in(&cx)).expect_err("three failures");
    let sync_lines: Vec<String> = sync.iter().map(ToString::to_string).collect();
    let lines: Vec<String> = all.iter().map(ToString::to_string).collect();

    assert_eq!(sync_lines, ["invalid value"]);
    assert_eq!(
        lines,
        [
            "coupon: custom rule `CouponLive(Unknown)` failed",
            "note: invalid value",
            "invalid value",
        ]
    );
    assert_eq!(cx.coupon_lookups(), 1);
}

#[test]
fn a_failing_schema_starts_no_async_call_when_failing_fast() {
    let cx = Checkout::new();
    let redeem = Redeem {
        coupon: "LOUD!".to_owned(),
        note: "LOUD!",
    };

    let error = block_on(redeem.validate_async_in(&cx)).expect_err("the schema fails");

    assert_eq!(error.rule(), "note");
    assert!(error.path().is_empty());
    assert_eq!(cx.coupon_lookups(), 0);
}

#[test]
fn a_borrowed_field_reaches_its_async_validator() {
    let cx = Checkout::new();
    let note = String::from("calm");
    let calm = Redeem {
        coupon: "SAVE-10".to_owned(),
        note: &note,
    };
    let loud = Redeem {
        coupon: "SAVE-10".to_owned(),
        note: "shout!",
    };

    let error = block_on(loud.validate_async_in(&cx)).expect_err("the note shouts");

    assert!(block_on(calm.validate_async_in(&cx)).is_ok());
    assert_send(&calm.validate_all_async_in(&cx));
    assert_eq!(error.path().to_string(), "note");
    assert_eq!(error.kind(), ErrorKind::Other);
    assert_eq!(error.rule(), "NoteCalm");
}

#[test]
fn borrowed_nested_fields_reach_their_async_validators() {
    let cx = Checkout::new();
    let note = String::from("calm");
    let (calm, loud) = (redeem("SAVE-10", &note), redeem("SAVE-10", "shout!"));
    let unknown_coupon = Redeems {
        first: &calm,
        second: redeem("FAKE-99", &note),
    };
    let two_failures = Redeems {
        first: &loud,
        second: redeem("FAKE-99", &note),
    };

    let error = block_on(unknown_coupon.validate_async_in(&cx)).expect_err("unknown coupon");
    let all = block_on(two_failures.validate_all_async_sorted_in(&cx)).expect_err("two failures");
    let lines: Vec<String> = all.iter().map(ToString::to_string).collect();

    assert_send(&unknown_coupon.validate_async_in(&cx));
    assert_send(&unknown_coupon.validate_all_async_in(&cx));
    assert_eq!(
        error.kind(),
        ErrorKind::Custom(RedeemsCode::Second(RedeemCode::CouponLive(
            CouponCode::Unknown
        )))
    );
    assert_eq!(error.path().to_string(), "second.coupon");
    assert_eq!(
        lines,
        [
            "first.note: invalid value",
            "second.coupon: custom rule `Second(CouponLive(Unknown))` failed",
        ]
    );
}

fn redeem<'a>(coupon: &str, note: &'a str) -> Redeem<'a> {
    Redeem {
        coupon: coupon.to_owned(),
        note,
    }
}
