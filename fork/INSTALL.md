# Install and configure 11mouse

11mouse runs on macOS 13 or later, on Apple silicon and Intel Macs. Download it,
or [build it from source](#build-from-source). The README covers what 11mouse
does and why; this page covers installing it and setting up each feature.

## Install

1. Download
   [11mouse-macos-universal.dmg](https://github.com/Stage-11-Agentics/11Mouse/releases/latest/download/11mouse-macos-universal.dmg)
   and open it.
2. Drag 11mouse to Applications, then open it from there. The first time, macOS
   says it was downloaded from the internet: choose Open.
3. Turn on **11mouse Agent** under **Accessibility** in System Settings, Privacy &
   Security. The window shows the switch and has a button that opens the page.
   The agent is the part that runs in the background: it sees mouse buttons, runs
   your actions and talks to your Logitech device.
   On macOS 26 that is the only permission it needs. If your Mac wants **Input
   Monitoring** too, the window asks for it next; until it is on, every device
   shows as offline. The agent restarts itself when it has to.
4. Say whether 11mouse may [keep itself up to date](#updates).

11mouse then starts at login and sits in the menu bar. Quit Logi Options+ if you
have it: only one app can drive the mouse at a time.

### Updates

If you said yes, 11mouse looks for a new version once a day, checks its
signature, installs it and restarts its agent. You do nothing, and its
permissions stay granted. If the settings window is open, it downloads the
update there and waits for you to restart it.

Change your answer, or check by hand, in Settings, Updates. Updates come only
from this repository's
[releases](https://github.com/Stage-11-Agentics/11Mouse/releases), signed with
Stage 11's key ([`fork/release/11mouse.pub`](/fork/release/11mouse.pub)).

### Coming from OpenLogi

11mouse is a separate app with its own name, settings folder and permissions. It
never changes an OpenLogi you have installed.

- The first time it opens, it copies OpenLogi's settings and ring images from
  `~/.config/openlogi`. After that the two are independent.
- Run one at a time. Both would act on every click, so quit OpenLogi from its
  menu bar icon and turn it off in System Settings, General, Login Items.
- Settings written by an OpenLogi newer than the one 11mouse is built on (0.8.7)
  may not be readable. 11mouse then starts with its defaults.

### Uninstall

Choose Quit from the menu bar icon and drag 11mouse to the Trash. Settings, logs
and downloaded device images stay in `~/.config/11mouse`,
`~/.local/state/11mouse` and `~/.local/share/11mouse`; delete those too if you
want nothing left.

## Build from source

The additions are built and run on macOS. They are not tested on Linux or
Windows, and two of them are macOS only: the rose ring and the rocker.

The toolchain is upstream's: see [docs/DEVELOPMENT.md](/docs/DEVELOPMENT.md). On
macOS that means full Xcode 26 with the Metal Toolchain, and
[uv](https://docs.astral.sh/uv/) to make a disk image.

### Try it as a dev app

```sh
cargo run -p openlogi-desktop
```

This builds and starts the agent and overlay too, under dev bundle identifiers
and the `11mouse-dev` profile (config in `~/.config/11mouse-dev`). An installed
11mouse is left alone. A dev build draws its labels in JetBrains Mono only if you
have it installed (`brew install --cask font-jetbrains-mono`); the packaged app
carries the font.

No Logitech device attached? Serve a scripted inventory instead of the real
agent:

```sh
cargo run -p openlogi-agent --bin openlogi-agent-mock
OPENLOGI_DEV_AGENT=0 cargo run -p openlogi-desktop    # in a second terminal
```

### Package a signed DMG

```sh
OPENLOGI_SIGN_IDENTITY="Developer ID Application: <name> (<team id>)" \
  cargo run -p xtask -- macos package
```

macOS ties the two permissions to the signer. An app signed by you is a new app
to it: grant both again if you replace a downloaded 11mouse.

A build of your own carries no update key. Its Updates page says so, and it never
installs a release over itself. To update, pull the branch and rebuild. Our own
releases are cut with [`fork/release`](/fork/release/README.md).

### What ships together

The agent, the overlay and the settings app (`openlogi-desktop`) always come from
the same build:

- **The config.** Every config table rejects keys it does not know, so an
  OpenLogi agent or settings app refuses a config that uses any of 11mouse's keys.
- **The wire.** The agent and the overlay exchange types 11mouse extends
  ([Wire compatibility](#wire-compatibility)).

## Configure

The config is `~/.config/11mouse/config.toml` on macOS and Linux (dev builds:
`~/.config/11mouse-dev`). 11mouse adds keys to upstream's schema and leaves
`schema_version` alone.

- **Device keys.** Bindings sit under `[devices."<key>"]`. Open the settings
  app once with the device connected: it writes an entry per device, with the
  device's name beside its key.
- **Reloading.** The settings app tells the agent when it saves. After editing
  the file by hand, restart the agent:
  `launchctl kickstart -k gui/$(id -u)/com.stage11.11mouse.agent.service`
- **What the ring was used for.** The agent logs to
  `~/.local/state/11mouse/agent.<date>.log`. Each `Actions Ring ended: ran a
  slot` line carries `app`, `slot`, `row` (near or far) and, on the rose, `line`,
  how far the pointer was from the press point. It stays on your machine.
- **Who last changed a slot.** `~/.config/11mouse/ring-history.toml` keeps, for
  each ring slot, its value, when it last changed and who changed it:
  `settings` for the settings app, `file` for an edit made straight to
  `config.toml`, which is how an agent does it. 11mouse writes it; read it
  before you move a slot a person set by hand. It stays on your machine.

### Open the ring

Bind any button to `ShowActionsRing`. Out of the box only the MX Master 4's
haptic panel is.

```toml
[devices."<key>".bindings]
GestureButton = "ShowActionsRing"
```

Hold the button, move onto a slot and let go: that slot runs.

### One ring for every device

A top-level `[action_ring]` table stands in for every device's own ring. Every
device opens it, and every ring edit in the settings app writes to it. Without
the table, rings stay per device, as upstream. Triggers stay per device either
way.

```toml
[action_ring]

[action_ring.default.slots.Top]
action = "MissionControl"

[action_ring.default.slots.Right]
action = "NextTab"

[action_ring.default.slots.TopLeft]
label = "New agent"
icon = "Terminal"
action = { RunShellCommand = "open -a Terminal" }
```

The eight slots are `Top`, `TopRight`, `Right`, `BottomRight`, `Bottom`,
`BottomLeft`, `Left` and `TopLeft`. A layout for one app goes under
`[action_ring.per_app."<bundle id>".slots.<Slot>]` and replaces the default
layout whole, so give it every slot you want there.

### The ring's shape

The ring opens as the rose. To use the keypad instead, open the device's
Actions Ring page in the settings app and set Shape, under General, or:

```toml
[action_ring]
style = "keypad"
```

The keypad opens on a tap and waits for a click; the rose needs the button
held. Both keep the same slots in the same directions, so nothing else in the
config changes.

Coming from an earlier build of this fork: a ring with no `style` used to be
the keypad and now opens as the rose. Set `"keypad"` to keep the old shape.

| Key | Default | Meaning |
|---|---|---|
| `style` | `"rose"` | `"rose"` or `"keypad"`. The keypad ignores the keys below. |
| `lean` | `16` | Points of travel from the press point that arm a slot. Held to 6 through 30. |
| `break_at` | `340` | Points from the press point where the line breaks and nothing is armed. `0` never breaks. Any other value is held to at least 80. |
| `far_at` | `86` | Points from the press point where a far slot takes over from its slot. Held to at least 40. Experimental, see [Advanced: far slots](#advanced-far-slots-experimental). |

The same keys work in a device's own ring, `[devices."<key>".action_ring]`,
when there is no shared one. The settings app leaves a key at its default out
of the file when it saves, so a missing key means the default. macOS only:
Linux and Windows draw the keypad whatever `style` says, and the settings app
shows no Shape control there.

How the rose behaves:

- The line's direction picks the slot, in eight 45° sectors. An armed slot
  lets go 3 pt inside `lean`, back in the hub.
- Letting go runs the armed slot. Letting go with nothing armed closes the
  ring: in the hub, over an empty sector, or with the line broken. A tap opens
  nothing.
- A broken line mends 12 pt back inside `break_at`.
- A ring opened by something other than a held press (a gesture, say) stays
  open for a click.

### The rocker (macOS)

Opens the ring with the two buttons every mouse has:

1. Hold the right button. Keep the pointer still: moving more than 6 pt here
   starts an ordinary right drag.
2. Press the left button as well. The ring opens. You can let the left button
   go.
3. With the right button still down, move toward a slot.
4. Release the right button. The slot runs.

To close the ring without running anything: on the rose, come back to the middle
and let go; on the keypad, click the centre.

```toml
[devices."<key>".bindings]
RockerRightLeft = "ShowActionsRing"

# off in one app
[devices."<key>".per_app_bindings."com.example.Game"]
RockerRightLeft = "None"
```

- It is config only: the settings app has no control for it.
- It works for a device connected directly, by Bluetooth or cable. Behind a
  Bolt or Unifying receiver macOS reports the receiver as the clicking device,
  so the rocker is not matched.
- While it is bound for a device, that device's right press is held back
  until it is clear no rocker is starting. A plain right click arrives on
  release; a right drag starts once the pointer has moved 6 pt. Left clicks
  are never delayed.
- Two mice of the same model share one identity here; the first one wins.

### Double click

A button can run a second action when you click it twice; the settings app calls
it a double press. It works on Back, Forward, the DPI button, the gesture button
and the MX Master 4's thumb panel. In the settings app: Buttons, select a button
in the Default profile, "Use double press". Or in the config, in place of the
button's single action:

```toml
[devices."<key>".bindings.Back]
single = "Undo"
double = "Redo"
```

A second press within 200 ms of the first release runs `double`, on the way
down. A lone press runs `single` once the 200 ms have passed, so it lands that
much later than an ordinary binding would. A fast triple press is a double,
then a single.

### Custom slot images

Give a ring slot a custom label, then put images named after the label in the
`ring-icons` folder of the config directory (`~/.config/11mouse` on macOS and
Linux; dev builds use `~/.config/11mouse-dev`):

| File | Drawn on | Ink |
|---|---|---|
| `<label>.svg` or `<label>.png` | dark cells | light |
| `<label>.light.svg` or `<label>.light.png` | light cells: the light sheet, or a pressed cell on the dark one | dark |

Without a `.light` file, the slot shows its stock glyph on light cells. Labels
that could escape the folder are ignored. The overlay draws these images; the
ring editor in the settings app shows the slot's stock glyph.

[`fork/ring-icons/`](/fork/ring-icons/) holds sample images and the macOS Swift
scripts that draw them. `draw_glyphs.swift` draws the glyph set:

```sh
swiftc -O fork/ring-icons/draw_glyphs.swift -o draw
./draw <out dir>          # light ink, for dark cells
./draw <out dir> light    # dark ink (#111214), for light cells
```

`raster_svg.swift` rasterizes an SVG to a 128 px PNG.

### Advanced: far slots (experimental)

A slot on a rose ring may hold one `far` table of the same shape. Past
`far_at` the line arms the far slot instead, and lets go 14 pt back inside.
A direction with no far slot runs its slot at any distance. The keypad ignores
far slots, and a `far` inside a `far` is rejected.

```toml
[action_ring.default.slots.BottomRight]
label = "Return"
action = { CustomShortcut = "Enter" }

[action_ring.default.slots.BottomRight.far]
label = "Submit"
icon = "SelectAll"
action = { CustomShortcut = "Cmd+Enter" }
```

Config only: the settings app has no control for it. This is an experiment and
may change or be removed. To undo it, delete the `far` tables and `far_at`.

## Preview images (macOS)

The `ring-preview` cargo feature draws a static sample ring with no agent, no
IPC and no hardware, so an agent can render and check the ring on its own.
Release builds leave it off.

```sh
cargo build --release -p openlogi-overlay --features ring-preview
cp target/release/openlogi-overlay fork/preview/openlogi-overlay-preview
```

**To a PNG, with no window.** [`render.sh`](/fork/preview/render.sh) draws one
frame offscreen and writes just the ring's own pixels, with alpha. It needs no
screen-recording access and shows nothing on screen:

```sh
fork/preview/render.sh keypad out.png dark TopRight held
fork/preview/render.sh rose out.png light 60,-60 held
FAR=1 fork/preview/render.sh rose out.png dark 75,-75 held
```

The header of the script lists every argument. Slot images come from the
config directory, so point `XDG_CONFIG_HOME` at a folder holding
`11mouse/ring-icons/` to render with a known set.

**From a real window.** `shot.sh` opens the keypad on screen and captures it
with `screencapture`, which needs Screen Recording and fails while the screen
is locked. `gui-shot.sh` does the same for the settings app; its header lists
what it needs.

**The settings app without hardware.** Run `openlogi-agent-mock`, optionally
with `-- --fixture <profile.json>` for a fixed inventory, and start the
settings app with `OPENLOGI_PREVIEW_OPEN` naming the screen to open:
`settings:<page>`, `device:<n>:<buttons|ring|pointer|device>`, or
`device:<n>:buttons:<Button>` to open with that control selected. Without it
the app opens on the Devices page.

## Leak check (macOS)

The fork vendors `gpui-pre-macos` 0.3.4 at `vendor/gpui-pre-macos`
(`[patch.crates-io]` in the root `Cargo.toml`, Apache-2.0) with two changes: a
closed window now frees its view and its Metal layer, and a helper with no Dock
icon no longer appears there for a moment at launch. To check the first:

```sh
cargo build --release -p openlogi-overlay --example window_churn
fork/preview/window-churn.sh target/release/examples/window_churn 20
```

A healthy build prints `GPUIView=1 CAMetalLayer=1` at any round count: the one
survivor is the last window, still tearing down. Without the fix the count
equals the number of rounds. When upgrading GPUI, check whether upstream has
fixed the leak before dropping the vendored copy.

## Wire compatibility

The fork appends to the agent's IPC contract and never reorders it:

- `ActionRingInvocation` gains four trailing fields: `trigger_released`,
  `release_selects`, `look` and `far`.
- `ActionRingLook` is new. Its `Rose` variant carries `lean`, `break_at` and
  `far_at`.
- Three methods are appended for the overlay: `action_ring_hover_pick`,
  `action_ring_activate_pick` and `action_ring_close`. The three they extend
  stay, for compatibility.

Only the agent and the overlay exchange these, so those two must always match.
`PROTOCOL_VERSION` is not bumped, on purpose: clients demand an exact version
match, and a bump would lock out an upstream CLI for nothing. The settings app
ships with them for a different reason, the config schema above.
