//! The text the font crate measures and shapes: bodies, paragraphs and runs with the
//! values that apply to them, every inherited value already resolved. These are the
//! measuring subset of the model's text, so the font crate depends on no model type;
//! `slideglance-text` fills them from the model's applied values.

use std::collections::BTreeMap;

use slideglance_units::{Emu, HundredthPt, Pt};

use token::token_enum;

mod body;
mod paragraph;
mod run;
mod styles;

pub use body::*;
pub use paragraph::*;
pub use run::*;
pub use styles::*;

pub(crate) mod token;

#[cfg(test)]
mod tests;
