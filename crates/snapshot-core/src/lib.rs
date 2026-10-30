//! The snapshot engine: discover -> classify -> select -> transform -> render -> count -> write.

pub mod classify;
pub mod decode;
pub mod defaults;
mod ignore_rules;
pub mod reason;
pub mod render;
pub mod scan;
pub mod select;
pub mod strip;
pub mod transform;

pub use reason::{Reason, Warning};
pub use scan::{Entry, Scan, ScanOptions, scan};
pub use select::{Decision, Filters, Override, Overrides, explain, select};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
