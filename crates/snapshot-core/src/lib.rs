//! The snapshot engine: discover -> classify -> select -> transform -> render -> count -> write.

pub mod classify;
pub mod defaults;
mod ignore_rules;
pub mod reason;
pub mod scan;

pub use reason::{Reason, Warning};
pub use scan::{Entry, Scan, ScanOptions, scan};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
