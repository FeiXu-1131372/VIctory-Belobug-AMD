//! Shared plumbing for every VIctory crate and tool.
//!
//! * [`config`]: where the user's files live (never inside the repository).
//! * [`policy`]: the runtime half of rule #1, refusing to write
//!   game-derived data into the source tree.
//! * [`logging`]: one tracing setup for all binaries.
//! * [`LANDED`]: a count the GPU side bumps and the loader's waits sleep on.

pub mod config;
pub mod logging;
pub mod policy;

pub use config::Config;
pub use policy::{PolicyError, ensure_outside_repo};

/// Bumped after each value written into title memory when the card's work lands
/// (`victory-gpu`'s `Written::write`), which then wakes the threads waiting on it, with
/// `VICTORY_THROTTLE_WAIT=1` (read where the waits are, `victory-loader`'s `console_insn`
/// `waits_sleep`, and in `victory-gpu`): a title thread waiting for its memory to change
/// sleeps on this count and looks at its memory again when woken.
pub static LANDED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
