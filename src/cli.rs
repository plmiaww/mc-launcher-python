//! Optional headless CLI (stub).

use crate::error::Result;

pub async fn run() -> Result<()> {
    Err(crate::error::AppError::Other(
        "CLI mode not yet implemented".into(),
    ))
}