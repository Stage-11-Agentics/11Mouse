#!/usr/bin/env bash
# Write one version into every manifest of the workspace and Cargo.lock.
#   fork/release/set-version.sh 1.0.1 [tree]
set -euo pipefail
new="${1:?usage: set-version.sh <x.y.z> [tree]}"
[[ "$new" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "not a version: $new" >&2; exit 2; }
cd "${2:-$(dirname "$0")/../..}"
old="$(/usr/bin/sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)"
[[ -n "$old" ]] || { echo "no workspace version in Cargo.toml" >&2; exit 1; }
[[ "$old" != "$new" ]] || { echo "already $new"; exit 0; }
OLD="$old" NEW="$new" /usr/bin/perl -pi -e '
  s/^(version = |(?:hidpp|openlogi).*\bversion = )"\Q$ENV{OLD}\E"/$1"$ENV{NEW}"/' \
  Cargo.toml crates/*/Cargo.toml xtask/Cargo.toml
# The lock names our crates too; a dependency on the same number is not ours.
OLD="$old" NEW="$new" /usr/bin/perl -0pi -e '
  s/(name = "(?:openlogi[^"]*|xtask)"\nversion = )"\Q$ENV{OLD}\E"/$1"$ENV{NEW}"/g' Cargo.lock
echo "$old -> $new"
