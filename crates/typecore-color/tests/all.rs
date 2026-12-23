//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod deterministic_math;
mod hsl_precision;
mod linear_precision;
mod resolver;
#[path = "transforms/main.rs"]
mod transforms;
#[path = "transforms_ecma/main.rs"]
mod transforms_ecma;
mod transforms_measured;
