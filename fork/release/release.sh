#!/usr/bin/env bash
# Cut an 11mouse release with one command. The guide is README.md beside this.
#
#   fork/release/release.sh 1.0.1                 build, sign, notarize, publish
#   fork/release/release.sh 1.0.1 --no-publish    the same files, kept local
#   fork/release/release.sh 1.0.1 --publish-built publish the files that made,
#                                                 byte for byte, no rebuild
#   fork/release/release.sh 1.0.1 --rehearse URL  a test build that updates from
#                                                 URL, with a throwaway key
#
# Runs on any machine with a checkout and `gh`. The build happens on the Mac
# named in ~/.config/11mouse/release.env, which also names the signing setup;
# nothing about either is written in this repository.
set -euo pipefail
cd "$(dirname "$0")/../.."
die() { echo "release: $*" >&2; exit 1; }
say() { printf '\n[%s] %s\n' "$(date '+%H:%M:%S')" "$*"; }

version="${1:-}"; shift || true
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "usage: release.sh <x.y.z> [--no-publish | --publish-built | --rehearse <base url>]"
publish=1 feed="" build=1
case "${1:-}" in
  "") ;;
  --no-publish) publish=0 ;;
  --publish-built) build=0 ;;
  --rehearse) publish=0; feed="${2:?--rehearse needs the base url the test feed is served from}" ;;
  *) die "unknown option $1" ;;
esac

settings="${ELEVENMOUSE_RELEASE_ENV:-$HOME/.config/11mouse/release.env}"
[[ -f "$settings" ]] || die "no $settings; README.md lists what goes in it"
# shellcheck disable=SC1090
source "$settings"
: "${BUILD_HOST:?set it in $settings}" "${SIGN_IDENTITY:?set it in $settings}" "${NOTARY_PROFILE:?set it in $settings}"

repo=Stage-11-Agentics/11Mouse
branch=stage11-ring
tag="11mouse-v$version"
commit="$(git rev-parse HEAD)"
started=$SECONDS

if [[ -z "$feed" ]]; then
  # What ships is exactly a commit, and its version is written in it.
  [[ -z "$(git status --porcelain --untracked-files=no)" ]] || die "uncommitted changes"
  grep -q "^version = \"$version\"$" Cargo.toml || die "Cargo.toml is not at $version; run fork/release/set-version.sh $version and commit"
fi
if [[ $publish -eq 1 ]]; then
  gh release view "$tag" --repo "$repo" >/dev/null 2>&1 && die "$tag is already published; releases are never replaced"
  published="$(gh api "repos/$repo/commits/$branch" --jq .sha)"
  [[ "$published" == "$commit" ]] || die "HEAD is not what $branch points at on GitHub; push first"
fi

out="${ELEVENMOUSE_DIST:-target/11mouse-dist}/$version${feed:+-rehearsal}"
tree="$(mktemp -d "${TMPDIR:-/tmp}/11mouse-export.XXXXXX")"
trap '/bin/rm -rf "$tree"' EXIT

if [[ $build -eq 0 ]]; then
  [[ -f "$out/commit.txt" ]] || die "nothing built in $out; run --no-publish first"
  # What was tested has to be what the tag points at. Pages, and this script,
  # which only runs here, are not in the app.
  git diff --quiet "$(cat "$out/commit.txt")" "$commit" -- . ':!fork/site' \
    ':!.github/ISSUE_TEMPLATE' ':!.github/README.md' ':!fork/INSTALL.md' \
    ':!fork/release/notes' ':!fork/release/README.md' ':!fork/release/release.sh' \
    || die "the code changed since $out was built; build it again"
  (cd "$out" && shasum -a 256 -c SHA256SUMS)
  minisign -V -q -p fork/release/11mouse.pub -m "$out/11mouse-macos-universal.dmg" \
    || die "$out is not signed with the release key"
else
  /bin/rm -rf "$out"; mkdir -p "$out"
  say "export $version from ${commit:0:12}"
  git archive "$commit" | tar -x -C "$tree"
  [[ -z "$feed" ]] || "$tree/fork/release/set-version.sh" "$version" "$tree"
  # A rehearsal never shares a folder with a release, and one run at a time owns
  # each: two builds in one tree could sign one's app with the other's key.
  work="scratch/11mouse-release/$([[ -n "$feed" ]] && echo rehearsal || echo release)"
  owner="$(whoami) pid $$ since $(date '+%Y-%m-%d %H:%M')"
  # shellcheck disable=SC2029  # expanded here on purpose
  ssh "$BUILD_HOST" "mkdir -p $work/tree && mkdir $work/lock && echo '$owner' >$work/lock/owner" 2>/dev/null \
    || die "another run holds $work/lock on the build host ($(ssh "$BUILD_HOST" "cat $work/lock/owner" 2>/dev/null)); if it is gone, delete that folder"
  # shellcheck disable=SC2029
  # An interrupted run leaves its build going on the host, and the lock with it.
  unlock_tree() {
    /bin/rm -rf "$tree"
    # shellcheck disable=SC2029
    ssh "$BUILD_HOST" "pid=\$(cat $work/lock/build.pid 2>/dev/null); if [ -n \"\$pid\" ] && kill -0 \$pid 2>/dev/null; then echo \"the build is still running there (pid \$pid)\" >&2; else /bin/rm -rf $work/lock; fi"
  }
  trap unlock_tree EXIT
  # By content, not by time: a file that did not change keeps its age on the
  # build host, so cargo rebuilds only what did.
  rsync -rlpc --delete --exclude /target --exclude /crates/openlogi-desktop/assets \
    "$tree/" "$BUILD_HOST:$work/tree/"

  say "build, sign and notarize on the build host"
  quoted="$(printf '%q ' env VERSION="$version" TAG="$tag" COMMIT="$commit" REHEARSAL_FEED="$feed" \
    SIGN_IDENTITY="$SIGN_IDENTITY" NOTARY_PROFILE="$NOTARY_PROFILE" \
    SIGN_KEYCHAIN="${SIGN_KEYCHAIN:-}" SIGN_KEYCHAIN_HELPER="${SIGN_KEYCHAIN_HELPER:-}" \
    bash fork/release/build.sh)"
  # shellcheck disable=SC2029
  ssh "$BUILD_HOST" "cd $work/tree && $quoted"

  say "fetch the files"
  rsync -a "$BUILD_HOST:$work/tree/target/dist/" "$out/"
  (cd "$out" && shasum -a 256 -c SHA256SUMS)
  echo "$commit" >"$out/commit.txt"
fi

if [[ $publish -eq 1 ]]; then
  say "publish $tag"
  notes="fork/release/notes/$version.md"
  [[ -f "$notes" ]] || die "write what changed in $notes first; the files are ready in $out"
  gh release create "$tag" --repo "$repo" --target "$commit" --latest \
    --title "11mouse $version" --notes-file "$notes" \
    "$out/11mouse-macos-universal.dmg" "$out/11mouse-macos-universal.dmg.minisig" \
    "$out/latest.json" "$out/SHA256SUMS"
  say "check the public feed and download"
  for _ in 1 2 3 4 5 6; do
    curl -fsSL "https://github.com/$repo/releases/latest/download/latest.json" -o "$tree/latest.json" \
      && cmp -s "$tree/latest.json" "$out/latest.json" && live=1 && break
    sleep 5
  done
  [[ "${live:-}" == 1 ]] || die "the public feed does not serve this release yet"
  curl -fsSL "https://github.com/$repo/releases/latest/download/11mouse-macos-universal.dmg" -o "$tree/public.dmg"
  cmp "$tree/public.dmg" "$out/11mouse-macos-universal.dmg" || die "the public download differs from the build"
  echo "live: https://github.com/$repo/releases/tag/$tag"
fi

total=$((SECONDS - started))
kind=published
[[ $publish -eq 1 ]] || kind=local
[[ -z "$feed" ]] || kind=rehearsal
printf '%s\t%s\t%s\t%ss\t%s\n' "$(date '+%Y-%m-%d %H:%M %Z')" "$version" \
  "$kind" \
  "$total" "$(tr '\n' ' ' <"$out/timings.txt")" >>"$(dirname "$settings")/release-times.tsv"
say "done in ${total}s: $out"
