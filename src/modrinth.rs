//! Modrinth API integration (stub).

use serde::Deserialize;

/// A single Modrinth search hit.
#[derive(Debug, Clone, Deserialize)]
pub struct ModHit {
    pub title: String,
    pub slug: String,
    pub description: Option<String>,
    pub versions: Vec<String>,
    pub loaders: Vec<String>,
}

impl ModHit {
    pub fn new(title: &str, slug: &str) -> Self {
        Self {
            title: title.to_string(),
            slug: slug.to_string(),
            description: None,
            versions: Vec::new(),
            loaders: Vec::new(),
        }
    }
}