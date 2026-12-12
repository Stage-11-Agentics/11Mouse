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
    armed: Option<ActionRingSlot>,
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

    /// The slot armed now. Letting go runs it; with none, letting go closes
    /// the ring.
    pub(crate) const fn armed(self) -> Option<ActionRingSlot> {
        self.armed
    }

    /// The line is too long and has broken.
    pub(crate) const fn broken(self) -> bool {
        self.broken
    }

    /// Follow the pointer to `offset` from the press point. A sector whose
    /// slot is empty (`populated` says no) arms nothing. Returns the slot
    /// when this move armed a different one than before, so the caller can
    /// tick once per new slot.
    pub(crate) fn follow(
        &mut self,
        offset: Pt,
        populated: impl Fn(ActionRingSlot) -> bool,
    ) -> Option<ActionRingSlot> {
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
        let next = (!self.broken && distance >= reach)
            .then(|| sector(offset.0, offset.1))
            .filter(|slot| populated(*slot));
        let fresh = next.filter(|slot| self.armed != Some(*slot));
        self.armed = next;
        fresh
    }
}

/// The geometry of one rose: its hub, which is the arm distance, so the
/// line leaving the hub is the slot arming, and how long the line may grow
/// before it breaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rose {
    pub(crate) lean: f32,
    /// Past this distance from the press point the line breaks: nothing is
    /// armed, and letting go closes the ring. `None`, it never breaks.
    pub(crate) break_at: Option<f32>,
}

impl Rose {
    pub(crate) fn new(lean: u8, break_at: Option<u16>) -> Self {
        Self {
            lean: f32::from(lean),
            break_at: break_at.map(f32::from),
        }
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

    /// Everything the rose draws, from its centre: the disc and the readout.
    pub(crate) fn extent() -> Rect {
        let half = DISC.max(READOUT_W / 2.0);
        Rect::new(-half, -DISC, 2.0 * half, READOUT_TOP + READOUT_H + DISC)
    }

    /// Where to draw the rose's centre for a press at `press` on a display of
    /// `display` size: the press point itself, pulled in only as far as it
    /// takes to keep the whole rose on the display.
    pub(crate) fn centre_on(press: Pt, display: (f32, f32)) -> Pt {
        let extent = Self::extent();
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
    pub(crate) fn click_window() -> Rect {
        let extent = Self::extent();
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
    /// populated one. The hub and everything outside the disc land on none.
    pub(crate) fn slot_at(
        self,
        point: Pt,
        populated: impl Fn(ActionRingSlot) -> bool,
    ) -> Option<ActionRingSlot> {
        (self.hub()..=DISC)
            .contains(&point.0.hypot(point.1))
            .then(|| sector(point.0, point.1))
            .filter(|slot| populated(*slot))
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
