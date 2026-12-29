use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use clap::Parser;
use openlogi_core::brand::APP_NAME;
use xshell::{Shell, cmd};

use strum::VariantArray as _;

use super::bundle::identity::{self, Channel, Component};
use crate::support::fs::{absolutize, ensure_command, ensure_dir, repo_root};

/// The script that writes the disk image's window layout.
const DMG_LAYOUT: &str = "fork/brand/dmg-layout.py";
/// The picture behind the icons, painted for that layout.
const DMG_BACKGROUND: &str = "fork/brand/dmg-background.tiff";
/// Its name on the volume, where the dot hides it.
const BACKGROUND_FILE: &str = ".background.tiff";
/// The libraries the layout script needs, pinned so a release never picks up a
/// new one unseen.
const LAYOUT_LIBRARIES: [&str; 2] = ["ds_store==1.3.4", "mac_alias==2.2.4"];
/// Free space on the writable image, for the layout file; the published image
/// is compressed, so it costs nothing there.
const SPARE_MB: u64 = 20;

#[derive(Parser)]
pub(crate) struct Args {
    /// App bundle to package.
    #[arg(long, default_value = "target/release/bundle/osx/11mouse.app")]
    pub(crate) app: PathBuf,
    /// Output DMG path.
    #[arg(long, default_value = "target/release/11mouse.dmg")]
    pub(crate) output: PathBuf,
    /// Developer ID identity used to sign the DMG, and the app when packaging.
    #[arg(long, env = super::bundle::SIGN_IDENTITY_ENV)]
    pub(crate) sign_identity: Option<String>,
}

pub(crate) fn run(args: &Args) -> Result<()> {
    let root = repo_root()?;
    let sh = Shell::new()?;
    let _repo = sh.push_dir(&root);
    let app = absolutize(&root, &args.app);
    let output = absolutize(&root, &args.output);
    ensure_dir(&app)?;
    // Signing makes this DMG a distribution artifact, so the bundle inside it
    // must wear the shipped identity no matter which command built it. A dev
    // bundle that reached users would void their permission grants and move
    // them to a different config directory.
    if args.sign_identity.is_some() {
        identity::verify(&app, Channel::Production, Component::VARIANTS)
            .context("a signed DMG must contain a production-identity app bundle")?;
    }
    ensure_command("uv")?;

    println!("==> dmg");
    if output.exists() {
        fs_err::remove_file(&output)
            .with_context(|| format!("could not remove {}", output.display()))?;
    }

    make_image(&sh, &root, &app, &output)?;

    if let Some(identity) = &args.sign_identity {
        sign_dmg(identity, &output)?;
    }

    println!();
    println!("done → {}", output.display());
    Ok(())
}

/// Make the compressed image: a writable one first, for the layout to be
/// written on, then its read-only copy.
///
/// Tools such as `create-dmg` ask Finder for the layout, which needs a
/// logged-in desktop and draws a window on it; releases are built over ssh.
fn make_image(sh: &Shell, root: &Path, app: &Path, output: &Path) -> Result<()> {
    let work = tempfile::tempdir().context("could not create a folder for the disk image")?;
    let contents = work.path().join("contents");
    let app_name = app.file_name().context("the app bundle has no name")?;
    let staged = contents.join(app_name);
    fs_err::create_dir(&contents)?;
    cmd!(sh, "/usr/bin/ditto {app} {staged}").run()?;
    fs_err::copy(root.join(DMG_BACKGROUND), contents.join(BACKGROUND_FILE))?;
    fs_err::os::unix::fs::symlink("/Applications", contents.join("Applications"))?;

    let writable = work.path().join("writable.dmg");
    let used = cmd!(sh, "/usr/bin/du -sm {contents}").read()?;
    let used: u64 = used
        .split_whitespace()
        .next()
        .and_then(|size| size.parse().ok())
        .with_context(|| format!("could not read a size from {used:?}"))?;
    let size = format!("{}m", used + SPARE_MB);
    cmd!(
        sh,
        "/usr/bin/hdiutil create -quiet -fs HFS+ -format UDRW -volname {APP_NAME} -size {size} -srcfolder {contents} {writable}"
    )
    .run()?;

    // The layout names the picture by its path on the volume, so the volume has
    // to sit where it will on a user's Mac.
    let volume = Path::new("/Volumes").join(APP_NAME);
    if volume.exists() {
        bail!("{} is in use; eject it first", volume.display());
    }
    cmd!(
        sh,
        "/usr/bin/hdiutil attach -quiet -nobrowse -noautoopen {writable}"
    )
    .run()?;
    let layout = root.join(DMG_LAYOUT);
    let [ds_store, mac_alias] = LAYOUT_LIBRARIES;
    let laid_out = cmd!(
        sh,
        "uv run --no-project --with {ds_store} --with {mac_alias} python {layout} {volume} {BACKGROUND_FILE}"
    )
    .run();
    // Ejected either way, or the next run finds the name taken.
    cmd!(sh, "/usr/bin/hdiutil detach -quiet {volume}").run()?;
    laid_out?;

    // ULMO (LZMA) is smaller than the default and mounts on macOS 10.15+, well
    // under the bundle's floor.
    cmd!(
        sh,
        "/usr/bin/hdiutil convert -quiet {writable} -format ULMO -o {output}"
    )
    .run()?;
    Ok(())
}

fn sign_dmg(identity: &str, dmg: &Path) -> Result<()> {
    let sh = Shell::new()?;
    println!("==> codesign dmg ({identity})");
    cmd!(sh, "codesign --force --timestamp --sign {identity} {dmg}").run()?;
    cmd!(sh, "codesign --verify --verbose=2 {dmg}").run()?;
    Ok(())
}
