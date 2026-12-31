//! Atque-rs Library
//!
//! Split and merge Marathon / Aleph One scenarios.

mod error;
mod logging;

pub use error::AppError;
pub use logging::{LogLevel, ResultExt, init_logging, send_log, send_log_with_handle};
