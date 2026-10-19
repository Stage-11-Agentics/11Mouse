//! The sheet row the pointer panels share for a value set on a slider.

use gpui::{AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px};
use gpui_component::{h_flex, v_flex};

use crate::ui::dsm;
use crate::ui::theme::{Palette, Typography as _};

/// Height of the slider band: room for the 24 px slider and for the 28 px
/// status or retry line that stands in for it, so swapping one for the other
/// moves nothing.
const SLIDER_BAND_H: f32 = 28.;
/// Box reserved for a slider's readout: five mono digits.
const READOUT_W: f32 = 44.;

/// Whether a slider row can be adjusted right now.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RowState {
    /// The slider is live.
    Adjustable,
    /// Nothing to move yet (or in this mode): the row reads in the frozen
    /// colour and keeps its shape.
    Frozen,
}

impl RowState {
    /// [`Self::Adjustable`] when `adjustable`, [`Self::Frozen`] otherwise.
    pub(super) const fn when(adjustable: bool) -> Self {
        if adjustable {
            Self::Adjustable
        } else {
            Self::Frozen
        }
    }
}

/// A ruled row for a value set on a slider: the label and the value's mono
/// readout on one line, the slider band under them, an optional note under
/// that, and a hairline. A row that cannot be adjusted right now reads in the
/// frozen colour and keeps its shape.
pub(super) fn readout_row(
    label: impl Into<SharedString>,
    value: impl Into<SharedString>,
    state: RowState,
    control: impl IntoElement,
    note: Option<AnyElement>,
    pal: Palette,
) -> gpui::Div {
    let ink = match state {
        RowState::Adjustable => pal.text_primary,
        RowState::Frozen => pal.text_dim,
    };
    v_flex()
        .w_full()
        .child(
            v_flex()
                .w_full()
                .gap(px(8.))
                .py(px(14.))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .min_w_0()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ink)
                                .child(label.into()),
                        )
                        .child(dsm::readout(value, px(READOUT_W), pal).text_color(ink)),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(SLIDER_BAND_H))
                        .flex()
                        .items_center()
                        .child(div().w_full().child(control)),
                )
                .children(note),
        )
        .child(dsm::rule_soft(pal))
}

/// The flat 1 px rule that stands in for a slider that cannot be moved.
pub(super) fn frozen_track(pal: Palette) -> gpui::Div {
    div().w_full().h(px(1.)).bg(pal.border)
}
