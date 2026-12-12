//! The rose ring's view state and drawing: one disc of eight wedges around
//! the press point and a line from there to the pointer, however far it goes.
//!
//! The rules (the sector, arming, hit testing, the edge pull-in) live in
//! [`crate::rose`]; this module owns only the state a showing rose carries
//! and how it is painted. Everything is kept in points local to the display
//! the press was on, and translated to the window only when painted, because
//! the window changes: it covers the whole display while the trigger is held,
//! so the line can reach the pointer anywhere, and the view moves into a
//! window of the rose's own size when a ring with no hold to release (one a
//! gesture opened) is left open for a click.

// Inner, so it can be scoped to Windows; see the same note in `crate::rose`.
#![cfg_attr(
    target_os = "windows",
    allow(
        dead_code,
        reason = "Windows placement never opens a rose, so nothing builds a rose frame there"
    )
)]

use std::time::Duration;

use gpui::{
    Bounds, Context, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement,
    PathBuilder, Pixels, SharedString, Stateful, StatefulInteractiveElement as _, Styled, Task,
    Window, canvas, div, img, point, prelude::FluentBuilder as _, px, svg,
};
use openlogi_core::binding::ActionRingSlot;
use openlogi_ipc::{RingPick, RingRow};
use openlogi_ui::ring_keypad::{COMPASS_W, compass};

use super::{HELD_RULE, MONO, READOUT_TEXT, RingView, accent, custom_icon_path, holds};
use crate::ipc::OverlayCommand;
use crate::rose::{
    Arming, CUSTOM_GLYPH, DISC, FAR_IN, FAR_OUT, Pt, READOUT_H, READOUT_W, Rose, WEDGE_GLYPH,
};

/// How often the pointer is read while the line follows it. Faster than any
/// display refreshes, and a frame is drawn only when the pointer has moved.
const POLL: Duration = Duration::from_millis(4);
/// The line from the press point to the pointer.
const LINE: f32 = 1.5;
/// A broken line's dashes: on, then off.
const DASH: [f32; 2] = [6.0, 5.0];
/// The × the hub always carries, the way out: its edge (never wider than the
/// hub's radius) and its stroke.
const CROSS: f32 = 8.0;
const CROSS_STROKE: f32 = 1.5;
/// A hovered wedge, once the rose is open for a click: a wash of the ink
/// over its fill, edged in the bracket ink.
const WASH: f32 = 0.14;
const HOVER_EDGE: f32 = 1.5;
/// Segments per 45° of arc: far finer than a point at the disc's radius.
const ARC_STEPS: u16 = 16;
/// The readout's compass code box once the rose has a far row, wide enough
/// for a far slot's code ("SE+") so nothing moves between rows.
const FAR_COMPASS_W: f32 = 26.0;

/// Where the rose's window is and what the press was, in global points, as
/// placement captured them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoseFrame {
    pub(crate) rose: Rose,
    /// Global top-left of the display the press was on.
    pub(crate) display_origin: (f64, f64),
    /// That display's size.
    pub(crate) display_size: Pt,
    /// The press point, display-local.
    pub(crate) press: Pt,
    /// The window's top-left, display-local.
    pub(crate) window_at: Pt,
    /// The trigger is still down: the window covers the display and lets
    /// every click through, and the line follows the pointer.
    pub(crate) tracing: bool,
}

/// A showing rose.
pub(super) struct RoseState {
    frame: RoseFrame,
    /// Where the rose is drawn: the press point, pulled in from an edge.
    centre: Pt,
    /// The pointer, display-local, as last read.
    pointer: Pt,
    arming: Arming,
    /// The slot, or far slot, under the pointer once the ring is open for a
    /// click.
    hovered: Option<RingPick>,
    /// The pointer is over the hub once the ring is open for a click.
    over_hub: bool,
    poll: Option<Task<()>>,
}

impl RoseState {
    pub(super) fn new(frame: RoseFrame) -> Self {
        Self {
            centre: frame.rose.centre_on(frame.press, frame.display_size),
            pointer: frame.press,
            arming: Arming::new(frame.rose),
            hovered: None,
            over_hub: false,
            poll: None,
            frame,
        }
    }

    /// A display-local point, made relative to the rose's centre.
    fn relative_to_centre(&self, at: Pt) -> Pt {
        (at.0 - self.centre.0, at.1 - self.centre.1)
    }

    /// A window-local position, relative to the rose's centre.
    fn rose_point(&self, position: gpui::Point<Pixels>) -> Pt {
        self.relative_to_centre((
            position.x.as_f32() + self.frame.window_at.0,
            position.y.as_f32() + self.frame.window_at.1,
        ))
    }

    /// A display-local point in window pixels.
    fn local(&self, at: Pt) -> gpui::Point<Pixels> {
        point(
            px(at.0 - self.frame.window_at.0),
            px(at.1 - self.frame.window_at.1),
        )
    }

    /// The window-local position of a point `offset` from the rose's centre.
    fn at(&self, offset: Pt) -> (f32, f32) {
        (
            self.centre.0 + offset.0 - self.frame.window_at.0,
            self.centre.1 + offset.1 - self.frame.window_at.1,
        )
    }
}

impl RingView {
    /// Show this ring as a rose in the window `frame` describes; without a
    /// frame it stays the keypad.
    pub(crate) fn rose(mut self, frame: Option<RoseFrame>) -> Self {
        self.rose = frame.map(RoseState::new);
        self
    }

    /// Preview builds only: put the pointer `offset` from the press point,
    /// having passed `via` on the way, so the line and the arming can be
    /// drawn without a live cursor.
    #[cfg(feature = "ring-preview")]
    pub(crate) fn preview_pointer(mut self, via: Option<Pt>, offset: Pt) -> Self {
        let invocation = &self.invocation;
        if let Some(rose) = self.rose.as_mut() {
            rose.pointer = (rose.frame.press.0 + offset.0, rose.frame.press.1 + offset.1);
            for step in via.into_iter().chain([offset]) {
                rose.arming.follow(step, |pick| holds(invocation, pick));
            }
        }
        self
    }

    /// Preview builds only: leave the rose open for a click, with `slot`
    /// under the pointer, or the hub when `over_hub`.
    #[cfg(feature = "ring-preview")]
    pub(crate) fn preview_rose_click(mut self, hovered: Option<RingPick>, over_hub: bool) -> Self {
        self.trigger_down = false;
        self.held = false;
        if let Some(rose) = self.rose.as_mut() {
            rose.frame.tracing = false;
            rose.arming = Arming::new(rose.frame.rose);
            rose.hovered = hovered.filter(|pick| holds(&self.invocation, *pick));
            rose.over_hub = over_hub;
        }
        self
    }

    /// While the trigger is down, read the pointer every [`POLL`] and redraw
    /// when it moved. The window lets every event through, so nothing else
    /// would tell the view the pointer moved.
    pub(super) fn follow_pointer(&mut self, cx: &mut Context<Self>) {
        let tracing = self.rose.as_ref().is_some_and(|rose| rose.frame.tracing);
        if !tracing || self.origin.is_none() {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let following = this.update(cx, RingView::track_pointer);
                if !matches!(following, Ok(true)) {
                    break;
                }
            }
        });
        if let Some(rose) = self.rose.as_mut() {
            rose.poll = Some(task);
        }
    }

    /// One read of the pointer while tracing. Returns whether to keep
    /// following it.
    fn track_pointer(&mut self, cx: &mut Context<Self>) -> bool {
        let session_id = self.invocation.session_id;
        let Some(pointer) = self.rose_pointer() else {
            return self.rose.as_ref().is_some_and(|rose| rose.frame.tracing);
        };
        let invocation = &self.invocation;
        let Some(rose) = self.rose.as_mut() else {
            return false;
        };
        if !rose.frame.tracing {
            return false;
        }
        if pointer == rose.pointer {
            return true;
        }
        rose.pointer = pointer;
        let offset = (
            pointer.0 - rose.frame.press.0,
            pointer.1 - rose.frame.press.1,
        );
        if let Some(pick) = rose.arming.follow(offset, |pick| holds(invocation, pick)) {
            // The agent plays the haptic tick for a newly highlighted slot or
            // row.
            let _ = self
                .commands
                .send(OverlayCommand::Hover { session_id, pick });
        }
        cx.notify();
        true
    }

    /// The live pointer, display-local.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "cursor coordinates are screen-sized and exactly usable as f32 points"
    )]
    fn rose_pointer(&self) -> Option<Pt> {
        let rose = self.rose.as_ref()?;
        let cursor = openlogi_hook::cursor_position()?;
        Some((
            (cursor.x - rose.frame.display_origin.0) as f32,
            (cursor.y - rose.frame.display_origin.1) as f32,
        ))
    }

    /// The slot, and its row, the rose's line arms right now, from the live
    /// pointer. Letting go runs it; with none, letting go closes the ring.
    pub(super) fn rose_release_target(&mut self) -> Option<RingPick> {
        let pointer = self.rose_pointer();
        let invocation = &self.invocation;
        let rose = self.rose.as_mut()?;
        if let Some(pointer) = pointer {
            rose.pointer = pointer;
            let offset = (
                pointer.0 - rose.frame.press.0,
                pointer.1 - rose.frame.press.1,
            );
            rose.arming.follow(offset, |pick| holds(invocation, pick));
        }
        rose.arming.armed()
    }

    /// The rose line's length in whole points, from the press point to the
    /// pointer as last read: what the agent logs at a held release.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a length is never negative, and the cast saturates at u16::MAX, far past any display"
    )]
    pub(super) fn rose_line(&self) -> Option<u16> {
        let rose = self.rose.as_ref()?;
        let length =
            (rose.pointer.0 - rose.frame.press.0).hypot(rose.pointer.1 - rose.frame.press.1);
        Some(length.round() as u16)
    }

    /// A ring with no hold to release (opened by a gesture) stays open for a
    /// click: stop following the pointer and drop the line and the arming.
    /// Returns whether the rose was tracing in a display-wide window, which
    /// lets every click through, so it needs a click window of its own
    /// ([`Self::moved_to_click_window`]).
    pub(super) fn rose_open_for_click(&mut self) -> bool {
        let Some(rose) = self.rose.as_mut() else {
            return false;
        };
        rose.poll = None;
        rose.hovered = None;
        rose.over_hub = false;
        rose.arming = Arming::new(rose.frame.rose);
        std::mem::replace(&mut rose.frame.tracing, false)
    }

    /// This rose now lives in the click window `frame` describes, whose
    /// top-left is `origin` in global points.
    pub(crate) fn moved_to_click_window(
        &mut self,
        frame: Option<RoseFrame>,
        origin: Option<(f64, f64)>,
        cx: &mut Context<Self>,
    ) {
        if let (Some(rose), Some(frame)) = (self.rose.as_mut(), frame) {
            rose.frame = frame;
            rose.centre = frame.rose.centre_on(frame.press, frame.display_size);
            self.origin = origin;
            cx.notify();
        }
    }

    /// The slot, or far slot, under a window-local position, once open for a
    /// click.
    fn rose_slot_at(&self, position: gpui::Point<Pixels>) -> Option<RingPick> {
        let rose = self.rose.as_ref()?;
        rose.frame.rose.slot_at(rose.rose_point(position), |pick| {
            holds(&self.invocation, pick)
        })
    }

    /// Whether a window-local position is over the hub, once open for a click.
    fn rose_hub_at(&self, position: gpui::Point<Pixels>) -> bool {
        self.rose
            .as_ref()
            .is_some_and(|rose| rose.frame.rose.in_hub(rose.rose_point(position)))
    }

    pub(super) fn render_rose(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let rose = self.rose.as_ref()?;
        let tracing = rose.frame.tracing;
        let armed = if tracing { rose.arming.armed() } else { None };
        // Held over a slot, it draws pressed, as a held cell does today.
        let pressed = armed.filter(|_| self.held);
        let hovered = if tracing { None } else { rose.hovered };
        // Letting go with nothing armed closes the ring; so does a click on
        // the hub. Either way the hub inverts (a hold once it shows, as a
        // wedge does) and the readout says so.
        let dismiss = if tracing {
            armed.is_none()
        } else {
            rose.over_hub
        };
        let hub_pressed = dismiss && (self.held || !tracing);
        let readout = match armed.or(hovered) {
            Some(pick) => Named::Slot(pick),
            None if dismiss => Named::Dismiss,
            None => Named::Nothing,
        };
        let session_id = self.invocation.session_id;

        // The readout comes last, so it sits over the line.
        let root = self
            .paint_wedges(
                div().id("ring-root").relative().size_full(),
                Marks {
                    pressed,
                    armed,
                    hovered,
                    hub_pressed,
                },
            )
            .child(self.rose_readout(readout));

        let commands = self.commands.clone();
        Some(
            root.on_hover(cx.listener(|this, inside: &bool, _, cx| {
                // Leaving the window sends no move, so let go of the hover here.
                if let Some(rose) = this.rose.as_mut()
                    && !*inside
                    && (rose.hovered.take().is_some() | std::mem::take(&mut rose.over_hub))
                {
                    cx.notify();
                }
            }))
            .on_mouse_move(
                cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                    if this.rose.as_ref().is_none_or(|rose| rose.frame.tracing) {
                        return;
                    }
                    let pick = this.rose_slot_at(event.position);
                    let over_hub = this.rose_hub_at(event.position);
                    if let Some(rose) = this.rose.as_mut()
                        && (rose.hovered != pick || rose.over_hub != over_hub)
                    {
                        if rose.hovered != pick
                            && let Some(pick) = pick
                        {
                            let _ = this
                                .commands
                                .send(OverlayCommand::Hover { session_id, pick });
                        }
                        rose.hovered = pick;
                        rose.over_hub = over_hub;
                        cx.notify();
                    }
                }),
            )
            .on_click(cx.listener(
                move |this, event: &gpui::ClickEvent, window, _| {
                    let command = match this.rose_slot_at(event.position()) {
                        Some(pick) => OverlayCommand::Activate {
                            session_id,
                            pick,
                            line: None,
                        },
                        None => OverlayCommand::Cancel {
                            session_id,
                            line: None,
                        },
                    };
                    let _ = commands.send(command);
                    window.remove_window();
                },
            )),
        )
    }

    /// One disc cut into eight wedges, the far row's band outside it where
    /// far slots exist, and the line over their fills and under their glyphs.
    /// The hub carries a ×, the way out; its ring turns orange with the line
    /// once a slot is armed, and it inverts when letting go (or a click)
    /// would close the ring. A pressed far slot inverts, and the wedge the
    /// line passes through on its way goes pale.
    fn paint_wedges(&self, root: Stateful<Div>, marks: Marks) -> Stateful<Div> {
        let Marks {
            pressed,
            armed,
            hovered,
            hub_pressed,
        } = marks;
        let Some(rose) = self.rose.as_ref() else {
            return root;
        };
        let palette = self.palette;
        let geometry = rose.frame.rose;
        let (left, top) = rose.at((-DISC, -DISC));
        let disc = div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .size(px(2.0 * DISC))
            .rounded_full()
            .bg(palette.surface)
            .shadow_lg();
        let centre = rose.local(rose.centre);
        let populated: Vec<ActionRingSlot> = self.invocation.slots.keys().copied().collect();
        let far = self.far_slots();
        let far_band = far.clone();
        let trace = self.trace(armed);
        let surface = palette.surface;
        let chip = palette.chip;
        let inverted = palette.inv_bg;
        let edge = palette.edge;
        let (hub_fill, hub_ring, cross_ink) = self.hub_inks(hub_pressed, armed.is_some());
        let wash = palette.inv_bg.opacity(WASH);
        let bracket = palette.bracket_ink;
        let hub = geometry.hub();
        let fills = canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, (), window, _| {
                let centre = bounds.origin + centre;
                for slot in ActionRingSlot::ALL {
                    let colour = if pressed == Some(RingPick::near(slot)) {
                        inverted
                    } else if pressed == Some(RingPick::far(slot)) {
                        surface
                    } else if populated.contains(&slot) {
                        chip
                    } else {
                        surface
                    };
                    if let Some(path) = wedge(PathBuilder::fill(), centre, slot, hub, DISC) {
                        window.paint_path(path, colour);
                    }
                }
                if let Some(path) = separators(centre, hub, DISC) {
                    window.paint_path(path, edge);
                }
                if let Some(path) = ring_outline(centre, DISC) {
                    window.paint_path(path, edge);
                }
                let pressed_far = pressed.filter(|pick| pick.row == RingRow::Far);
                paint_band(
                    window,
                    centre,
                    &far_band,
                    pressed_far,
                    (chip, inverted, edge),
                );
                if let Some(pick) = hovered {
                    paint_hover(window, centre, pick, hub, (wash, bracket));
                }
                if let Some(path) = disc_path(centre, hub) {
                    window.paint_path(path, hub_fill);
                }
                if let Some(path) = ring_outline(centre, hub) {
                    window.paint_path(path, hub_ring);
                }
                paint_trace(trace, bounds, window);
                if let Some(path) = cross(centre, CROSS.min(hub)) {
                    window.paint_path(path, cross_ink);
                }
            },
        )
        .absolute()
        .left_0()
        .top_0()
        .size_full();
        let picks = ActionRingSlot::ALL
            .into_iter()
            .map(RingPick::near)
            .chain(far.iter().copied().map(RingPick::far));
        let glyphs = picks
            .filter_map(|pick| self.rose_glyph(pick, pressed == Some(pick), WEDGE_GLYPH))
            .collect::<Vec<_>>();
        root.child(disc).child(fills).children(glyphs)
    }

    /// The slots with a far slot beyond them, when the rose draws its far row.
    fn far_slots(&self) -> Vec<ActionRingSlot> {
        let far_row = self
            .rose
            .as_ref()
            .is_some_and(|rose| rose.frame.rose.has_far_row());
        if far_row {
            self.invocation.far.keys().copied().collect()
        } else {
            Vec::new()
        }
    }

    /// The hub's fill, ring and × ink: inverted when letting go (or a click)
    /// would close the ring, an orange ring once a slot is armed.
    fn hub_inks(&self, pressed: bool, armed: bool) -> (Hsla, Hsla, Hsla) {
        let palette = self.palette;
        if pressed {
            (palette.inv_bg, palette.inv_bg, palette.inv_fg)
        } else if armed {
            (palette.surface, accent(), palette.text_dim)
        } else {
            (palette.surface, palette.edge, palette.text_dim)
        }
    }

    /// The line while the trigger is down: ink until a slot arms, orange once
    /// one has, and dashed in the quieter ink, never orange, once it is too
    /// long and has broken.
    fn trace(&self, armed: Option<RingPick>) -> Option<Trace> {
        let rose = self.rose.as_ref()?;
        let broken = rose.arming.broken();
        rose.frame.tracing.then(|| Trace {
            from: rose.local(rose.frame.press),
            to: rose.local(rose.pointer),
            // The line is ink: white on the dark sheet, ink on the light one,
            // which are exactly the inverted cell's colours.
            colour: if broken {
                self.palette.text_2
            } else if armed.is_some() {
                accent()
            } else {
                self.palette.inv_bg
            },
            dashed: broken,
        })
    }

    /// A slot's glyph, centred in its wedge (or a far slot's in its band):
    /// the user's own image when one exists for this ink, otherwise the
    /// stock glyph.
    fn rose_glyph(&self, pick: RingPick, pressed: bool, glyph: f32) -> Option<Div> {
        let rose = self.rose.as_ref()?;
        let presentation = self.presentation(pick)?;
        let palette = self.palette;
        let ink = if pressed {
            palette.inv_fg
        } else {
            palette.text
        };
        let light_cell = palette.light != pressed;
        let centre = match pick.row {
            RingRow::Near => Rose::slot_centre(pick.slot),
            RingRow::Far => Rose::far_slot_centre(pick.slot),
        };
        let edge = CUSTOM_GLYPH.max(glyph);
        let (left, top) = rose.at((centre.0 - edge / 2.0, centre.1 - edge / 2.0));
        Some(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .size(px(edge))
                .flex()
                .items_center()
                .justify_center()
                .child(match custom_icon_path(presentation, light_cell) {
                    Some(path) => img(path).size(px(CUSTOM_GLYPH)).into_any_element(),
                    None => svg()
                        .path(presentation.icon.asset_path())
                        .size(px(glyph))
                        .text_color(ink)
                        .into_any_element(),
                }),
        )
    }

    /// The readout under the rose: a status square and the named slot (or
    /// "Dismiss") on the left, its compass code on the right, the held rule
    /// along its top. A fixed box, so nothing moves when the name changes.
    fn rose_readout(&self, named: Named) -> Div {
        let Some(rose) = self.rose.as_ref() else {
            return div();
        };
        let palette = self.palette;
        let held = self.held && rose.frame.tracing;
        let pick = match named {
            Named::Slot(pick) => self.pick_label(pick).map(|label| (label, pick)),
            Named::Dismiss | Named::Nothing => None,
        };
        // The square: orange for a slot that will run, ink for a dismiss,
        // an outline while nothing would happen. A far slot's code carries a
        // "+": the same direction, one row out.
        let (square_fill, label, code) = match pick {
            Some((label, pick)) => {
                let code = match pick.row {
                    RingRow::Near => compass(pick.slot).to_string(),
                    RingRow::Far => format!("{}+", compass(pick.slot)),
                };
                (Some(accent()), label, code)
            }
            None if named == Named::Dismiss => {
                (Some(palette.text), "Dismiss".to_string(), String::new())
            }
            None if held => (Some(accent()), "Held".to_string(), String::new()),
            None => (None, "Actions".to_string(), String::new()),
        };
        let code_w = if rose.frame.rose.has_far_row() {
            FAR_COMPASS_W
        } else {
            COMPASS_W
        };
        let lit = square_fill.is_some();
        let (left, top) = rose.at((-READOUT_W / 2.0, rose.frame.rose.readout_top()));
        let square = div()
            .flex_none()
            .size(px(6.0))
            .when_some(square_fill, Styled::bg)
            .when(!lit, |square| {
                square.border_1().border_color(palette.text_dim)
            });
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(READOUT_W))
            .h(px(READOUT_H))
            .bg(palette.surface)
            .border_1()
            .border_color(palette.edge)
            .shadow_lg()
            .px(px(9.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .font_family(MONO)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(READOUT_TEXT))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(7.0))
                    .min_w_0()
                    .child(square)
                    .child(
                        div()
                            .text_color(if lit { palette.text } else { palette.text_dim })
                            .whitespace_nowrap()
                            .truncate()
                            .child(SharedString::from(label.to_uppercase())),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(code_w))
                    .text_right()
                    .text_color(palette.text_2)
                    .child(SharedString::from(code)),
            )
            // Held: an orange rule printed along the readout's top edge, over
            // its border, so nothing inside moves.
            .when(held, |readout| {
                readout.child(
                    div()
                        .absolute()
                        .left(px(-1.0))
                        .top(px(-1.0))
                        .w(px(READOUT_W))
                        .h(px(HELD_RULE))
                        .bg(accent()),
                )
            })
    }
}

/// What the readout names.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Named {
    Slot(RingPick),
    Dismiss,
    Nothing,
}

/// What the wedges and the hub mark: the slot held over (drawn pressed),
/// the one armed, the one hovered once open for a click, and whether the hub
/// draws pressed because letting go (or a click) would close the ring.
#[derive(Clone, Copy)]
struct Marks {
    pressed: Option<RingPick>,
    armed: Option<RingPick>,
    hovered: Option<RingPick>,
    hub_pressed: bool,
}

/// The far row's band: a wedge per far slot just outside the disc, filled
/// `chip` (or `inverted` for the pressed far slot) and edged in `edge`.
fn paint_band(
    window: &mut Window,
    centre: gpui::Point<Pixels>,
    slots: &[ActionRingSlot],
    pressed: Option<RingPick>,
    (chip, inverted, edge): (Hsla, Hsla, Hsla),
) {
    for &slot in slots {
        let colour = if pressed == Some(RingPick::far(slot)) {
            inverted
        } else {
            chip
        };
        if let Some(path) = wedge(PathBuilder::fill(), centre, slot, FAR_IN, FAR_OUT) {
            window.paint_path(path, colour);
        }
        let outline = PathBuilder::stroke(px(1.0));
        if let Some(path) = wedge(outline, centre, slot, FAR_IN, FAR_OUT) {
            window.paint_path(path, edge);
        }
    }
}

/// The hovered slot of a rose open for a click, in its own row: a wash of
/// the ink over its fill, edged in the bracket ink.
fn paint_hover(
    window: &mut Window,
    centre: gpui::Point<Pixels>,
    pick: RingPick,
    hub: f32,
    (wash, bracket): (Hsla, Hsla),
) {
    let (inner, outer) = match pick.row {
        RingRow::Near => (hub, DISC),
        RingRow::Far => (FAR_IN, FAR_OUT),
    };
    if let Some(path) = wedge(PathBuilder::fill(), centre, pick.slot, inner, outer) {
        window.paint_path(path, wash);
    }
    let outline = PathBuilder::stroke(px(HOVER_EDGE));
    if let Some(path) = wedge(outline, centre, pick.slot, inner, outer) {
        window.paint_path(path, bracket);
    }
}

/// The line from the press point to the pointer, in window coordinates.
/// The press point carries no mark of its own: the hub's × is the middle.
#[derive(Clone, Copy)]
struct Trace {
    from: gpui::Point<Pixels>,
    to: gpui::Point<Pixels>,
    colour: Hsla,
    dashed: bool,
}

fn paint_trace(trace: Option<Trace>, bounds: Bounds<Pixels>, window: &mut Window) {
    let Some(trace) = trace else {
        return;
    };
    let from = bounds.origin + trace.from;
    let to = bounds.origin + trace.to;
    if from == to {
        return;
    }
    let mut line = PathBuilder::stroke(px(LINE));
    if trace.dashed {
        line = line.dash_array(&DASH.map(px));
    }
    line.move_to(from);
    line.line_to(to);
    if let Ok(path) = line.build() {
        window.paint_path(path, trace.colour);
    }
}

/// A point `radius` out from `centre` at `angle` radians (screen Y down).
fn polar(centre: gpui::Point<Pixels>, radius: f32, angle: f32) -> gpui::Point<Pixels> {
    point(
        centre.x + px(radius * angle.cos()),
        centre.y + px(radius * angle.sin()),
    )
}

/// The direction of a slot's centre, in radians (screen Y down).
fn heading(slot: ActionRingSlot) -> f32 {
    let (x, y) = slot.unit_offset();
    y.atan2(x)
}

/// A slot's 45° wedge between radii `inner` and `outer` (the disc's, from
/// the hub to the rim, or the far row's band), filled or stroked as `path`
/// was begun.
fn wedge(
    mut path: PathBuilder,
    centre: gpui::Point<Pixels>,
    slot: ActionRingSlot,
    inner: f32,
    outer: f32,
) -> Option<gpui::Path<Pixels>> {
    let half = std::f32::consts::FRAC_PI_8;
    let start = heading(slot) - half;
    let angle = |step: u16| start + 2.0 * half * f32::from(step) / f32::from(ARC_STEPS);
    path.move_to(polar(centre, inner, start));
    for step in 0..=ARC_STEPS {
        path.line_to(polar(centre, outer, angle(step)));
    }
    for step in (0..=ARC_STEPS).rev() {
        path.line_to(polar(centre, inner, angle(step)));
    }
    path.close();
    path.build().ok()
}

/// A × of `edge` points, centred on `centre`.
fn cross(centre: gpui::Point<Pixels>, edge: f32) -> Option<gpui::Path<Pixels>> {
    let half = px(edge / 2.0);
    let mut path = PathBuilder::stroke(px(CROSS_STROKE));
    path.move_to(point(centre.x - half, centre.y - half));
    path.line_to(point(centre.x + half, centre.y + half));
    path.move_to(point(centre.x + half, centre.y - half));
    path.line_to(point(centre.x - half, centre.y + half));
    path.build().ok()
}

/// A filled circle.
fn disc_path(centre: gpui::Point<Pixels>, radius: f32) -> Option<gpui::Path<Pixels>> {
    let mut path = PathBuilder::fill();
    circle(&mut path, centre, radius);
    path.build().ok()
}

/// A 1 pt circle outline.
fn ring_outline(centre: gpui::Point<Pixels>, radius: f32) -> Option<gpui::Path<Pixels>> {
    let mut path = PathBuilder::stroke(px(1.0));
    circle(&mut path, centre, radius - 0.5);
    path.build().ok()
}

fn circle(path: &mut PathBuilder, centre: gpui::Point<Pixels>, radius: f32) {
    let steps = 8 * ARC_STEPS;
    path.move_to(polar(centre, radius, 0.0));
    for step in 1..=steps {
        let angle = std::f32::consts::TAU * f32::from(step) / f32::from(steps);
        path.line_to(polar(centre, radius, angle));
    }
    path.close();
}

/// The 1 pt cuts between wedges, from the hub to the rim.
fn separators(centre: gpui::Point<Pixels>, hub: f32, radius: f32) -> Option<gpui::Path<Pixels>> {
    let mut path = PathBuilder::stroke(px(1.0));
    for slot in ActionRingSlot::ALL {
        let angle = heading(slot) + std::f32::consts::FRAC_PI_8;
        path.move_to(polar(centre, hub, angle));
        path.line_to(polar(centre, radius, angle));
    }
    path.build().ok()
}
