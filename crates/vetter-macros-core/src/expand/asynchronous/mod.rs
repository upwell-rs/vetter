//! `AsyncChecks<C>` for a derived type, emitted inside `__private::if_async!`.

mod collect;
mod fail_fast;
mod item;
mod join;

pub(super) use self::item::validate_async;
