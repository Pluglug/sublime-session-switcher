pub const APP_NAME: &str = "sss";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod config;
pub mod error;
pub mod paths;
pub mod process;
pub mod snapshot;

pub use error::{Result, SssError};
pub use snapshot::{SnapshotFiles, SnapshotMeta, SnapshotRecord, SublimePaths};
