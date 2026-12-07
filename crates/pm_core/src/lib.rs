//! `pm_core` — pure-Rust headless domain & persistence library for «Ідея» (Project 1.2).
//!
//! Zero GUI or windowing dependencies; designed to power `pm_ui`, future CLI/Synevia tools,
//! and the Universal Assistant «Життя».

pub mod catalog;
pub mod db;
pub mod error;
pub mod evolution;
pub mod export;
pub mod manager;
pub mod markdown;
pub mod models;
pub mod profiles;
pub mod ranking;

pub use catalog::*;
pub use error::{PmError, PmResult};
pub use evolution::*;
pub use export::*;
pub use manager::ProjectManager;
pub use models::*;
pub use profiles::ProfileRegistry;
