//! The part of Markdown MkII that does not depend on the interface: notes, search, encryption, Markdown.

pub mod crypto;
mod error;
pub mod legacy;
pub mod markdown;
pub mod settings;
pub mod store;
pub mod tools;
pub mod transfer;
pub mod update;

pub use error::{Error, Result};
