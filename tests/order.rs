//! The design doc's `CreateOrder`: validators resolved from a context, sync and async.

#![cfg(feature = "derive")]

use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use vetter::{Cause, Code, ErrorKind, Outcome, Resolve, ResolveError, Validate, Validator};

/// The catalogue could not be reached.
#[derive(Debug)]
struct CatalogueDown;

impl fmt::Display for CatalogueDown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("catalogue unreachable")
    }
}

impl Error for CatalogueDown {}

/// Codes the catalogue reports for a SKU it knows but no longer sells.
#[derive(vetter::Code)]
enum SkuCode {
    Discontinued,
}

/// SKUs the catalogue knows but no longer sells.
const DISCONTINUED: &[&str] = &["old"];

/// Checks that a SKU is in the catalogue, counting its lookups.
struct SkuKnown {
    catalogue: Option<&'static [&'static str]>,
    lookups: Arc<AtomicUsize>,
}

impl Validator<String> for SkuKnown {
    type Error = CatalogueDown;
    type Code = SkuCode;

    fn validate(&self, sku: &String) -> Result<(), Outcome<CatalogueDown, SkuCode>> {
        self.lookups.fetch_add(1, Ordering::SeqCst);

        let Some(catalogue) = self.catalogue else {
            return Err(Outcome::Unavailable(CatalogueDown));
        };

        if DISCONTINUED.contains(&sku.as_str()) {
            return Err(Outcome::Invalid(ErrorKind::Custom(SkuCode::Discontinued)));
        }

        if !catalogue.contains(&sku.as_str()) {
            return Err(Outcome::Invalid(ErrorKind::OneOf));
        }

        Ok(())
    }
}

/// The validation context: a hand-written scope that hands out [`SkuKnown`].
struct Shop {
    resolvable: bool,
    catalogue: Option<&'static [&'static str]>,
    lookups: Arc<AtomicUsize>,
}

impl Shop {
    fn new(catalogue: Option<&'static [&'static str]>) -> Self {
        Self {
            resolvable: true,
            catalogue,
            lookups: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn lookups(&self) -> usize {
        self.lookups.load(Ordering::SeqCst)
    }
}

impl Resolve<SkuKnown> for Shop {
    fn resolve(&self) -> Result<SkuKnown, ResolveError> {
        if !self.resolvable {
            return Err(ResolveError::of::<SkuKnown>().with_source(CatalogueDown));
        }

        Ok(SkuKnown {
            catalogue: self.catalogue,
            lookups: Arc::clone(&self.lookups),
        })
    }
}

/// Codes an order reports from its own checks.
#[derive(vetter::Code)]
enum OrderCode {
    CouponExpired,
}

/// One line of an order.
#[derive(Validate)]
struct Item {
    #[validate(length(min = 3), using = SkuKnown)]
    sku: String,
    #[validate(range(min = 1, max = 100))]
    quantity: u32,
}

/// The order, as in the design doc.
#[derive(Validate)]
struct CreateOrder {
    #[validate(nested)]
    #[validate(length(min = 1))]
    items: Vec<Item>,
    #[validate(with = coupon_live, code = OrderCode::CouponExpired)]
    coupon: Option<String>,
}

fn coupon_live(coupon: &str) -> bool {
    !coupon.starts_with("OLD")
}

const CATALOGUE: &[&str] = &["abc", "xyz"];

fn item(sku: &str, quantity: u32) -> Item {
    Item {
        sku: sku.to_owned(),
        quantity,
    }
}

fn order(items: Vec<Item>) -> CreateOrder {
    CreateOrder {
        items,
        coupon: None,
    }
}

fn assert_code<C: Code>(_: C) {}

#[test]
fn known_skus_pass() {
    let shop = Shop::new(Some(CATALOGUE));
    let order = order(vec![item("abc", 1), item("xyz", 2)]);

    assert!(order.validate_in(&shop).is_ok());
    assert!(order.validate_all_in(&shop).is_ok());
    assert_eq!(shop.lookups(), 4);
}

#[test]
fn unknown_sku_is_invalid_at_its_element() {
    let shop = Shop::new(Some(CATALOGUE));
    let order = order(vec![item("abc", 1), item("nope", 1)]);

    let error = order.validate_in(&shop).expect_err("unknown sku");

    assert_eq!(error.kind(), ErrorKind::OneOf);
    assert_eq!(error.rule(), "SkuKnown");
    assert_eq!(error.path().to_string(), "items[1].sku");
    assert!(error.constraint().is_none());
}

#[test]
fn validator_code_is_lifted_through_the_item() {
    let shop = Shop::new(Some(CATALOGUE));
    let order = order(vec![item("abc", 1), item("old", 1)]);

    let error = order.validate_in(&shop).expect_err("discontinued sku");

    assert_eq!(
        error.kind(),
        ErrorKind::Custom(CreateOrderCode::Items(ItemCode::SkuKnown(
            SkuCode::Discontinued
        )))
    );
    assert_eq!(error.rule(), "SkuKnown");
    assert_eq!(error.path().to_string(), "items[1].sku");
    assert_eq!(
        error.to_string(),
        "items[1].sku: custom rule `Items(SkuKnown(Discontinued))` failed"
    );
}

#[test]
fn fail_fast_stops_looking_up_after_the_first_failure() {
    let shop = Shop::new(Some(CATALOGUE));
    let order = order(vec![item("nope", 1), item("abc", 1), item("xyz", 1)]);

    let error = order.validate_in(&shop).expect_err("unknown sku");

    assert_eq!(error.path().to_string(), "items[0].sku");
    assert_eq!(shop.lookups(), 1);

    let all = order.validate_all_in(&shop).expect_err("unknown sku");

    assert_eq!(all.len(), 1);
    assert_eq!(shop.lookups(), 1 + 3);
}

#[test]
fn unresolved_validator_is_unavailable_with_a_typed_cause() {
    let shop = Shop {
        resolvable: false,
        ..Shop::new(Some(CATALOGUE))
    };
    let order = order(vec![item("abc", 1)]);

    let error = order.validate_in(&shop).expect_err("no validator");

    assert_eq!(error.kind(), ErrorKind::Unavailable);
    assert!(matches!(
        error.unavailable(),
        Some(CreateOrderUnavailable::Items(ItemUnavailable::SkuKnown(
            Cause::Unresolved(_)
        )))
    ));
    assert_eq!(shop.lookups(), 0);
}

#[test]
fn unresolved_validator_chain_ends_at_the_containers_error() {
    let shop = Shop {
        resolvable: false,
        ..Shop::new(Some(CATALOGUE))
    };
    let order = order(vec![item("abc", 1)]);

    let error = order.validate_in(&shop).expect_err("no validator");
    let mut chain = vec![error.to_string()];
    let mut next = error.source();

    while let Some(source) = next {
        chain.push(source.to_string());
        next = source.source();
    }

    assert_eq!(chain.len(), 3);
    assert_eq!(chain[0], "items[0].sku: validator unavailable");
    assert!(chain[1].contains("could not be resolved"));
    assert_eq!(chain[2], "catalogue unreachable");
}

#[test]
fn failed_validator_chain_shows_its_error_once() {
    let shop = Shop::new(None);
    let order = order(vec![item("abc", 1)]);

    let error = order.validate_in(&shop).expect_err("catalogue down");
    let mut chain = vec![error.to_string()];
    let mut next = error.source();

    while let Some(source) = next {
        chain.push(source.to_string());
        next = source.source();
    }

    assert!(matches!(
        error.unavailable(),
        Some(CreateOrderUnavailable::Items(ItemUnavailable::SkuKnown(
            Cause::Failed(CatalogueDown)
        )))
    ));
    assert_eq!(
        chain,
        [
            "items[0].sku: validator unavailable",
            "catalogue unreachable"
        ]
    );
}

#[test]
fn collecting_skips_validators_of_fields_whose_rules_failed() {
    let shop = Shop::new(Some(CATALOGUE));
    let order = order(vec![item("ab", 0), item("nope", 1)]);

    let errors = order.validate_all_in(&shop).expect_err("three failures");
    let lines: Vec<String> = errors.iter().map(ToString::to_string).collect();

    assert_eq!(
        lines,
        [
            "items[0].sku: length out of bounds (at least 3)",
            "items[0].quantity: value out of range (between 1 and 100)",
            "items[1].sku: value not allowed",
        ]
    );
    assert_eq!(shop.lookups(), 1);
}

#[test]
fn a_user_code_is_wrapped_beside_nested_codes() {
    let shop = Shop::new(Some(CATALOGUE));
    let mut order = order(vec![item("abc", 1)]);

    order.coupon = Some("OLD-10".to_owned());

    let error = order.validate_in(&shop).expect_err("expired coupon");

    assert_eq!(
        error.kind(),
        ErrorKind::Custom(CreateOrderCode::OrderCode(OrderCode::CouponExpired))
    );
    assert_eq!(error.path().to_string(), "coupon");
    assert_code(CreateOrderCode::OrderCode(OrderCode::CouponExpired));
}

#[test]
fn empty_order_fails_its_own_rule() {
    let shop = Shop::new(Some(CATALOGUE));

    let error = order(Vec::new()).validate_in(&shop).expect_err("no items");

    assert_eq!(error.kind(), ErrorKind::Length);
    assert_eq!(error.path().to_string(), "items");
}

#[path = "order/borrowed.rs"]
mod borrowed;

#[cfg(feature = "async")]
#[path = "order/asynchronous/mod.rs"]
mod asynchronous;
