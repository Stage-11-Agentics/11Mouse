//! Canvas-painted leader lines from each hotspot to its side-label anchor:
//! the 1 px leader of an engineering-drawing callout.
//!
//! Each polyline is hotspot-centre → short horizontal stub → diagonal to the
//! label anchor. Every leader stays 1 px with square ends; only its colour
//! carries the callout's [`Tone`]: dim at rest so every mapping stays
//! readable, ink while the control is hovered or selected, orange while it is
//! physically pressed.

use gpui::{Bounds, Hsla, PathBuilder, Pixels, Point, Window, point, px};

use super::hotspots::{CalloutFocus, Hotspot, MouseControlId, Tone};
use crate::ui::theme::{self, Palette};

/// Every leader is a 1 px line, whatever its tone.
const LEADER_W: f32 = 1.;

/// Length of the horizontal stub before turning toward the label.
/// Kept small enough to fit inside the gap between mouse and card so
/// the diagonal doesn't start inside the card.
const STUB: f32 = 10.;

/// Which side of the mouse a label sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct Label {
    pub(crate) id: MouseControlId,
    pub side: Side,
    /// Y of the label anchor, in mouse-canvas coords (i.e. relative to the
    /// canvas's top-left, not the mouse silhouette's top-left).
    pub y: f32,
}

/// Geometry the view supplies once per render. `mouse_origin` is the
/// silhouette's top-left in *canvas-local* coords; `card_edge_inset` is
/// how far the card's inner edge sits from the mouse silhouette's
/// matching side (symmetric across left / right since the gutter is the
/// same width on either side). Bundled into a struct so [`paint`] and
/// [`paint_one`] don't trip clippy's argument-count limit.
#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    pub mouse_origin: Point<Pixels>,
    pub mouse_w: f32,
    pub card_edge_inset: f32,
}

/// The colour a leader is drawn in for `tone`.
pub(crate) fn leader_color(tone: Tone, pal: Palette) -> Hsla {
    match tone {
        Tone::Rest => pal.text_dim,
        Tone::Lit => pal.ink,
        Tone::Live => theme::accent(),
    }
}

/// Paint every leader line. Hotspot coords are mouse-local; label `y`
/// is canvas-local. Everything is converted to window-absolute before
/// being handed to `PathBuilder` — `paint_path` expects absolute coords
/// and there is no implicit canvas-to-window transform. Resting leaders go
/// down first so a lit or live one is never drawn under a crossing.
pub(crate) fn paint(
    canvas_bounds: Bounds<Pixels>,
    geometry: Geometry,
    hotspots: &[Hotspot],
    labels: &[Label],
    focus: CalloutFocus,
    pal: Palette,
    window: &mut Window,
) {
    let mut leaders: Vec<(Tone, Hotspot, Label)> = labels
        .iter()
        .filter_map(|label| {
            let hotspot = hotspots.iter().find(|h| h.id == label.id)?;
            Some((focus.tone(label.id), *hotspot, *label))
        })
        .collect();
    leaders.sort_by_key(|(tone, _, _)| *tone);
    for (tone, hotspot, label) in leaders {
        paint_one(
            canvas_bounds.origin,
            geometry,
            hotspot,
            label,
            leader_color(tone, pal),
            window,
        );
    }
}

fn paint_one(
    canvas_screen_origin: Point<Pixels>,
    geometry: Geometry,
    hotspot: Hotspot,
    label: Label,
    color: Hsla,
    window: &mut Window,
) {
    let Geometry {
        mouse_origin: mouse_origin_local,
        mouse_w,
        card_edge_inset,
    } = geometry;
    // Mouse silhouette's top-left in window-absolute coords. Every other
    // coordinate is derived from this so we don't accidentally mix
    // coordinate systems again.
    let mouse_screen = canvas_screen_origin + mouse_origin_local;

    let (hx, hy) = hotspot.center();
    let hotspot_centre = mouse_screen + point(px(hx), px(hy));

    // Stub ends inside the gutter; anchor lands flush with the card's
    // mouse-facing edge so the diagonal touches the card without
    // overshooting through the text.
    let (stub_x, anchor_x) = match label.side {
        Side::Left => (
            mouse_screen.x - px(STUB),
            mouse_screen.x - px(card_edge_inset),
        ),
        Side::Right => (
            mouse_screen.x + px(mouse_w) + px(STUB),
            mouse_screen.x + px(mouse_w) + px(card_edge_inset),
        ),
    };
    let stub = Point {
        x: stub_x,
        y: hotspot_centre.y,
    };
    let anchor = Point {
        x: anchor_x,
        y: mouse_screen.y + px(label.y),
    };

    let mut path = PathBuilder::stroke(px(LEADER_W));
    path.move_to(hotspot_centre);
    path.line_to(stub);
    path.line_to(anchor);

    if let Ok(built) = path.build() {
        window.paint_path(built, color);
    }
}
