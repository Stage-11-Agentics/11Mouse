//! Opt-in update check, backed by the [`gpui_updater`] crate.
//!
//! A single shared [`Updater`] entity is installed at GPUI startup via
//! [`install`] and published as a [`SharedUpdater`] global. When
//! [`AppSettings::check_for_updates`] is enabled, one check runs on launch and
//! one a day after that; the result is surfaced in Settings → Updates. With
//! [`AppSettings::auto_install_updates`] also on, a found update downloads and
//! stages in the background (applied on next restart); otherwise no download,
//! no polling.
//!
//! The manual "Check for Updates" button in Settings → Updates works regardless
//! of the setting — it is always user-initiated — and reuses this same shared
//! entity, so a launch-time result is already visible when the window opens.
//!
//! The settings window is rarely open, so the launch check alone would leave
//! most installs behind. Once a day the agent runs this executable with
//! [`UPDATE_FLAG`]: [`run_unattended`] does the same check, verification and
//! swap with no window, when both switches are on.

use std::time::SystemTime;

use anyhow::Context as _;
use gpui::{App, AppContext as _, Entity, Global, Subscription};
use gpui_updater::{
    EngineConfig, Installed, StaticManifestSource, UpdateEngine, UpdateStatus, Updater,
    Verification, Version,
};
use openlogi_core::brand::{FINISH_UPDATE_FLAG, UPDATE_FLAG, UPDATE_MANIFEST_URL};
use openlogi_core::config::{AppSettings, Config};
use openlogi_core::single_instance::{self, InstanceError, Role};
use openlogi_core::update_schedule::{self, UpdateSchedule};
use tracing::info;

use crate::state::AppState;

/// The feed this build reads: the public one, unless the build named another
/// (the update rehearsal in `fork/release/README.md` does).
const MANIFEST_URL: &str = match option_env!("OPENLOGI_UPDATE_MANIFEST_URL") {
    Some(url) => url,
    None => UPDATE_MANIFEST_URL,
};

/// Base64 minisign public key, embedded at build time by the release script.
/// Absent in local/dev builds, which then fail closed (see [`new_entity`]).
const MINISIGN_PUBLIC_KEY: Option<&str> = option_env!("OPENLOGI_UPDATE_MINISIGN_PUBLIC_KEY");

/// The feed and the key again, kept whole in the executable: the compiler is
/// free to build a short string out of immediates, and `fork/release/build.sh`
/// reads both back from every architecture before it signs one.
#[used]
static EMBEDDED_TRUST: (&str, Option<&str>) = (MANIFEST_URL, MINISIGN_PUBLIC_KEY);

/// App-global handle to the shared updater entity.
#[derive(Clone)]
pub struct SharedUpdater(pub Entity<Updater>);

impl Global for SharedUpdater {}

/// Holds the auto-install observer alive for the app's lifetime. Dropping the
/// [`Subscription`] would stop the "download a found update in the background"
/// behaviour, so it lives in a global rather than a local.
struct AutoInstaller(#[expect(dead_code, reason = "held to keep the observer alive")] Subscription);

impl Global for AutoInstaller {}

/// Build a fresh updater entity for this app's static update manifest and
/// running version. The asset is matched by platform metadata and, under
/// [`Verification::Strict`], verified against both the manifest's SHA-256 and a
/// minisign signature made with [`MINISIGN_PUBLIC_KEY`].
///
/// Release builds embed that key and update normally. A build without it
/// (local/dev) fails closed: `check` returns an error rather than installing an
/// unverified artifact.
pub fn new_entity(cx: &mut App) -> Entity<Updater> {
    cx.new(|cx| Updater::new(manifest_source(), engine_config(), cx))
}

fn manifest_source() -> StaticManifestSource {
    StaticManifestSource::new(MANIFEST_URL)
        .os(std::env::consts::OS)
        .arch(release_arch())
        .format(release_format())
}

fn engine_config() -> EngineConfig {
    #[expect(
        clippy::expect_used,
        reason = "CARGO_PKG_VERSION is cargo-provided and always valid semver"
    )]
    let version = Version::parse(env!("CARGO_PKG_VERSION")).expect("valid embedded version");
    let config = EngineConfig::new(version).verification(Verification::Strict);
    match minisign_public_key() {
        Some(key) => config.minisign_public_key(key),
        None => config,
    }
}

/// Run the windowless half of the updater when `argument` asks for it; `None`
/// means this is an ordinary launch of the app.
pub fn run_command(argument: Option<&str>) -> Option<anyhow::Result<()>> {
    match argument {
        Some(UPDATE_FLAG) => Some(run_unattended()),
        Some(FINISH_UPDATE_FLAG) => Some(
            super::registration::ensure_registered()
                .map_err(|error| anyhow::anyhow!("could not re-register the agent: {error}")),
        ),
        _ => None,
    }
}

/// Whether the user asked for updates to arrive by themselves: found *and*
/// installed. A check alone has nowhere to show its answer without a window.
fn wants_unattended(settings: &AppSettings) -> bool {
    settings.check_for_updates && settings.auto_install_updates
}

/// Check, download, verify and install a newer version with no window.
///
/// An open settings window runs its own updater and wins: nothing starts while
/// it holds the GUI's single-instance lock. The swap happens under that lock;
/// the download does not, so opening the app is refused only for the seconds
/// the swap takes.
fn run_unattended() -> anyhow::Result<()> {
    if is_fork_build() {
        info!("no signing key in this build; it never updates itself");
        return Ok(());
    }
    if !wants_unattended(&Config::load_or_default()?.app_settings) {
        info!("automatic updates are off");
        return Ok(());
    }
    match single_instance::acquire(Role::Gui) {
        Ok(guard) => drop(guard),
        Err(InstanceError::AlreadyRunning { .. }) => {
            info!("the app is open and keeps itself current");
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    }
    let app = gpui_updater::current_install_root()?;
    prepare_folder(&app)?;
    let engine = UpdateEngine::new(manifest_source(), engine_config());
    let Some(release) = engine.check()? else {
        info!(version = env!("CARGO_PKG_VERSION"), "up to date");
        return Ok(());
    };
    info!(version = %release.version, "downloading an update");
    let artifact = engine.download(&release, |_, _| {})?;
    // The download made a directory of its own to hold this one file.
    let cleanup = artifact.parent().map(std::path::Path::to_path_buf);
    let installed = match single_instance::acquire(Role::Gui) {
        Ok(_guard) => engine.install(&artifact).map_err(anyhow::Error::from),
        Err(InstanceError::AlreadyRunning { .. }) => {
            info!("the app is open; leaving the update to it");
            Ok(Installed { restart_path: None })
        }
        Err(error) => Err(error.into()),
    };
    if let Some(directory) = cleanup {
        let _ = std::fs::remove_dir_all(directory);
    }
    if let Some(app) = installed?.restart_path {
        info!(version = %release.version, "installed the update");
        finish_update(&app)?;
    }
    Ok(())
}

/// Make sure the swap can happen before anything is downloaded for it.
///
/// It needs to create and rename files beside the app, which a standard
/// account cannot do in `/Applications` and nobody can in the read-only copy
/// macOS runs an app from until it is moved. An earlier swap's leftover blocks
/// it too, when another administrator owns the leftover: that one can be
/// renamed out of the way though not deleted.
fn prepare_folder(app: &std::path::Path) -> anyhow::Result<()> {
    let (Some(folder), Some(name)) = (app.parent(), app.file_name()) else {
        anyhow::bail!("{} is not an installed app", app.display());
    };
    let probe = tempfile::Builder::new()
        .prefix(".11mouse-update-")
        .tempdir_in(folder)
        .with_context(|| format!("cannot update in place: {} is read-only", folder.display()))?;
    for suffix in ["old", "new"] {
        let leftover = folder.join(format!(".{}.{suffix}", name.to_string_lossy()));
        if leftover.exists() && std::fs::remove_dir_all(&leftover).is_err() {
            let mut aside = probe.path().as_os_str().to_owned();
            aside.push(format!(".{suffix}"));
            std::fs::rename(&leftover, aside)?;
        }
    }
    Ok(())
}

/// Keep an open window current: the same check once a day, for as long as the
/// switch is on. An update already staged waits for the restart it needs.
fn check_daily(updater: &Entity<Updater>, cx: &mut App) {
    let updater = updater.downgrade();
    cx.spawn(async move |cx| {
        // The launch had its own check.
        let mut schedule = UpdateSchedule::checked_at(SystemTime::now());
        loop {
            cx.background_executor().timer(update_schedule::TICK).await;
            if !schedule.take_due(SystemTime::now()) {
                continue;
            }
            let checked = updater.update(cx, |updater, cx| {
                let wanted = AppState::try_global(cx)
                    .map(|state| state.read(cx))
                    .is_some_and(|state| state.app_settings().check_for_updates);
                if wanted && !matches!(updater.status(), UpdateStatus::Staged(_)) {
                    updater.check(cx);
                }
            });
            if checked.is_err() {
                return;
            }
        }
    })
    .detach();
}

/// Let the *new* bundle re-register the agent's login item, which restarts the
/// agent on its new executable. Without it launchd keeps the registration the
/// old bundle made until somebody opens the app.
fn finish_update(app: &std::path::Path) -> anyhow::Result<()> {
    let executable = app
        .join("Contents/MacOS")
        .join(openlogi_core::brand::GUI_EXECUTABLE);
    let status = std::process::Command::new(&executable)
        .arg(FINISH_UPDATE_FLAG)
        .status()?;
    anyhow::ensure!(status.success(), "{} {status}", executable.display());
    Ok(())
}

/// The embedded minisign public key, trimmed, or `None` when the build did not
/// bake one in.
fn minisign_public_key() -> Option<&'static str> {
    usable_key(MINISIGN_PUBLIC_KEY)
}

/// A baked-in key, trimmed; an absent, empty or whitespace-only value is no
/// key at all.
fn usable_key(raw: Option<&'static str>) -> Option<&'static str> {
    raw.map(str::trim).filter(|key| !key.is_empty())
}

/// Whether this is a fork build: no minisign key was baked in, so the updater
/// fails closed and the build can never install an update. Published
/// 11mouse releases embed the key; a build from source does not and is rebuilt
/// from its branch instead. Settings → Updates words itself by this.
#[must_use]
pub fn is_fork_build() -> bool {
    minisign_public_key().is_none()
}

fn release_arch() -> &'static str {
    // One macOS download holds both architectures.
    if cfg!(target_os = "macos") {
        return "universal";
    }
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        arch => arch,
    }
}

fn release_format() -> &'static str {
    match std::env::consts::OS {
        "macos" => "dmg",
        // Matches the `format` field `xtask release latest-json` emits for the
        // per-arch MSIs, which gpui-updater applies via its staged msiexec flow.
        "windows" => "msi",
        _ => "tar.gz",
    }
}

/// Publish the shared updater as a global and, when the user has opted in, run
/// exactly one check on launch. Call once from the GPUI `run` closure.
pub fn install(cx: &mut App, settings: &AppSettings) {
    let updater = new_entity(cx);

    // Watch for a check surfacing a newer version; when the user has opted into
    // automatic install, download and stage it (applied on next restart, never
    // mid-session). Reads the setting live so toggling it at runtime — or a
    // later manual check — is honoured. Installed unconditionally; it's inert
    // until both the flag is on and a check resolves to `Available`.
    let auto_install = cx.observe(&updater, |updater, cx| {
        let opted_in = AppState::try_global(cx)
            .map(|state| state.read(cx))
            .is_some_and(|s| s.app_settings().auto_install_updates);
        if opted_in && matches!(updater.read(cx).status(), UpdateStatus::Available(_)) {
            updater.update(cx, Updater::download_and_install);
        }
    });
    cx.set_global(AutoInstaller(auto_install));

    if settings.check_for_updates {
        updater.update(cx, Updater::check);
    }
    check_daily(&updater, cx);
    cx.set_global(SharedUpdater(updater));
}

/// The shared updater entity, if [`install`] has run.
pub fn shared(cx: &App) -> Option<Entity<Updater>> {
    cx.try_global::<SharedUpdater>().map(|g| g.0.clone())
}

#[cfg(test)]
mod tests {
    use openlogi_core::brand;
    use openlogi_core::config::AppSettings;

    use super::{MANIFEST_URL, prepare_folder, usable_key, wants_unattended};

    /// An install that can never be swapped has to say so before it downloads
    /// a disk image, not after, every day.
    #[test]
    #[cfg(unix)]
    fn a_folder_we_cannot_write_is_refused_and_leftovers_are_cleared() {
        use std::os::unix::fs::PermissionsExt as _;

        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("11mouse.app");
        let leftover = folder.path().join(".11mouse.app.old");
        std::fs::create_dir_all(leftover.join("Contents")).unwrap();
        prepare_folder(&app).unwrap();
        assert!(!leftover.exists());
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);

        let mode = |mode| std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(folder.path(), mode(0o555)).unwrap();
        let refused = prepare_folder(&app);
        std::fs::set_permissions(folder.path(), mode(0o755)).unwrap();
        assert!(refused.unwrap_err().to_string().contains("read-only"));
    }

    /// 11mouse must never install an OpenLogi release over itself, so the feed
    /// a plain build reads is ours and nothing else.
    #[test]
    fn the_default_feed_is_our_own_releases() {
        assert!(MANIFEST_URL.starts_with(brand::REPO_URL), "{MANIFEST_URL}");
        assert!(!MANIFEST_URL.contains("openlogi.org"));
    }

    #[test]
    fn unattended_updates_need_both_switches() {
        let settings = |check_for_updates, auto_install_updates| AppSettings {
            check_for_updates,
            auto_install_updates,
            ..AppSettings::default()
        };
        assert!(!wants_unattended(&AppSettings::default()));
        assert!(!wants_unattended(&settings(true, false)));
        assert!(!wants_unattended(&settings(false, true)));
        assert!(wants_unattended(&settings(true, true)));
    }

    /// Only a real key makes an upstream build; every shape of "no key" is a
    /// fork build, including a release variable set to whitespace.
    #[test]
    fn only_a_non_blank_key_counts_as_embedded() {
        assert_eq!(usable_key(None), None);
        assert_eq!(usable_key(Some("")), None);
        assert_eq!(usable_key(Some("  \n")), None);
        assert_eq!(usable_key(Some(" RWQkey \n")), Some("RWQkey"));
    }
}
