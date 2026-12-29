use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use clap::Parser;
use openlogi_core::brand::APP_NAME;
use xshell::{Shell, cmd};

use strum::VariantArray as _;

use super::bundle::identity::{self, Channel, Component};
use crate::support::fs::{absolutize, ensure_command, ensure_dir, repo_root};

/// The disk image's window layout, in `dmgbuild`'s own format.
const DMG_SETTINGS: &str = "fork/brand/dmg-settings.py";
/// The picture behind the icons, painted for that layout.
const DMG_BACKGROUND: &str = "fork/brand/dmg-background.tiff";
/// The pinned tool `uvx` runs, so a release never picks up a new one unseen.
const DMGBUILD: &str = "dmgbuild==1.6.5";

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
    ensure_command("uvx")?;

    println!("==> dmg");
    if output.exists() {
        fs_err::remove_file(&output)
            .with_context(|| format!("could not remove {}", output.display()))?;
    }

    // `dmgbuild` writes the window layout itself. `create-dmg` asks Finder to,
    // which needs a logged-in desktop and draws a window on it; releases are
    // built over ssh. The layout is `DMG_SETTINGS`.
    let settings = root.join(DMG_SETTINGS);
    let app_define = format!("app={}", app.display());
    let background_define = format!("background={}", root.join(DMG_BACKGROUND).display());
    cmd!(
        sh,
        "uvx --from {DMGBUILD} dmgbuild -s {settings} -D {app_define} -D {background_define} {APP_NAME} {output}"
    )
    .run()?;

    if let Some(identity) = &args.sign_identity {
        sign_dmg(identity, &output)?;
    }

    println!();
    println!("done → {}", output.display());
    Ok(())
}

fn sign_dmg(identity: &str, dmg: &Path) -> Result<()> {
    let sh = Shell::new()?;
    println!("==> codesign dmg ({identity})");
    cmd!(sh, "codesign --force --timestamp --sign {identity} {dmg}").run()?;
    cmd!(sh, "codesign --verify --verbose=2 {dmg}").run()?;
    Ok(())
}
