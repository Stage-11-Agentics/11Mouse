//! The sheet grammar every Settings page shares: a lede for the title block
//! and lettered zones of ruled rows, built on [`crate::ui::dsm`].

use gpui::{AnyElement, Div, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::v_flex;

use crate::ui::dsm;
use crate::ui::theme::{Palette, Typography as _};

/// Gap between a zone's label and its first row.
const ZONE_LABEL_GAP: f32 = 6.;

/// One Settings page as the shell draws it: the lede under the page title and
/// the page's zones, lettered A, B, C in the order they are added.
pub(super) struct Sheet {
    pub(super) lede: SharedString,
    pub(super) zones: Vec<AnyElement>,
}

impl Sheet {
    pub(super) fn new(lede: impl Into<SharedString>) -> Self {
        Self {
            lede: lede.into(),
            zones: Vec::new(),
        }
    }

    /// Append a zone: the next letter, `name` in mono uppercase with a rule
    /// running to the edge, and `body` (usually [`rows`]) under it.
    #[must_use]
    pub(super) fn zone(
        mut self,
        name: impl Into<SharedString>,
        body: impl IntoElement,
        pal: Palette,
    ) -> Self {
        let letter = zone_letter(self.zones.len());
        self.zones.push(
            v_flex()
                .w_full()
                .gap(px(ZONE_LABEL_GAP))
                .child(dsm::zone_label(letter, name, pal))
                .child(body)
                .into_any_element(),
        );
        self
    }

    /// Append a free element after the zones (a closing caption).
    #[must_use]
    pub(super) fn child(mut self, element: impl IntoElement) -> Self {
        self.zones.push(element.into_any_element());
        self
    }
}

/// The letter that heads the `index`-th zone: A, B, C, … Z, then wraps.
fn zone_letter(index: usize) -> SharedString {
    let offset = u8::try_from(index % 26).unwrap_or_default();
    char::from(b'A' + offset).to_string().into()
}

/// The column of rows inside a zone. Rows bring their own hairlines.
pub(super) fn rows() -> Div {
    v_flex().w_full()
}

/// Help or body copy: grotesk 13 in the meta colour.
pub(super) fn caption(text: impl Into<SharedString>, pal: Palette) -> Div {
    div()
        .text_caption()
        .text_color(pal.text_muted)
        .child(text.into())
}

/// Wrap a choice in hover brackets unless it is the chosen one: the chosen
/// card is already inverted, and a thing that inverts and brackets at once
/// says two things. Both arms keep the same flex wrapper, so choosing a card
/// never moves it.
pub(super) fn bracket_unless_selected(
    selected: bool,
    group: impl Into<SharedString>,
    pal: Palette,
    inner: impl IntoElement,
) -> Div {
    if selected {
        div().relative().flex().child(inner)
    } else {
        dsm::bracketed(group, pal, inner)
    }
}

#[cfg(test)]
mod tests {
    use super::zone_letter;

    #[test]
    fn zones_are_lettered_in_order_and_wrap_after_z() {
        assert_eq!(zone_letter(0), "A");
        assert_eq!(zone_letter(2), "C");
        assert_eq!(zone_letter(25), "Z");
        assert_eq!(zone_letter(26), "A");
    }
}
