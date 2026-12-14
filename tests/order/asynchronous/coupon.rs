//! An order whose coupon is checked remotely: lookups, codes, causes and permits.

use super::*;

#[test]
fn valid_order_passes_after_one_lookup() {
    let cx = Checkout::new();
    let order = place("SAVE-10", vec![item("abc", 1)]);

    assert!(block_on(order.validate_async_in(&cx)).is_ok());
    assert!(block_on(order.validate_all_async_in(&cx)).is_ok());
    assert_eq!(cx.coupon_lookups(), 2);
}

#[test]
fn malformed_coupon_never_reaches_the_service() {
    let cx = Checkout::new();
    let order = place("S", vec![item("abc", 1)]);

    let first = block_on(order.validate_async_in(&cx)).expect_err("too short");
    let all = block_on(order.validate_all_async_in(&cx)).expect_err("too short");

    assert_eq!(first.kind(), ErrorKind::Length);
    assert_eq!(all.len(), 1);
    assert_eq!(cx.coupon_lookups(), 0);
}

#[test]
fn async_code_is_lifted_into_the_order() {
    let cx = Checkout::new();
    let order = place("FAKE-99", vec![item("abc", 1)]);

    let error = block_on(order.validate_async_in(&cx)).expect_err("unknown coupon");

    assert_eq!(
        error.kind(),
        ErrorKind::Custom(PlaceOrderCode::CouponLive(CouponCode::Unknown))
    );
    assert_eq!(error.rule(), "CouponLive");
    assert_eq!(error.path().to_string(), "coupon");
}

#[test]
fn unresolved_coupon_service_is_unavailable_and_takes_no_permit() {
    let cx = Checkout {
        coupons_resolvable: false,
        ..Checkout::new()
    };
    let order = place("SAVE-10", vec![item("abc", 1)]);
    let permits = Counted::default();

    let error =
        block_on(order.validate_async_limited_in(&cx, &permits)).expect_err("no coupon service");

    assert_eq!(error.kind(), ErrorKind::Unavailable);
    assert_eq!(error.path().to_string(), "coupon");
    assert!(matches!(
        error.unavailable(),
        Some(PlaceOrderUnavailable::CouponLive(Cause::Unresolved(_)))
    ));
    assert_eq!(permits.taken(), 0);
    assert_eq!(cx.coupon_lookups(), 0);
}

#[test]
fn coupon_service_down_keeps_its_cause_when_collecting() {
    let cx = Checkout::new();
    let order = place(COUPON_DOWN, vec![item("abc", 1)]);
    let permits = Counted::default();

    let errors = block_on(order.validate_all_async_limited_in(&cx, &permits))
        .expect_err("the coupon service is down");

    assert_eq!(errors.len(), 1);

    let error = errors.first().expect("one failure");

    assert_eq!(error.kind(), ErrorKind::Unavailable);
    assert_eq!(error.path().to_string(), "coupon");
    assert!(matches!(
        error.unavailable(),
        Some(PlaceOrderUnavailable::CouponLive(Cause::Failed(
            CatalogueDown
        )))
    ));
    assert_eq!(permits.taken(), 1);
    assert_eq!(cx.coupon_lookups(), 1);
}

#[test]
fn collecting_checks_every_well_formed_field_in_position_order() {
    let cx = Checkout::new();
    let order = place("FAKE-99", vec![item("abc", 1), item("nope", 1)]);

    let errors = block_on(order.validate_all_async_sorted_in(&cx)).expect_err("two failures");
    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();

    assert_eq!(
        lines,
        [
            "coupon: custom rule `CouponLive(Unknown)` failed",
            "items[1].sku: value not allowed",
        ]
    );
    assert_eq!(cx.coupon_lookups(), 1);
}

#[test]
fn sync_validation_ignores_async_validators() {
    let cx = Checkout::new();
    let order = place("FAKE-99", vec![item("abc", 1)]);

    assert!(order.validate_in(&cx).is_ok());
    assert_eq!(cx.coupon_lookups(), 0);
}

#[test]
fn absent_coupon_is_not_looked_up() {
    let cx = Checkout::new();
    let order = PlaceOrder {
        coupon: None,
        items: vec![item("abc", 1)],
    };

    assert!(block_on(order.validate_async_in(&cx)).is_ok());
    assert_eq!(cx.coupon_lookups(), 0);
}

#[test]
fn futures_are_send() {
    let cx = Checkout::new();
    let order = place("SAVE-10", vec![item("abc", 1)]);
    let create = super::order(vec![item("abc", 1)]);

    assert_send(&order.validate_async_in(&cx));
    assert_send(&order.validate_all_async_in(&cx));
    assert_send(&create.validate_async_in(&cx.shop));
}
