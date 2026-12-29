//! The daily nudge that keeps 11mouse current while its window stays closed.
//!
//! The agent is the only process that is always running, so it owns the clock
//! and nothing else: once a day it starts the app's own executable with
//! [`brand::UPDATE_FLAG`]. That process reads the user's switches, checks the
//! feed, verifies and swaps the bundle; a build that cannot update itself says
//! so and exits. No network code or update policy lives here.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use openlogi_core::brand;
use openlogi_core::update_schedule::{self, UpdateSchedule};
use tracing::{info, warn};

/// How long after the agent starts the first check runs: clear of login, when
/// the network may not be up and everything else is starting too.
const FIRST_CHECK: Duration = Duration::from_mins(5);

/// Start the clock on its own thread. A bare or dev-profile agent has no
/// installed app to keep current.
pub fn spawn() {
    if openlogi_core::paths::is_dev_profile() {
        return;
    }
    let Some(app) = std::env::current_exe()
        .ok()
        .and_then(|executable| app_executable(&executable))
    else {
        info!("not running from the app bundle; daily update check disabled");
        return;
    };
    let result = std::thread::Builder::new()
        .name("openlogi-update-check".into())
        .spawn(move || {
            let mut schedule = UpdateSchedule::default();
            std::thread::sleep(FIRST_CHECK);
            loop {
                if schedule.take_due(SystemTime::now()) {
                    run(&app);
                }
                std::thread::sleep(update_schedule::TICK);
            }
        });
    if let Err(error) = result {
        warn!(%error, "could not start the daily update check");
    }
}

/// The app's own executable, from the agent's.
fn app_executable(agent: &Path) -> Option<PathBuf> {
    brand::app_bundle_root(agent).map(|app| app.join("Contents/MacOS").join(brand::GUI_EXECUTABLE))
}

/// Run one unattended update to its end.
///
/// In a process group of its own: a successful update re-registers the login
/// item, which ends this agent, and launchd takes the rest of a job's process
/// group down with it. The updater has to outlive that to register the new one.
fn run(app: &Path) {
    use std::os::unix::process::CommandExt as _;

    info!("daily update check");
    match Command::new(app)
        .arg(brand::UPDATE_FLAG)
        .process_group(0)
        .output()
    {
        Ok(output) => {
            // The updater logs to stderr, which nothing else keeps.
            for line in String::from_utf8_lossy(&output.stderr).lines() {
                info!(updater = line, "update check");
            }
            if !output.status.success() {
                warn!(status = %output.status, "the update check failed");
            }
        }
        Err(error) => warn!(%error, app = %app.display(), "could not start the update check"),
    }
}
