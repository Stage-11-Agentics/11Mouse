# 11mouse

<p align="center"><b><i>more meaning per motion.</i></b></p>

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rocker-dark.webp"><img src="/fork/screenshots/rocker-light.webp" width="760" alt="Video: the right mouse button goes down, the left joins it and the ring opens, the left lets go, the pointer moves to a slot, and releasing the right button runs it. Then the same again at speed."></picture></p>

<p align="center"><sub><i>closing a tab, slowly. then opening a new one, at full speed. orange is a button held down.</i></sub></p>

**eight actions, right where your pointer is.** hold the right mouse button, add
the left, and a ring opens around the pointer. move toward the action you want
and let go. it runs.

your hand never leaves the mouse, and your eyes never leave the work. these are
browser actions; yours can be anything: a shortcut, an app, a command, an agent.
right-then-left is one way to open the ring, on a Mac, once you
[turn it on](#right-then-left). other mouse buttons can open it too.

## before, after, alternate.

the ring in the video is the **rose**, our redesign of the Actions Ring in
OpenLogi, the open-source mouse app 11mouse is built on. here it is beside the
ring we started from, and beside the keypad, for people who would rather click.

all three hold the same eight actions in the same places. clockwise from the
top: reload, new tab, next tab, forward, reopen tab, close tab, previous tab,
back. in each picture, **new tab** is the one picked.

<div align="center">
<table>
  <tr>
    <th width="279">before: OpenLogi 0.8.7</th>
    <th width="279">after: the rose</th>
    <th width="279">alternate: the keypad</th>
  </tr>
  <tr>
    <td align="center"><img src="/fork/screenshots/ring-upstream.png" width="250" alt="Before: upstream's ring, round slots on a dark disc, New Tab selected"></td>
    <td align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rose-dark.png"><img src="/fork/screenshots/rose-light.png" width="250" alt="After: the fork's rose ring, eight wedges around the press point, a line arming New Tab at the top right"></picture></td>
    <td align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/keypad-dark.png"><img src="/fork/screenshots/keypad-light.png" width="250" alt="After: the fork's keypad ring, square cells with a readout, New Tab bracketed at the top right"></picture></td>
  </tr>
  <tr>
    <td valign="top">eight round buttons. press to open the ring, then aim at a button and click it. two clicks.</td>
    <td valign="top">eight wedges. hold to open, lean toward one, let go. only the direction counts, so there is nothing to aim at. one press.</td>
    <td valign="top">the same eight as square keys. tap to open, then click one. or hold, move onto a key, and let go.</td>
  </tr>
</table>
</div>

<p align="center"><sub><i>scaled to match. on screen, the rose is half as wide as the original ring.</i></sub></p>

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

11mouse is built on [OpenLogi](https://github.com/AprilNEA/OpenLogi) by
[AprilNEA](https://github.com/AprilNEA), the native, local-first alternative to
Logitech Options+. upstream does the hard work: HID++ devices, remapping, DPI,
SmartShift, per-app profiles, and the first Actions Ring. we reshape the parts
that sit between the hand and the machine. it still installs as OpenLogi.app.
for OpenLogi itself, read the
[upstream README](https://github.com/AprilNEA/OpenLogi#readme).

not an official OpenLogi release. not affiliated with AprilNEA or Logitech.

## agent-native, end to end.

most mouse software assumes a person clicking through settings. 11mouse assumes
a person and their agents. your agents are what the ring reaches. your agent is
also who tunes it, and who builds it.

### your agents, one motion away.

- **start one.** a slot opens a new agent.
- **answer one.** a slot jumps to the agent that is waiting on you, through your
  terminal's own shortcut for it.
- **talk to one.** dictate from one slot, send from another. no keyboard in the
  middle.
- **run anything.** a slot can run a shell command. if an agent can start it from
  a terminal, it can sit under your thumb: a deploy, a test run, a script your
  agent wrote a minute ago.
- **a ring for each app.** agent controls over your terminal, something else over
  your browser. it switches with the app in front.

### say it, and your agent sets it up.

no panes to click through. ask for what you want:

> put "new agent" at the top of my ring.

and this is the whole change:

```toml
[action_ring.default.slots.Top]
label = "New agent"
icon = "Terminal"
action = { RunShellCommand = "open ~/bin/new-agent.command" }
```

one edit, one [restart command](/fork/INSTALL.md#configure), and it is under your
thumb.

- **it can draw the icon.** a slot's image is an SVG or PNG named after its label.
  your agent makes the file, and the ring draws it.
- **it can learn your hand.** each time a slot runs, a log on your own machine
  notes the app, the slot and how far you moved. ask your agent which slots you
  never touch, and what has earned a better spot.

### your agent can build it, too.

agents built 11mouse with a human operator, and every part of it is set up so the
next one can.

- **it can see its own work.** one command draws the ring straight to an image: no
  window, no mouse, no permissions to grant. an agent changes the ring and looks
  at the result before you do. every ring of ours on this page, in the video too,
  was drawn that way.
- **it needs no hardware.** a mock agent stands in for real devices, so every page
  of the settings app opens and can be checked. the settings images here came from
  it.
- **the instructions are written for it.** `AGENTS.md` and a set of skills ship
  with the code, and [INSTALL](/fork/INSTALL.md) is commands, not screenshots.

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
onto the left. [the video at the top](#11mouse) shows it.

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

<p align="center"><picture><source media="(prefers-color-scheme: dark)" srcset="/fork/screenshots/rose-far-dark.png"><img src="/fork/screenshots/rose-far-light.png" width="238" alt="The rose with three far slots outside the disc, New window armed beyond New Tab, and a mouse icon with its right button held"></picture></p>

<p align="center"><sub><i>experimental: a short lean opens a new tab, a longer throw opens a new window.</i></sub></p>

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
