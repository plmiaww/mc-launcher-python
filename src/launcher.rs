//! Launcher progress reporting and loader selection.

use std::sync::Mutex;

/// Minecraft loader type.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Loader {
    #[default]
    Vanilla,
    Fabric,
    Forge,
}

/// Progress reporter shared between background tasks and the UI.
#[derive(Debug, Clone, Default)]
pub struct ProgressReporter {
    status: std::sync::Arc<Mutex<String>>,
    current: std::sync::Arc<Mutex<usize>>,
    max: std::sync::Arc<Mutex<usize>>,
}

impl ProgressReporter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn status(&self, text: &str) {
        if let Ok(mut s) = self.status.lock() {
            *s = text.to_string();
        }
    }

    pub fn set_max(&self, max: usize) {
        if let Ok(mut m) = self.max.lock() {
            *m = max;
        }
        if let Ok(mut c) = self.current.lock() {
            *c = 0;
        }
    }

    pub fn file_done(&self) {
        if let Ok(mut c) = self.current.lock() {
            *c += 1;
        }
    }

    pub fn get_status(&self) -> String {
        self.status.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn get_progress(&self) -> (usize, usize) {
        let c = self.current.lock().map(|c| *c).unwrap_or(0);
        let m = self.max.lock().map(|m| *m).unwrap_or(0);
        (c, m)
    }
}