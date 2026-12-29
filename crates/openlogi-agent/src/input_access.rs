//! Whether macOS would let the agent open HID devices *now*.
//!
//! macOS fixes a process's Input Monitoring answer when the process first asks:
//! an agent refused at startup keeps being told "no" after the user turns the
//! switch on. A new process gets the current answer, and a child is judged by
//! the identity of the process responsible for it, which is this agent. So the
//! agent asks through a short-lived copy of itself.
//!
//! The grant need not be Input Monitoring's own switch: macOS 26 also says yes to
//! a process that holds Accessibility.

use std::process::{Command, ExitCode, Stdio};

use tracing::debug;

/// Argument that makes the agent executable answer and exit, before it takes a
/// lock, writes a log or opens anything.
const CHECK_FLAG: &str = "--check-input-monitoring";

/// The child's half: `Some` when this process was started only to answer.
pub(crate) fn answer_check() -> Option<ExitCode> {
    let asked = std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == CHECK_FLAG);
    asked.then(|| {
        if openlogi_hid::permissions::has_access() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    })
}

/// Whether Input Monitoring is granted, seeing a grant this process predates.
/// Blocks for as long as a process takes to start.
pub(crate) fn granted_now() -> bool {
    openlogi_hid::permissions::has_access() || (cfg!(target_os = "macos") && ask_new_process())
}

fn ask_new_process() -> bool {
    let answer = std::env::current_exe().and_then(|path| {
        Command::new(path)
            .arg(CHECK_FLAG)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
    });
    match answer {
        Ok(status) => status.success(),
        Err(error) => {
            debug!(%error, "could not start the Input Monitoring check");
            false
        }
    }
}
