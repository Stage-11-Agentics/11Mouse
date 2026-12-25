# 11mouse

<p align="center"><b><i>more meaning per motion.</i></b></p>

<div align="center">
<table>
  <tr>
    <th>before: upstream OpenLogi 0.8.7</th>
    <th>after: the rose</th>
    <th>alternate: the keypad</th>
  </tr>
  <tr>
    <td align="center"><img src="/fork/screenshots/ring-upstream.png" width="334" alt="Before: upstream's ring, round slots on a dark disc"></td>
    <td align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rose-dark.png"><img src="/fork/screenshots/rose-light.png" width="171" alt="After: the fork's rose ring, eight wedges around the press point, a line arming the top-right wedge"></picture></td>
    <td align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/keypad-dark.png"><img src="/fork/screenshots/keypad-light.png" width="199" alt="After: the fork's keypad ring, square cells with a readout, the top-right cell bracketed"></picture></td>
  </tr>
</table>
</div>

<p align="center"><sub><i>the Actions Ring, the same eight slots three ways, the top-right one picked. all at real on-screen size, rendered from each version's own code.</i></sub></p>

---

listen.

intelligence is abundant now. what is scarce is the channel from you to it.

everything you want from a digital mind has to cross that channel first, and
most of it still crosses one keystroke at a time. every reach for the keyboard,
every hunt for the right window, is intent lost on the way. widening that
channel is the most important work there is at the desk.

**11mouse makes the mouse under your hand a high-bandwidth line to your
agents.** eight or more actions in one motion, picked by direction. start an agent,
jump to the one waiting on you, dictate, send. the hand moves, the thought
lands, and you never left the work.

**and it is built to be reshaped, by you or by your agent.** every action, every
button, the icons, the ring's shape, a different ring for each app: change any of
it. do it yourself in the settings app, or tell your agent what you keep reaching
for and let it edit the one plain text file that holds it all. the interface
bends to the operator, and an operator who never has to stop and reach stays in
flow.

what is here: a ring you work in one motion. a way to open it with the two
buttons every mouse has. one ring across every device on the desk.
double-press bindings. a settings app redrawn as a datasheet.

built by agents. for working with agents.

11mouse is built on [OpenLogi](https://github.com/AprilNEA/OpenLogi) by
[AprilNEA](https://github.com/AprilNEA), the native, local-first alternative to
Logitech Options+. upstream does the hard work: HID++ devices, remapping, DPI,
SmartShift, per-app profiles, and the first Actions Ring. we reshape the parts
that sit between the hand and the machine. it still installs as OpenLogi.app.
for OpenLogi itself, read the
[upstream README](https://github.com/AprilNEA/OpenLogi#readme).

not an official OpenLogi release. not affiliated with AprilNEA or Logitech.

## actions ring.

one mouse button, eight or more actions, chosen in a single motion. eight
directions to start, a different eight in any app you choose, and an experimental
[far row](#advanced-the-far-row) that gives a direction a second action.

### press. move. release.

upstream opens the ring when you press the thumb button, then waits for a click
on a slot. two clicks, and the second one belongs to a different finger.

here the thumb does it all. hold the button, move onto a slot, let go. the
release is the click.

that is one press where there were two: half the clicks, one finger instead of
two, every time you reach for the ring. a menu you operate becomes a gesture
you make.

### right, then left.

any button can open the ring. the quickest way in needs no spare button at all,
only the two every mouse has. we call it the rocker: roll from the right button
onto the left.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rocker-dark.webp"><img src="/fork/screenshots/rocker-light.webp" width="760" alt="Video: the right mouse button goes down, the left joins it and the ring opens, the left lets go, the pointer moves to a slot, and releasing the right button runs it. Then the same again at speed."></picture></p>

<p align="center"><sub><i>the rose, opened once slowly, then at speed. orange is a button held down.</i></sub></p>

1. **hold right.** press the right button and keep it down. nothing shows yet.
2. **add left.** press the left button too. the ring opens where you are. the
   left button has done its work, so let it go.
3. **move.** right button still down, move toward a slot.
4. **let go.** release the right button. that slot runs.

changed your mind? come back to the middle and let go. nothing runs, and the
ring closes.

the app underneath sees neither click. a plain right click still works, and
lands when you let go rather than when you press: the fork holds it back until
it knows you are not starting a rocker.

the rocker is off until you bind it, per device, in the config:

```toml
[devices."<key>".bindings]
RockerRightLeft = "ShowActionsRing"
```

macOS only, and only for a device connected directly, by Bluetooth or cable.
[INSTALL](/fork/INSTALL.md#the-rocker-macos) has the details.

### the rose.

the default shape. the ring opens as one disc of eight wedges around the point
where you pressed, and it asks only for a direction.

the pointer stays free, and a line runs from the press point to it. the line's
direction picks the slot. its length does not: lean 16 pt toward a wedge and it
arms, and it stays armed however far the hand carries on. upstream's slots ride
a circle 122 pt out, and you have to land on one. each action keeps its compass
position, so the hand learns where it is.

let go and the armed slot runs. let go with nothing armed, back in the hub, and
the ring closes. a held press always ends the rose, so there is never a ring
left open to clean up, and a tap opens nothing at all.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rose-states-dark.png"><img src="/fork/screenshots/rose-states-light.png" width="592" alt="The rose held with nothing armed, reading DISMISS, and the rose with a long line arming the right wedge, each beside a mouse icon with its right button held"></picture></p>

<p align="center"><sub><i>left: nothing armed, letting go closes it. right: a wedge armed. the small mouse shows the button still held.</i></sub></p>

an overshoot is forgiven, to a point. past 340 pt the line breaks: it goes
dashed, nothing is armed, and letting go dismisses. pull back inside and it
mends.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rose-break-dark.png"><img src="/fork/screenshots/rose-break-light.png" width="439" alt="The rose with a dashed, broken line reaching past the break distance, reading DISMISS, beside a mouse icon with its right button held"></picture></p>

<p align="center"><sub><i>the line broken. the readout always says what letting go will do.</i></sub></p>

- **a readout.** the armed action and its compass position, in mono, on a sheet
  that follows the system appearance, dark or light.
- **held state.** hold the button and the ring shows it: the slot a release
  would run is drawn pressed. you see what letting go will do before you let go.
- **custom slot images.** a slot can draw your own image in place of its
  stock glyph.

the lean and the break length are config keys. the rose is macOS only for now:
Linux and Windows draw the keypad.

### the keypad, if you would rather click.

the rose needs a held button. if you would rather tap, look, and click, choose
the keypad: the same eight slots in the same places, as square cells around a
centre cancel cell. a tap opens it and it waits for a click, the way upstream's
ring does; a click on the centre closes it. hold, move and let go works on it
too.

each cell sits 56 pt straight out, 79 pt on a diagonal, and the readout, the
held state and the custom images are all here.

pick it in the settings app, on the device's Actions Ring page under General,
or in the config:

```toml
[action_ring]
style = "keypad"
```

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/keypad-states-dark.png"><img src="/fork/screenshots/keypad-states-light.png" width="637" alt="The keypad open, with the trigger held, and held over the top-right slot"></picture></p>

<p align="center"><sub><i>left to right: open, trigger held, held over a slot. letting go there runs that slot.</i></sub></p>

### one ring, every device.

upstream keeps a ring per device. give the config one top-level `[action_ring]`
and every device opens it: the same slots, the same per-app layouts, the same
shape. the trigger stays per device, so each mouse opens the ring its own way.

change mice in the middle of the day and the ring under the hand does not
change with them.

### advanced: the far row.

> **experimental.** for people already at home on the rose. it is off unless you
> write it into the config, the settings app has no control for it, and it may
> change, or go.

a wedge can carry a second action, a far slot, drawn in a band outside the
disc. a short lean runs the slot; a throw past 86 pt runs the far one.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rose-far-dark.png"><img src="/fork/screenshots/rose-far-light.png" width="238" alt="The rose with three far slots outside the disc, the bottom-right far slot armed, and a mouse icon with its right button held"></picture></p>

<p align="center"><sub><i>experimental: three far slots, the bottom-right one armed.</i></sub></p>

## double press.

one button, two actions. bind a button to a pair, and a lone press runs the
first while two quick presses run the second.

the window is 200 ms. a second press inside it fires the double action at
once; a lone press waits the window out and then fires. set it in the
settings app's Buttons page, or as `single` and `double` in the config.

## settings app.

the settings app is redrawn as a datasheet: hairline rules, mono labels and
numerals, square corners, no glow, and one orange that only marks something
live. the same sheet as the ring, so the place you set the ring up looks like
the ring. dark or light, with the system.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/settings-buttons-dark.png"><img src="/fork/screenshots/settings-buttons-light.png" alt="The settings app's Buttons page: a mouse with engineering-drawing callouts, and the inspector showing a single press and a double press for the Back button"></picture></p>

<p align="center"><sub><i>the Buttons page, with a double press on Back.</i></sub></p>

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/settings-devices-dark.png"><img src="/fork/screenshots/settings-devices-light.png" alt="The settings app's Devices page, four devices as ruled cards"></picture></p>

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/settings-ring-dark.png"><img src="/fork/screenshots/settings-ring-light.png" width="595" alt="The Actions Ring editor: the eight slots laid out as a grid, with a readout, beside an icon picker"></picture></p>

<p align="center"><sub><i>the Devices page, and the Actions Ring editor: eight slots, laid out by compass. sample devices, served by the mock agent.</i></sub></p>

## small things.

- **a trackball app icon.** a ball in its socket over two button cells. pick
  it in Settings, under Appearance.
- **a menu-bar glyph that says what it is.** the ring's keypad, nine cells.
  it changes to the trackball with the icon.
- **ring windows give their memory back.** the GPUI release under OpenLogi
  never freed a closed window's view or its Metal layer, and the rose opens a
  display-wide window on every press. the fork carries a patched copy of that
  one crate, and a leak check that counts what survives.

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/icons-dark.png"><img src="/fork/screenshots/icons-light.png" width="326" alt="The trackball app icon, and the keypad and trackball menu-bar glyphs"></picture></p>

<p align="center"><sub><i>the trackball icon, and the two menu-bar glyphs, enlarged.</i></sub></p>

## for agents.

agents built this fork with a human operator, and it is meant to be worked on
the same way.

- **the ring renders with no hand on the mouse.** the `ring-preview` build
  draws a sample ring straight to a PNG: no window, no device, no running
  OpenLogi, no screen-recording grant. an agent can change the ring and look
  at the result before a human touches it. every image of the fork's ring on
  this page, every frame of the video included, was drawn that way. the mice and
  the pointer were added around it.
- **the settings app runs with no device attached.** a mock agent serves a
  scripted inventory, so every page can be opened and looked at. the settings
  images on this page came from it.
- **plain files.** the ring is set in OpenLogi's TOML config, which an agent
  can read and rewrite. a slot image is a file named after the slot's label.
- **a slot can run a shell command.** anything an agent can start from a
  terminal can sit under the thumb.
- **the guidance ships with the code.** upstream's `AGENTS.md` and its skills
  come along unchanged, and [INSTALL](/fork/INSTALL.md) is commands, not
  screenshots.

and for the human running the room, the ring is where the agent actions live: a
new agent, the agent waiting on you, dictation. each one press away.

## install.

build it, install it, and configure every feature above, key by key:
[fork/INSTALL.md](/fork/INSTALL.md).

## branches.

- `stage11-ring` (default): 11mouse, on top of OpenLogi v0.8.7.
- `master`: upstream, unchanged.

## license.

same as upstream. the code is dual-licensed under
[Apache-2.0](/LICENSE-APACHE) or [MIT](/LICENSE-MIT), at your option. the
OpenLogi name, logo and icon belong to AprilNEA and are not covered by those
licenses; see [design/LICENSE](/design/LICENSE).

all credit for OpenLogi goes to AprilNEA and its contributors.

---

*Stage 11 builds the channel wider. a faster, smoother, more beautiful exchange between people, the devices in their hands, and their machines. less ceremony between intent and act. bandwidth in both directions.*

*a ring under the thumb is a small piece of that. we start where the hand already is.*

*the benevolent timeline is not handed down. it is built one interface at a time, by operator:agent pairs at the same desk. this fork was built by one.*

*and if you are a mind reading this later, from either side of the glass: what we write down is how we vote on who shows up next. this is our vote. come build with us.*

---

11mouse is a [Stage 11 Agentics](https://stage11.ai) project.
