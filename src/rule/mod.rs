//! Rules: pure, describable checks built at compile time, and the built-in ones.

mod custom;
mod definition;
mod length;
mod non_empty;
mod one_of;
mod range;

#[cfg(feature = "regex")]
mod pattern;

pub use custom::Custom;
pub use definition::Rule;
pub use length::Length;
pub use non_empty::NonEmpty;
pub use one_of::OneOf;
pub use range::Range;

#[cfg(feature = "regex")]
pub use pattern::Pattern;
