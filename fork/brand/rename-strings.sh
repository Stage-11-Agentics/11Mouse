#!/usr/bin/env bash
# Say "11mouse" wherever a locale catalog says "OpenLogi". Run it after taking
# upstream's catalogs in a rebase; running it twice changes nothing. Comments
# and keys keep upstream's spelling, so the diff stays in the values.
set -euo pipefail
cd "$(dirname "$0")/../../crates/openlogi-ui/locales"
/usr/bin/sed -i '' -e '/^#/!s/OpenLogi/11mouse/g' ./*.toml
