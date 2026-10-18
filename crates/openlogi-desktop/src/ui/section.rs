//! The small label that heads a group inside a panel or popover.
//!
//! The action picker, the Actions Ring editor, the function-row list, and the
//! camera, pointer and lighting panels all want the same thing: one line naming
//! the group below it, a clear step down from the zone label above it. This
//! module is the single rendering of that line: under Datasheet Mono it is a
//! mono uppercase placard in the meta colour ([`crate::ui::dsm::mono_label`]).
//! The helper fixes the *type*; it returns a [`Div`] so each caller still
//! places it: a popover list insets its heading to match its rows, a panel
//! lets it sit flush.

use gpui::{Div, SharedString};

use crate::ui::dsm;
use crate::ui::theme::Palette;

/// A group heading inside a panel or popover. The text is pre-localized by the
/// caller; the sheet casing (uppercase) is applied here.
pub fn section_label(label: impl Into<SharedString>, pal: Palette) -> Div {
    dsm::mono_label(label, pal)
}
