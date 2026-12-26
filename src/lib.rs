//! Rusty Launcher — core library.
//!
//! Contains all launcher logic: Mojang/Fabric/Forge installation, Java
//! management, Modrinth integration and game launching. The GUI lives in the
//! `rusty_launcher` binary (`src/main.rs`), the optional headless CLI in
//! `src/cli.rs`.

pub mod cli;
pub mod config;
pub mod download;
pub mod error;
pub mod events;
pub mod java;
pub mod launcher;
pub mod modloader;
pub mod modrinth;
pub mod mojang;
pub mod util;

pub use config::Config;
pub use error::{AppError, Result};
pub use events::AppEvent;
pub use launcher::{Loader, ProgressReporter};
