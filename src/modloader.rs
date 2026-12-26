//! Mod loader installation (Fabric/Forge) - stub.

use crate::error::{AppError, Result};

/// Installs a mod loader for the given Minecraft version.
pub async fn install_loader(_mc_version: &str, _loader: &str) -> Result<String> {
    Err(AppError::Other(
        "mod loader installation not yet implemented".into(),
    ))
}