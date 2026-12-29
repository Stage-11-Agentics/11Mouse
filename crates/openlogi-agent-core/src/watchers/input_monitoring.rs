//! Input Monitoring permission polling watcher.

use std::time::Duration;

use tokio::sync::mpsc;

use super::poll::{self, Poll};

/// Watch macOS Input Monitoring permission changes through `read`, the agent's
/// own answer to "may I open devices": the state this process was started with
/// is not enough, since macOS keeps serving it after the user changes it.
pub fn spawn(
    period: Duration,
    read: impl Fn() -> bool + Send + 'static,
) -> mpsc::UnboundedReceiver<bool> {
    if !cfg!(target_os = "macos") {
        // Only macOS gates HID access behind a privacy grant.
        return poll::constant(true);
    }
    Poll {
        name: "openlogi-input-monitoring-watcher",
        period,
        degrades: "the permission status won't auto-refresh",
    }
    .on_change(read)
}
