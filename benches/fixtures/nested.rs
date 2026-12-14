//! The nested fixture, shaped like `tests/order.rs`: a `Vec` of lines, each with its own rules.

use vetter::Validate;

use super::case::Case;
use super::context::{GONE_SKU, SkuListed};

/// How many lines an order has.
pub const LINES: usize = 16;

/// One line of an order.
#[derive(Validate)]
pub struct Item {
    #[validate(length(min = 3), async_using = SkuListed)]
    pub sku: String,
    #[validate(range(min = 1, max = 100))]
    pub quantity: u32,
}

/// An order of [`LINES`] lines.
#[derive(Validate)]
pub struct CreateOrder {
    #[validate(nested)]
    #[validate(length(min = 1))]
    pub items: Vec<Item>,
    #[validate(with = coupon_live)]
    pub coupon: Option<String>,
}

pub fn coupon_live(coupon: &str) -> bool {
    !coupon.starts_with("OLD")
}

/// An order line with `sku` and `quantity`.
fn line(sku: &str, quantity: u32) -> Item {
    Item {
        sku: sku.to_owned(),
        quantity,
    }
}

impl CreateOrder {
    /// The input for `case`.
    pub fn of(case: Case) -> Self {
        let mut items: Vec<Item> = (0..LINES).map(|_| line("abc", 2)).collect();
        let mut coupon = Some("SAVE-10".to_owned());

        match case {
            Case::Valid => {}
            Case::One => items[LINES / 2].quantity = 0,
            Case::Many => {
                items = (0..LINES).map(|_| line("ab", 0)).collect();
                coupon = Some("OLD-10".to_owned());
            }
            Case::AsyncOne => items[LINES / 2].sku = GONE_SKU.to_owned(),
        }

        Self { items, coupon }
    }
}
