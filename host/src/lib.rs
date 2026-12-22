//! gdhost: the native host for GamingDen (docs/contracts/runtime.md).
//!
//! The application is PostScript; this crate owns the one persistent PSCat
//! interpreter, the window, storage and the outbound services.

// Interpreter memory limits (contract section 9) need pscat's counting allocator.
#[global_allocator]
static ALLOC: pscat::TrackingAllocator = pscat::TrackingAllocator;

pub mod cli;
pub mod headless;
pub mod inference;
pub mod manifest;
pub mod plain;
pub mod proc;
pub mod runtime;
pub mod services;
pub mod speech;
pub mod store;
pub mod wav;
pub mod window;

/// `/host` in the config dict.
pub const HOST_VERSION: &str = "gdhost 0.1.0";
/// The runtime contract version this host implements.
pub const CONTRACT: i64 = 1;
/// The pscat version the host is built against (manifest `requires.pscat` is checked against it).
pub const PSCAT_VERSION: &str = "0.8.0";
/// Stage size in units (contract section 1).
pub const STAGE_W: u32 = 1280;
pub const STAGE_H: u32 = 800;
/// Tick rate in Hz.
pub const TICK_HZ: u64 = 30;
