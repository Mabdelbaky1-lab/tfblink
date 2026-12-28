//! The engine for a browser worker.
//! The module imports nothing: there is no function that it could call to send anything anywhere.
extern crate alloc;

mod exports;
mod watched;
