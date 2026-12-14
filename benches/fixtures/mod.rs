//! Fixtures shared by the benches: a flat and a nested type, each with valid and failing inputs.
//!
//! Each bench uses part of them.

#![allow(dead_code, reason = "each bench uses part of the fixtures")]

pub mod case;
pub mod context;
pub mod flat;
pub mod nested;
