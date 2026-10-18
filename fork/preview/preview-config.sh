#!/bin/bash
# preview-config.sh <out dir>: copy the live OpenLogi config dir into <out dir>/{dark,light}/openlogi
# so a preview GUI can run with XDG_CONFIG_HOME pointing at a copy and never rewrite the real file.
# Each copy forces one appearance and drops the theme slots so the fork's default theme shows.
# The agent's socket also lives in the config dir, so each copy gets a symlink to the real one:
# the preview GUI then talks to the running agent instead of trying to spawn one.
set -euo pipefail
OUT="$1"; SRC="$HOME/.config/openlogi"
for mode in dark light; do
  D="$OUT/$mode/openlogi"
  /bin/rm -rf "$D"; mkdir -p "$D"
  rsync -a --exclude 'agent.sock' --exclude '*.lock' --exclude 'config.toml.bak*' --exclude 'config.toml.backup*' "$SRC/" "$D/"
  ln -s "$SRC/agent.sock" "$D/agent.sock"
  python3 -I - "$D/config.toml" "$mode" <<'PY'
import re, sys, tomllib
path, mode = sys.argv[1], sys.argv[2]
text = open(path).read()
text = re.sub(r'^appearance = ".*"$', f'appearance = "{mode}"', text, flags=re.M)
text = re.sub(r'^theme_(dark|light) = ".*"\n', '', text, flags=re.M)
if not re.search(r'^appearance = ', text, flags=re.M):
    text = text.replace('[app_settings]\n', f'[app_settings]\nappearance = "{mode}"\n', 1)
open(path, 'w').write(text)
cfg = tomllib.load(open(path, 'rb'))
assert cfg['app_settings']['appearance'] == mode, cfg['app_settings']
assert 'theme_dark' not in cfg['app_settings'] and 'theme_light' not in cfg['app_settings']
print(f"{mode}: ok ({path})")
PY
done
