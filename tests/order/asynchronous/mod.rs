//! `async_using` beside `using` and `nested`, driven by a hand-written executor.

#[path = "../../common/executor.rs"]
mod executor;

mod borrowed;
mod coupon;

use vetter::{AsyncValidator, Permits, ValidateAsync};

use self::executor::{assert_send, block_on};
use super::*;

/// Codes the coupon service reports.
#[derive(Code)]
enum CouponCode {
    Unknown,
}

/// The coupon the coupon service cannot answer for.
const COUPON_DOWN: &str = "DOWN";

/// Asks a remote service whether a coupon is live.
struct CouponLive {
    lookups: Arc<AtomicUsize>,
}

impl AsyncValidator<String> for CouponLive {
    type Error = CatalogueDown;
    type Code = CouponCode;

    async fn validate(&self, coupon: &String) -> Result<(), Outcome<CatalogueDown, CouponCode>> {
        self.lookups.fetch_add(1, Ordering::SeqCst);

        if coupon == COUPON_DOWN {
            return Err(Outcome::Unavailable(CatalogueDown));
        }

        if coupon != "SAVE-10" {
            return Err(Outcome::Invalid(ErrorKind::Custom(CouponCode::Unknown)));
        }

        Ok(())
    }
}

/// A context handing out both the sync and the async validator.
struct Checkout {
    shop: Shop,
    coupons_resolvable: bool,
    coupons: Arc<AtomicUsize>,
}

impl Checkout {
    fn new() -> Self {
        Self {
            shop: Shop::new(Some(CATALOGUE)),
            coupons_resolvable: true,
            coupons: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn coupon_lookups(&self) -> usize {
        self.coupons.load(Ordering::SeqCst)
    }
}

impl Resolve<SkuKnown> for Checkout {
    fn resolve(&self) -> Result<SkuKnown, ResolveError> {
        self.shop.resolve()
    }
}

impl Resolve<CouponLive> for Checkout {
    fn resolve(&self) -> Result<CouponLive, ResolveError> {
        if !self.coupons_resolvable {
            return Err(ResolveError::of::<CouponLive>().with_source(CatalogueDown));
        }

        Ok(CouponLive {
            lookups: Arc::clone(&self.coupons),
        })
    }
}

/// An order whose coupon is checked remotely.
#[derive(Validate)]
struct PlaceOrder {
    #[validate(length(min = 4), async_using = CouponLive)]
    coupon: Option<String>,
    #[validate(nested)]
    items: Vec<Item>,
}

/// Permits without a bound, counting how many were taken.
#[derive(Default)]
struct Counted(AtomicUsize);

impl Counted {
    fn taken(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Permits for Counted {
    async fn permit(&self) -> impl Send {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn place(coupon: &str, items: Vec<Item>) -> PlaceOrder {
    PlaceOrder {
        coupon: Some(coupon.to_owned()),
        items,
    }
}
