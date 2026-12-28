//! The engine: reads Terraform and OpenTofu files, compares them with the lists of the AWS provider, and answers questions.
//!
//! It has no standard library. That is on purpose: a crate without it cannot open a file or a connection, so everything it
//! ever sees was handed to it, and everything it finds goes back to the caller. `cli` and `web` are two thin dresses around `api`.
//!
//! The way of a question: `project` (files to modules, with `syntax`) -> `check` (one module against one version of the
//! `lists`) -> `upgrade` (two versions, hints, the range, the history) -> `patch` -> `report` (JSON, text, GitHub, SARIF).
#![no_std]
#![forbid(unsafe_code)]
extern crate alloc;

pub mod api;
pub mod check;
pub mod facts;
pub mod json;
pub mod lists;
pub mod near;
pub mod patch;
pub mod project;
pub mod report;
pub mod syntax;
pub mod unzip;
pub mod upgrade;
pub mod version;
pub mod words;
