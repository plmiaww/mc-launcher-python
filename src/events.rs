//! Events sent from background tasks to the UI thread.

use crate::modrinth::ModHit;

#[derive(Debug, Clone)]
pub enum AppEvent {
    /// A line for the log panel.
    Log(String),
    /// The current status line.
    Status(String),
    /// Installation progress (file counts, like `setMax`/`setProgress`).
    Progress { current: usize, max: usize },
    /// A background task finished successfully.
    TaskDone(String),
    /// A background task failed.
    TaskFailed(String),
    /// The version dropdown should be replaced with this list.
    VersionsFetched(Vec<String>),
    /// Modrinth search results.
    ModResults(Vec<ModHit>),
    /// The game process was spawned.
    GameLaunched,
    /// One line of the game's stdout/stderr.
    GameLine(String),
    /// The game process exited with the given code.
    GameExited(i32),
}
