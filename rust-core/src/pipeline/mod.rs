//! Text processing pipeline: normalize, deduplicate, protect placeholders, cache.

pub mod cache;
pub mod dedupe;
pub mod normalize;
pub mod placeholder;

pub use cache::{Cache, CacheKey, CacheValue};
pub use dedupe::{DedupState, Deduplicator};
pub use normalize::normalize_text;
pub use placeholder::{protect_placeholders, restore_placeholders, ProtectedText};
