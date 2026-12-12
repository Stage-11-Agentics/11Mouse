//! The rose's rules and geometry, free of GPUI and of the OS.
//!
//! A rose ring opens as one disc of eight wedges around the point where the
//! trigger went down. The pointer stays free; a line runs from the press point to it, and
//! the line's direction picks the slot. Distance only decides whether a slot
//! is armed at all: a slot arms once the pointer is `lean` points out, and an
//! armed slot lets go only under [`disarm_distance`], so the choice does not
//! flicker at the threshold. Nothing is armed in the hub, and the line
//! breaks, arming nothing, past the rose's `break_at` (the config's, 340 pt by
//! default, or never). A held press always ends the ring: letting go
//! runs the armed slot, or closes the ring when nothing is armed.
//!
//! A slot may carry a far slot, drawn in a band outside the disc only where
//! one exists: past `far_at` from the press point the line arms the far slot
//! instead of its slot, and it lets go [`FAR_LET_GO_INSIDE`] back inside. A
//! direction without a far slot runs its slot at any distance, and a ring
//! with no far slots draws and behaves exactly as one did before they
//! existed.
//!
//! Every length here is in points, every offset is measured from the press
//! point or the rose's centre with screen Y pointing down, and the rose is
//! pulled in from a display edge only for drawing: the line and the direction
//! maths stay on the true press point.

// Inner, so it can be scoped to Windows: whether these rules count as used
// there depends on the preview feature, so an `expect` cannot hold for both.
#![cfg_attr(
    target_os = "windows",
    allow(
        dead_code,
        reason = "Windows placement never opens a rose (it falls back to the keypad), so the rose's placement rules go unused there"
    )
)]

use openlogi_core::binding::ActionRingSlot;
use openlogi_ipc::{RingPick, RingRow};

#[cfg(test)]
mod tests;

/// Radius of the disc.
pub(crate) const DISC: f32 = 76.0;
/// Distance from the rose's centre to each wedge's glyph centre.
pub(crate) const WEDGE_GLYPH_RADIUS: f32 = 47.0;
/// Edge of a stock glyph in a wedge.
pub(crate) const WEDGE_GLYPH: f32 = 20.0;

/// Edge of the box a user-supplied slot image is fitted into.
pub(crate) const CUSTOM_GLYPH: f32 = 26.0;

/// The readout under the rose: fixed, so nothing moves when the name changes.
pub(crate) const READOUT_W: f32 = 160.0;
pub(crate) const READOUT_H: f32 = 25.0;
/// Top of the readout, from the rose's centre: 14 pt below the disc.
pub(crate) const READOUT_TOP: f32 = 90.0;
const _: () = assert!(READOUT_TOP > DISC, "the readout hangs below the disc");

/// The far row's band, from the rose's centre: a ring of wedges just outside
/// the disc, drawn only where a far slot exists.
pub(crate) const FAR_IN: f32 = 80.0;
pub(crate) const FAR_OUT: f32 = 124.0;
/// Distance from the rose's centre to a far slot's glyph centre.
pub(crate) const FAR_GLYPH_RADIUS: f32 = 102.0;
/// Top of the readout when the rose has a far row: 14 pt below the band.
const FAR_READOUT_TOP: f32 = 138.0;
const _: () = assert!(FAR_IN > DISC && FAR_READOUT_TOP > FAR_OUT);

/// An armed far slot lets go this far inside `far_at` (72 pt at the default
/// 86), so the row does not flicker at the rim.
const FAR_LET_GO_INSIDE: f32 = 14.0;

/// Display kept clear around the rose when it is pulled in from an edge.
const EDGE_MARGIN: f32 = 8.0;
/// Room for the floating shadow between the rose and its click window's edge.
const SHADOW_MARGIN: f32 = 18.0;

/// An armed slot lets go this far inside the arm distance (13 pt at the
/// default 16), so coming back inside the hub's drawn ring is what lets go.
const LET_GO_INSIDE: f32 = 3.0;

/// A broken line mends, and arms again, only this far back inside its break
/// distance, so it does not flicker at the break.
const MEND_INSIDE: f32 = 12.0;

/// A point or offset in points, screen Y down.
pub(crate) type Pt = (f32, f32);

/// A rectangle in points: left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rect {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl Rect {
    pub(crate) const fn new(left: f32, top: f32, width: f32, height: f32) -> Self {
        Self {
            left,
            top,
            width,
            height,
        }
    }

    const fn right(self) -> f32 {
        self.left + self.width
    }

    const fn bottom(self) -> f32 {
        self.top + self.height
    }
}

/// Under this distance from the press point an armed slot lets go.
pub(crate) fn disarm_distance(lean: f32) -> f32 {
    lean - LET_GO_INSIDE
}

/// The slot whose 45° sector holds the direction `(dx, dy)`. Sectors are
/// centred on the compass points, so a boundary sits 22.5° either side of
/// each; a direction exactly on a boundary rounds away from east.
pub(crate) fn sector(dx: f32, dy: f32) -> ActionRingSlot {
    use ActionRingSlot as S;
    // Clockwise from east, because screen Y points down.
    const FROM_EAST: [ActionRingSlot; 8] = [
        S::Right,
        S::BottomRight,
        S::Bottom,
        S::BottomLeft,
        S::Left,
        S::TopLeft,
        S::Top,
        S::TopRight,
    ];
    let eighths = dy.atan2(dx) / std::f32::consts::FRAC_PI_4;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "atan2 / (π/4) lies in -4..=4, so the rounded value fits any integer"
    )]
    let index = eighths.round() as i32;
    FROM_EAST[usize::try_from(index.rem_euclid(8)).unwrap_or_default()]
}

/// Which slot the line arms, as the pointer moves: the sector rule with an
/// arm distance and a shorter let-go distance, and a break past the rose's
/// `break_at`. Sans-I/O; the overlay feeds it the pointer's offset from the
/// press point and plays the tick it reports.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Arming {
    rose: Rose,
    armed: Option<RingPick>,
    /// The line went past the break and has not come back [`MEND_INSIDE`]
    /// of it.
    broken: bool,
}

impl Arming {
    pub(crate) const fn new(rose: Rose) -> Self {
        Self {
            rose,
            armed: None,
            broken: false,
        }
    }

    /// The slot, and its row, armed now. Letting go runs it; with none,
    /// letting go closes the ring.
    pub(crate) const fn armed(self) -> Option<RingPick> {
        self.armed
    }

    /// The line is too long and has broken.
    pub(crate) const fn broken(self) -> bool {
        self.broken
    }

    /// Follow the pointer to `offset` from the press point. A sector whose
    /// slot is empty (`populated` says no for its near pick) arms nothing,
    /// and its far row arms only where `populated` holds its far pick.
    /// Returns the pick when this move armed a different slot or row than
    /// before, so the caller can tick once per new one.
    pub(crate) fn follow(
        &mut self,
        offset: Pt,
        populated: impl Fn(RingPick) -> bool,
    ) -> Option<RingPick> {
        let distance = offset.0.hypot(offset.1);
        self.broken = self.rose.break_at.is_some_and(|at| {
            if self.broken {
                distance >= at - MEND_INSIDE
            } else {
                distance > at
            }
        });
        let reach = if self.armed.is_some() {
            disarm_distance(self.rose.lean)
        } else {
            self.rose.lean
        };
        let slot = (!self.broken && distance >= reach)
            .then(|| sector(offset.0, offset.1))
            .filter(|slot| populated(RingPick::near(*slot)));
        let next = slot.map(|slot| {
            let far = self.rose.far_at.is_some_and(|at| {
                let rim = if self.armed == Some(RingPick::far(slot)) {
                    at - FAR_LET_GO_INSIDE
                } else {
                    at
                };
                distance > rim && populated(RingPick::far(slot))
            });
            if far {
                RingPick::far(slot)
            } else {
                RingPick::near(slot)
            }
        });
        let fresh = next.filter(|pick| self.armed != Some(*pick));
        self.armed = next;
        fresh
    }
}

/// The geometry of one rose: its hub, which is the arm distance, so the
/// line leaving the hub is the slot arming, how long the line may grow
/// before it breaks, and where its far row starts, when it has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rose {
    pub(crate) lean: f32,
    /// Past this distance from the press point the line breaks: nothing is
    /// armed, and letting go closes the ring. `None`, it never breaks.
    pub(crate) break_at: Option<f32>,
    /// Past this distance from the press point a slot's far slot arms.
    /// `None`: the ring has no far slots, and no far row is drawn.
    pub(crate) far_at: Option<f32>,
}

impl Rose {
    pub(crate) fn new(lean: u8, break_at: Option<u16>) -> Self {
        Self {
            lean: f32::from(lean),
            break_at: break_at.map(f32::from),
            far_at: None,
        }
    }

    /// This rose with a far row, whose slots arm past `far_at`.
    pub(crate) fn with_far_row(self, far_at: u16) -> Self {
        Self {
            far_at: Some(f32::from(far_at)),
            ..self
        }
    }

    /// Whether the rose draws a far row.
    pub(crate) const fn has_far_row(self) -> bool {
        self.far_at.is_some()
    }

    /// Top of the readout, from the rose's centre: below the far row when
    /// there is one, else below the disc.
    pub(crate) const fn readout_top(self) -> f32 {
        if self.has_far_row() {
            FAR_READOUT_TOP
        } else {
            READOUT_TOP
        }
    }

    /// The rose's outer radius: the far row's band, or the disc.
    const fn radius(self) -> f32 {
        if self.has_far_row() { FAR_OUT } else { DISC }
    }

    /// Radius of the hub drawn at the disc's centre.
    pub(crate) const fn hub(self) -> f32 {
        self.lean
    }

    /// Centre of `slot`'s glyph, from the rose's centre.
    pub(crate) fn slot_centre(slot: ActionRingSlot) -> Pt {
        let (x, y) = slot.unit_offset();
        (x * WEDGE_GLYPH_RADIUS, y * WEDGE_GLYPH_RADIUS)
    }

    /// Centre of `slot`'s far glyph, from the rose's centre.
    pub(crate) fn far_slot_centre(slot: ActionRingSlot) -> Pt {
        let (x, y) = slot.unit_offset();
        (x * FAR_GLYPH_RADIUS, y * FAR_GLYPH_RADIUS)
    }

    /// Everything the rose draws, from its centre: the disc, the far row
    /// when it has one, and the readout.
    pub(crate) fn extent(self) -> Rect {
        let radius = self.radius();
        let half = radius.max(READOUT_W / 2.0);
        Rect::new(
            -half,
            -radius,
            2.0 * half,
            self.readout_top() + READOUT_H + radius,
        )
    }

    /// Where to draw the rose's centre for a press at `press` on a display of
    /// `display` size: the press point itself, pulled in only as far as it
    /// takes to keep the whole rose on the display.
    pub(crate) fn centre_on(self, press: Pt, display: (f32, f32)) -> Pt {
        let extent = self.extent();
        let fit = |at: f32, low: f32, high: f32, size: f32| {
            let min = EDGE_MARGIN - low;
            let max = size - EDGE_MARGIN - high;
            if min > max {
                size / 2.0
            } else {
                at.clamp(min, max)
            }
        };
        (
            fit(press.0, extent.left, extent.right(), display.0),
            fit(press.1, extent.top, extent.bottom(), display.1),
        )
    }

    /// The window a rose left open for a click needs, from the rose's centre:
    /// the rose and room for its shadow.
    pub(crate) fn click_window(self) -> Rect {
        let extent = self.extent();
        Rect::new(
            extent.left - SHADOW_MARGIN,
            extent.top - SHADOW_MARGIN,
            extent.width + 2.0 * SHADOW_MARGIN,
            extent.height + 2.0 * SHADOW_MARGIN,
        )
    }

    /// Whether `point` (from the rose's centre) is in the hub.
    pub(crate) fn in_hub(self, point: Pt) -> bool {
        point.0.hypot(point.1) < self.hub()
    }

    /// The slot a click at `point` (from the rose's centre) lands on, if any
    /// populated one: a wedge of the disc, or a far slot in the band. The
    /// hub, the gap between disc and band, and everything beyond land on
    /// none.
    pub(crate) fn slot_at(
        self,
        point: Pt,
        populated: impl Fn(RingPick) -> bool,
    ) -> Option<RingPick> {
        let distance = point.0.hypot(point.1);
        let row = if (self.hub()..=DISC).contains(&distance) {
            RingRow::Near
        } else if self.has_far_row() && (FAR_IN..=FAR_OUT).contains(&distance) {
            RingRow::Far
        } else {
            return None;
        };
        let pick = RingPick {
            slot: sector(point.0, point.1),
            row,
        };
        populated(pick).then_some(pick)
    }
}

/// Where `window` (a rectangle relative to the rose's centre) lands on a
/// display of `display` size when the centre is at `centre`: shifted back
/// onto the display if it would hang off an edge.
pub(crate) fn window_on_display(window: Rect, centre: Pt, display: (f32, f32)) -> Rect {
    let fit = |start: f32, size: f32, room: f32| start.clamp(0.0, (room - size).max(0.0));
    Rect::new(
        fit(centre.0 + window.left, window.width, display.0),
        fit(centre.1 + window.top, window.height, display.1),
        window.width,
        window.height,
    )
}
