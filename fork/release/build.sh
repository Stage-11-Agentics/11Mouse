#!/usr/bin/env bash
# The half of a release that runs on the build host, inside the exported tree.
# release.sh starts it and sets every variable; see README.md.
set -euo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
# The oldest macOS we promise, for the C and Rust halves alike.
export MACOSX_DEPLOYMENT_TARGET=13.0
export RUSTUP_TOOLCHAIN="${RUST_VERSION:-1.98}"
dmg_name=11mouse-macos-universal.dmg
dist=target/dist
app=target/release/bundle/osx/11mouse.app
timings=target/timings.txt
die() { echo "build: $*" >&2; exit 1; }

echo $$ >../lock/build.pid
mkdir -p target
: >"$timings"
step_name="" step_start=$SECONDS
step() {
  [[ -z "$step_name" ]] || printf '%s=%ss\n' "$step_name" "$((SECONDS - step_start))" >>"$timings"
  step_name="$1" step_start=$SECONDS
  [[ -z "$1" ]] || printf '\n[%s] %s\n' "$(date '+%H:%M:%S')" "$1"
}

secrets="$(mktemp -d "${TMPDIR:-/tmp}/11mouse-keys.XXXXXX")"
chmod 700 "$secrets"
cleanup() {
  /bin/rm -rf "$secrets"
  [[ -z "${SIGN_KEYCHAIN_HELPER:-}" ]] || "$SIGN_KEYCHAIN_HELPER" lock $$ >/dev/null 2>&1 \
    || echo "build: could not lock the signing keychain" >&2
}
trap cleanup EXIT
unlock() {
  [[ -z "${SIGN_KEYCHAIN_HELPER:-}" ]] || "$SIGN_KEYCHAIN_HELPER" request-unlock 1800 $$ >/dev/null \
    || die "could not unlock the signing keychain"
}
keychain=()
[[ -z "${SIGN_KEYCHAIN:-}" ]] || keychain=(--keychain "$SIGN_KEYCHAIN")

# The update key. A release signs with the one every install trusts; a
# rehearsal makes its own and keeps it, so two rehearsals form a pair.
if [[ -n "${REHEARSAL_FEED:-}" ]]; then
  key="$HOME/scratch/11mouse-release/rehearsal/update.key"
  [[ -f "$key" ]] || minisign -G -W -p "${key%.key}.pub" -s "$key" >/dev/null
  public_key="${key%.key}.pub"
  base_url="$REHEARSAL_FEED"
  OPENLOGI_UPDATE_MANIFEST_URL="$REHEARSAL_FEED/latest.json"
  export OPENLOGI_UPDATE_MANIFEST_URL
else
  public_key=fork/release/11mouse.pub
  base_url=https://github.com/Stage-11-Agentics/11Mouse/releases/download
  unset OPENLOGI_UPDATE_MANIFEST_URL
fi
OPENLOGI_UPDATE_MINISIGN_PUBLIC_KEY="$(tail -1 "$public_key")"
export OPENLOGI_UPDATE_MINISIGN_PUBLIC_KEY

notarize() {
  local file="$1" answer id
  answer="$(xcrun notarytool submit "$file" --keychain-profile "$NOTARY_PROFILE" \
    ${keychain[@]+"${keychain[@]}"} --wait --output-format json)" || true
  id="$(printf '%s' "$answer" | /usr/bin/plutil -extract id raw -o - - 2>/dev/null || true)"
  if [[ "$(printf '%s' "$answer" | /usr/bin/plutil -extract status raw -o - - 2>/dev/null)" != Accepted ]]; then
    [[ -z "$id" ]] || xcrun notarytool log "$id" --keychain-profile "$NOTARY_PROFILE" ${keychain[@]+"${keychain[@]}"} || true
    die "Apple did not accept $(basename "$file"): $answer"
  fi
  echo "accepted: $(basename "$file")"
}

# An app that trusts the wrong key or reads the wrong feed can never be
# updated again, so this looks at the app itself, here and in the disk image.
feed_url="${OPENLOGI_UPDATE_MANIFEST_URL:-https://github.com/Stage-11-Agentics/11Mouse/releases/latest/download/latest.json}"
check_updates() {
  local bundle="$1" binary="$1/Contents/MacOS/openlogi-desktop" got slice
  got="$(/usr/bin/plutil -extract CFBundleShortVersionString raw "$bundle/Contents/Info.plist")"
  [[ "$got" == "$VERSION" ]] || die "$bundle says version $got, not $VERSION"
  for slice in arm64 x86_64; do
    lipo "$binary" -thin "$slice" -output "$secrets/slice"
    grep -qaF "$OPENLOGI_UPDATE_MINISIGN_PUBLIC_KEY" "$secrets/slice" || die "$bundle ($slice) does not carry the update key"
    grep -qaF "$feed_url" "$secrets/slice" || die "$bundle ($slice) does not read $feed_url"
  done
  if grep -rqaF updates.openlogi.org "$bundle"; then die "$bundle names upstream's update feed"; fi
  if [[ -z "${REHEARSAL_FEED:-}" ]] && grep -qaF http://127.0.0.1 "$binary"; then die "$bundle reads a rehearsal feed"; fi
}

step compile
cargo run --locked -p xtask -- macos package --target universal --skip-dmg

step sign
unlock
OPENLOGI_SIGN_IDENTITY="$SIGN_IDENTITY" cargo run --locked -q -p xtask -- macos sign

step check
for binary in "$app"/Contents/MacOS/{openlogi-desktop,openlogi} \
  "$app/Contents/Library/LoginItems/11mouse Agent.app/Contents/MacOS/openlogi-agent" \
  "$app/Contents/Library/LoginItems/11mouse Overlay.app/Contents/MacOS/openlogi-overlay"; do
  lipo "$binary" -verify_arch arm64 x86_64 || die "$binary holds only $(lipo -archs "$binary")"
  # Newer than promised here means an older Mac refuses to open it.
  vtool -show-build "$binary" | awk '/minos/ { if ($2 + 0 > 13) exit 1 }' || die "$binary needs a newer macOS than 13"
done
check_updates "$app"

step notarize-app
ditto -c -k --keepParent "$app" target/notarize.zip
notarize target/notarize.zip
xcrun stapler staple -q "$app"

step dmg
/bin/rm -rf "$dist"; mkdir -p "$dist"
unlock
OPENLOGI_SIGN_IDENTITY="$SIGN_IDENTITY" cargo run --locked -q -p xtask -- macos dmg --app "$app" --output "$dist/$dmg_name"

step notarize-dmg
notarize "$dist/$dmg_name"
xcrun stapler staple -q "$dist/$dmg_name"
xcrun stapler validate -q "$app"
spctl -a -t exec -vv "$app"
spctl -a -t open --context context:primary-signature -vv "$dist/$dmg_name"

step check-image
mounted="$secrets/image"
mkdir "$mounted"
hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$mounted" "$dist/$dmg_name"
trap 'hdiutil detach -quiet -force "$mounted" || true; cleanup' EXIT
check_updates "$mounted/11mouse.app"
codesign --verify --deep --strict "$mounted/11mouse.app"
hdiutil detach -quiet "$mounted"
trap cleanup EXIT

step feed
if [[ -z "${REHEARSAL_FEED:-}" ]]; then
  unlock
  key="$secrets/minisign.key"
  (umask 077; security find-generic-password -s 11mouse-update-key -a 11mouse -w ${SIGN_KEYCHAIN:+"$SIGN_KEYCHAIN"} | base64 -d >"$key")
fi
minisign -S -s "$key" -m "$dist/$dmg_name" -t "11mouse $VERSION" >/dev/null
minisign -V -q -p "$public_key" -m "$dist/$dmg_name" || die "the signature does not match $public_key"
cargo run --locked -q -p xtask -- release latest-json --dist "$dist" --tag "$TAG" --base-url "$base_url" --output "$dist/latest.json"
(cd "$dist" && shasum -a 256 "$dmg_name" "$dmg_name.minisig" latest.json >SHA256SUMS)
step ""
/bin/cp -f "$timings" "$dist/timings.txt"
cat "$timings"
