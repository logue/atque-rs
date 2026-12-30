//! Core library of Atque-rs: splits and merges Marathon / Aleph One scenarios.
//!
//! Everything here works on in-memory buffers (`&[u8]` in, structured data or
//! bytes out) and never touches the file system, so that the same code runs in
//! the Tauri app, in the native CLI and in WebAssembly.
//!
//! The binary formats and the design are described in `PLAN.md`.
