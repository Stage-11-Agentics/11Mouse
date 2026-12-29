# Cutting an 11mouse release

```sh
fork/release/set-version.sh 1.0.1        # then write notes/1.0.1.md, commit, push
fork/release/release.sh 1.0.1            # build, sign, notarize, publish, check
```

The second command is the release. It refuses a dirty tree, a commit that is not
the head of `stage11-ring` on GitHub, a version the manifests do not carry, and a
tag that already exists. `--no-publish` stops with the files in
`target/11mouse-dist/<version>/`, and `--publish-built` then publishes those same
files without rebuilding, as long as nothing but the site changed since (it needs
`minisign` on your own machine too). Each run adds a line with its time, step by
step, to `release-times.tsv` beside the settings file.

## How an installed app updates

OpenLogi's own updater, pointed at our feed:

- **Feed.** Each GitHub release carries `latest.json`. The app reads
  `releases/latest/download/latest.json`, so publishing a release is what offers
  it to everyone. The address is `UPDATE_MANIFEST_URL` in
  `crates/openlogi-core/src/brand.rs`.
- **Trust.** The app installs a disk image only if its SHA-256 matches the feed
  and its minisign signature matches `11mouse.pub`, which is built in. Upstream's
  feed and key appear nowhere in the app.
- **When.** Once per launch of the settings app, and once a day from the agent,
  which starts the app with `--update` and no window
  (`crates/openlogi-agent/src/update_check.rs`,
  `crates/openlogi-desktop/src/platform/updater.rs`).
- **Permissions.** macOS ties them to the signer and the bundle identifiers.
  Change either and every user has to grant both again.

Never change, once released: the bundle identifiers and service label in
`brand.rs`, the signing team, and the update key. Someone holding an old version
has no other way to a new one.

## Versions and tags

11mouse counts its own versions from 1.0.0, and its tags are
`11mouse-v<version>`. Upstream's `v*` tags can sit in the same repository without
colliding. The upstream version we build on is `UPSTREAM_VERSION` in `brand.rs`.

## Set up a machine to release from

`~/.config/11mouse/release.env`, readable only by you:

| Name | Meaning |
|---|---|
| `BUILD_HOST` | ssh name of the Mac that builds and signs |
| `SIGN_IDENTITY` | the Developer ID Application identity |
| `NOTARY_PROFILE` | the `notarytool` keychain profile |
| `SIGN_KEYCHAIN` | keychain on the build host that holds all three secrets (optional) |
| `SIGN_KEYCHAIN_HELPER` | program that unlocks and locks it (optional) |

The build host needs Xcode 26 with the Metal Toolchain, Rust with both Apple
targets, `uv` and `minisign`. The update
key is a keychain item, service `11mouse-update-key`, account `11mouse`: the
passwordless minisign secret key file, base64 encoded.

## Rehearse an update

```sh
fork/release/release.sh 1.0.0 --rehearse http://127.0.0.1:18811
fork/release/release.sh 1.0.1 --rehearse http://127.0.0.1:18811
```

These are signed and notarized like a release, but trust a throwaway key and read
the address you name, so they can never update from, or be mistaken for, the
public feed. On a spare Mac or a virtual machine:

1. Install 1.0.0 from its disk image. Grant both permissions.
2. Serve `latest.json` at the root of that address, and the 1.0.1 disk image with
   its `.minisig` under `11mouse-v1.0.1/`.
3. Run `/Applications/11mouse.app/Contents/MacOS/openlogi-desktop --update`, or
   wait: the agent does it five minutes after it starts.
4. The menu bar shows 1.0.1, and
   `~/.local/state/11mouse/agent.<date>.log` shows both permissions still granted.
