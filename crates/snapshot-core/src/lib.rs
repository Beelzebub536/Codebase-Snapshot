//! The snapshot engine: discover -> classify -> select -> transform -> render -> count -> write.

pub mod classify;
pub mod config;
pub mod decode;
pub mod defaults;
pub mod generate;
pub mod git;
mod ignore_rules;
pub mod output;
pub mod reason;
pub mod render;
pub mod scan;
pub mod select;
pub mod strip;
pub mod tokens;
pub mod transform;

pub use ignore_rules::why_not_scanned;
pub use reason::{Reason, Warning};
pub use generate::{Control, Options, Summary, generate, generate_with};
pub use scan::{Entry, Scan, ScanOptions, scan};
pub use select::{Decision, Filters, Override, Overrides, explain, relative_to, select};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
