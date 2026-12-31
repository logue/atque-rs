//! Core library of Atque-rs: splits and merges Marathon / Aleph One scenarios.
//!
//! Everything here works on in-memory buffers (`&[u8]` in, structured data or
//! bytes out) and never touches the file system, so that the same code runs in
//! the Tauri app, in the native CLI and in WebAssembly.
//!
//! The formats are described in `app/docs/content/en/design/`, the design in
//! `PLAN.md`.

mod bytes;
pub mod encoding;
mod error;
pub mod lint;
pub mod macbinary;
pub mod media;
mod message;
mod picture;
pub mod resource;
pub mod scenario;
mod sound;
pub mod str_list;
mod tag;
pub mod terminal;
pub mod wad;

pub use error::{Error, Result};
pub use message::Language;
pub use tag::Tag;
