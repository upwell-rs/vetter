//! How vetter works, on a web shop's order form.
//!
//! Run it with `cargo run --example order`. It walks through:
//!
//! 1. Rules as attributes: `#[derive(Validate)]` turns `length`, `range`, `one_of` and `with`
//!    into direct comparisons, with no allocation when the value is valid.
//! 2. Two walks: `validate` stops at the first violation, `validate_all` collects every one.
//! 3. Errors to match on and to show: a small `ErrorKind`, a path such as `items[1].quantity`
//!    and a constraint such as `between 1 and 100`. They never contain the value itself.
//! 4. Custom codes: `#[derive(Code)]` enums for `with` functions and validators, lifted into the
//!    order's own code type so one `match` covers every field.
//! 5. Validators with state: `using = Validator` checks a value against something only the
//!    caller has (a catalogue here), handed out by a context through `Resolve`. A validator that
//!    cannot run reports the field as unavailable rather than invalid.

use std::error::Error;
use std::fmt;

use vetter::{Code, ErrorKind, Outcome, Resolve, ResolveError, Validate, ValidateExt, Validator};

/// The reasons an order's coupon is refused.
#[derive(Code)]
enum CouponCode {
    Expired,
}

/// One line of an order.
#[derive(Validate)]
struct Line {
    #[validate(length(min = 3, max = 12), using = InCatalogue)]
    sku: String,
    #[validate(range(min = 1, max = 100))]
    quantity: u32,
}

/// An order as it arrives from the form.
#[derive(Validate)]
struct Order {
    #[validate(length(min = 1), nested)]
    lines: Vec<Line>,
    #[validate(one_of("standard", "express"))]
    shipping: String,
    #[validate(with = coupon_live, code = CouponCode::Expired)]
    coupon: Option<String>,
}

/// A contact address, which needs no context: its rules are all built in.
#[derive(Validate)]
struct Contact {
    #[validate(length(min = 1, max = 64))]
    name: String,
    #[validate(with = looks_like_email)]
    email: String,
}

/// The catalogue service could not be reached.
#[derive(Debug)]
struct CatalogueDown;

impl fmt::Display for CatalogueDown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("catalogue service unreachable")
    }
}

impl Error for CatalogueDown {}

/// Why the catalogue refuses a SKU it knows.
#[derive(Code)]
enum SkuCode {
    Discontinued,
}

/// Checks that a SKU is sold, against the catalogue the context hands it.
struct InCatalogue {
    catalogue: Option<Catalogue>,
}

impl Validator<String> for InCatalogue {
    type Error = CatalogueDown;
    type Code = SkuCode;

    fn validate(&self, sku: &String) -> Result<(), Outcome<CatalogueDown, SkuCode>> {
        let Some(catalogue) = self.catalogue else {
            return Err(Outcome::Unavailable(CatalogueDown));
        };

        if catalogue.discontinued.contains(&sku.as_str()) {
            return Err(Outcome::Invalid(ErrorKind::Custom(SkuCode::Discontinued)));
        }

        if !catalogue.sold.contains(&sku.as_str()) {
            return Err(Outcome::Invalid(ErrorKind::OneOf));
        }

        Ok(())
    }
}

/// What the shop sells; in a real service, a database or a remote API.
#[derive(Clone, Copy)]
struct Catalogue {
    sold: &'static [&'static str],
    discontinued: &'static [&'static str],
}

/// The validation context: what a request handler has at hand, here the catalogue when it is up.
struct Shop {
    catalogue: Option<Catalogue>,
}

impl Resolve<InCatalogue> for Shop {
    fn resolve(&self) -> Result<InCatalogue, ResolveError> {
        Ok(InCatalogue {
            catalogue: self.catalogue,
        })
    }
}

fn coupon_live(coupon: &str) -> bool {
    !coupon.starts_with("SUMMER")
}

fn looks_like_email(email: &str) -> bool {
    email
        .split_once('@')
        .is_some_and(|(user, domain)| !user.is_empty() && domain.contains('.'))
}

fn line(sku: &str, quantity: u32) -> Line {
    Line {
        sku: sku.to_owned(),
        quantity,
    }
}

fn shop() -> Shop {
    Shop {
        catalogue: Some(Catalogue {
            sold: &["mug-blue", "mug-red", "tea-earl"],
            discontinued: &["mug-green"],
        }),
    }
}

/// Built-in rules on a type that needs no context, through `validate` and `validate_all`.
fn contact() {
    let contact = Contact {
        name: String::new(),
        email: "nobody".to_owned(),
    };
    let first = contact.validate().expect_err("the name is empty");
    let every = contact.validate_all().expect_err("both fields are wrong");

    println!("== A contact without a context");
    println!("validate() stops at the first violation:\n  {first}");
    println!("validate_all() collects every one:");

    for error in &every {
        println!("  {error}");
    }

    println!();
}

/// Fail-fast and collect-all on an order, with the catalogue handed out by the context.
fn order(shop: &Shop) {
    let order = Order {
        lines: vec![line("mug-blue", 2), line("mug-green", 0), line("??", 1)],
        shipping: "overnight".to_owned(),
        coupon: Some("SUMMER21".to_owned()),
    };
    let first = order.validate_in(shop).expect_err("the order is wrong");
    let every = order.validate_all_in(shop).expect_err("the order is wrong");

    println!("== An order, validated with the shop as its context");
    println!("first violation: {first}");
    println!("every violation:");

    for error in &every {
        println!("  {error}");
    }

    println!();
}

/// Matching on kinds and codes: one `match` over the order's generated code type.
fn react(shop: &Shop) {
    let order = Order {
        lines: vec![line("mug-green", 1)],
        shipping: "standard".to_owned(),
        coupon: Some("SUMMER21".to_owned()),
    };
    let errors = order.validate_all_in(shop).expect_err("the order is wrong");

    println!("== Reacting to errors by kind and code");

    for error in &errors {
        let advice = match error.kind() {
            ErrorKind::Custom(OrderCode::Lines(LineCode::InCatalogue(SkuCode::Discontinued))) => {
                "offer the successor product"
            }
            ErrorKind::Custom(OrderCode::CouponCode(CouponCode::Expired)) => "drop the coupon",
            ErrorKind::Length | ErrorKind::Range | ErrorKind::OneOf => "fix the form field",
            _ => "show the message as is",
        };

        let path = error.path().to_string();

        println!("  {path:<18} rule `{}`: {advice}", error.rule());
    }

    println!();
}

/// A validator that cannot run: the field is unavailable, not invalid, and the cause is kept.
fn outage() {
    let down = Shop { catalogue: None };
    let order = Order {
        lines: vec![line("mug-blue", 1)],
        shipping: "standard".to_owned(),
        coupon: None,
    };
    let error = order.validate_in(&down).expect_err("the catalogue is down");

    println!("== The catalogue is down");
    println!("  {error}");
    println!("  invalid input? {}", error.kind().is_invalid_input());

    if let Some(cause) = error.unavailable() {
        println!("  caused by: {cause}");
    }
}

fn main() {
    let shop = shop();

    contact();
    order(&shop);
    react(&shop);
    outage();
}
