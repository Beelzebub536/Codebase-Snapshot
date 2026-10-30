//! The snapshot engine: discover -> classify -> select -> transform -> render -> count -> write.

pub mod classify;
pub mod reason;

pub use reason::{Reason, Warning};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
