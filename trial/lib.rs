//! The same exported functions as the real module (web/src/exports.rs), without the standard library.
#![no_std]
extern crate alloc;

mod bare;
#[path = "../web/src/exports.rs"]
mod exports;
