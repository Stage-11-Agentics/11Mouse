//! Status and retry lines for lazily loaded device settings.
//!
//! The DPI and SmartShift panels both resolve their device state in the
//! background and surface the same handful of non-`Ready` states — "reading…",
//! "offline", "unsupported", and a clickable "retry". This module is the single
//! rendering of those rows so they read identically across panels; only the
//! retry action differs, injected by the caller.

use gpui::{App, ElementId, InteractiveElement as _, ParentElement, SharedString, Styled, div, px};
use gpui_base::Button as BaseButton;

use crate::ui::dsm;
use crate::ui::theme::{Palette, StatusMark, Typography as _};

/// Fixed height for a status / retry row, so swapping a slider out for a status
/// message (or back) doesn't make the panel jump.
const ROW_H: f32 = 28.;

/// A muted, non-interactive status line — "Reading…", "offline", "unsupported".
/// The text is pre-localized by the caller (panels hold their own `tr!` keys).
pub fn status_line(text: impl Into<SharedString>, pal: Palette) -> gpui::Div {
    div()
        .h(px(ROW_H))
        .flex()
        .items_center()
        .text_caption()
        .text_color(pal.text_muted)
        .child(text.into())
}

/// A failed read that re-arms on click: an orange square and the message in
/// mono (a failure is the one thing in the panel that needs the user), with
/// brackets under the pointer. `on_retry` runs the panel's query retry — the
/// only recovery path when the gallery holds a single device, where
/// re-selecting is a no-op.
pub fn retry_line(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    pal: Palette,
    on_retry: impl Fn(&mut App) + 'static,
) -> gpui::Div {
    let id = id.into();
    let text = text.into();
    dsm::bracketed(
        format!("retry-line:{id:?}"),
        pal,
        BaseButton::new(id)
            .accessibility_label(text.clone())
            .h(px(ROW_H))
            .px_1()
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(pal.ink))
            .child(dsm::status(StatusMark::Live, text, pal))
            .on_click(move |_event, _window, cx| on_retry(cx)),
    )
}
