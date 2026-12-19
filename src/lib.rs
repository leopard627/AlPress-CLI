//! Compact a single terminal capture for review. Callers retain the source
//! and handle storage, retrieval and delivery. This library performs no I/O.
//!
//! ```
//! use alpress::{Kind, plan_with_focus};
//!
//! let log = "test cart::totals ... ok\n".repeat(40) + "ERROR checkout mismatch\n";
//! let review = plan_with_focus(log.as_bytes(), Kind::Tests, Some("checkout"));
//! let delivered = review.as_deref().unwrap_or(&log);
//! assert!(delivered.contains("ERROR checkout mismatch"));
//! ```
#![forbid(unsafe_code)]

mod columns;
mod filters;
mod keywords;
mod outline;
mod policy;
mod review;
mod series;

pub use filters::Kind;
use keywords::Keywords;
pub use policy::{plan_outline, plan_output, plan_with_focus};

/// Larger streams pass through without compression or storage.
pub const MAX_OUTPUT_BYTES: usize = 4 * 1024 * 1024;
