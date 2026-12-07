//! Output of the derive that depends on vetter's own `async` feature.
//!
//! The derive always emits its async items through these macros, so vetter's features alone
//! decide whether they exist: the macro crates have no `async` feature to unify on separately.

/// Expands its input with the `async` feature, else to nothing.
#[cfg(feature = "async")]
#[doc(hidden)]
#[macro_export]
macro_rules! __vetter_if_async {
    ($($item:tt)*) => {
        $($item)*
    };
}

/// Expands its input with the `async` feature, else to nothing.
#[cfg(not(feature = "async"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __vetter_if_async {
    ($($item:tt)*) => {};
}

/// Marks an `async_using` attribute: nothing with the `async` feature, else a compile error
/// naming the feature.
#[cfg(feature = "async")]
#[doc(hidden)]
#[macro_export]
macro_rules! __vetter_async_using {
    () => {};
}

/// Marks an `async_using` attribute: nothing with the `async` feature, else a compile error
/// naming the feature.
#[cfg(not(feature = "async"))]
#[doc(hidden)]
#[macro_export]
macro_rules! __vetter_async_using {
    () => {
        ::core::compile_error!(
            "`async_using` needs the `async` feature: enable the `async` feature of `vetter`"
        );
    };
}
