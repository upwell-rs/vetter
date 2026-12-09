//! Which input a bench validates.

use std::fmt::{self, Display, Formatter};

/// The input a bench validates.
#[derive(Clone, Copy, Debug)]
pub enum Case {
    /// Every rule passes.
    Valid,
    /// One sync rule fails, in the middle of the walk.
    One,
    /// Every sync rule fails.
    Many,
    /// Every sync rule passes and one async validator fails.
    AsyncOne,
}

impl Case {
    /// The inputs a sync walk tells apart.
    pub const SYNC: [Self; 3] = [Self::Valid, Self::One, Self::Many];

    /// Every input.
    pub const ALL: [Self; 4] = [Self::Valid, Self::One, Self::Many, Self::AsyncOne];
}

impl Display for Case {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}
