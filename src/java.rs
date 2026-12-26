//! Java runtime detection and management (stub).

use crate::error::{AppError, Result};

/// Detects a suitable Java executable for a given Minecraft version.
pub fn detect_java(_version: &str) -> Result<String> {
    Err(AppError::JavaNotFound(
        "Java autodetection not yet implemented".into(),
    ))
}

/// Returns the Java major version required for a Minecraft version.
pub fn required_major_version(_mc_version: &str) -> u32 {
    // Java 17 for 1.18+, Java 21 for 1.20.5+, Java 8 for older
    17
}