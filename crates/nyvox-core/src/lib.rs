//! Platform-neutral Nyvox core contracts.
//!
//! This crate holds shared types and module boundaries only. Runtime capture,
//! network, UI, and platform implementation dependencies are added by later
//! OpenSpec tasks.

pub mod audio;
pub mod context;
pub mod diagnostics;
pub mod engine;
pub mod insertion;
pub mod mocks;
pub mod pipeline;
pub mod post_processing;
pub mod session;
pub mod settings;
pub mod types;
pub mod vad;

#[cfg(feature = "windows")]
pub mod windows;
