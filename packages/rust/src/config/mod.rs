//! The config other responses refer to by slug: a typed wrapper with a lookup per collection, and an opt-in cache that
//! keeps it current

mod cache;
mod lookups;
mod siege_config;

pub(crate) use cache::ConfigCache;
pub use cache::{BackgroundRefresh, ConfigCacheOptions};
pub use siege_config::SiegeConfig;
