//! Datasheet Mono's sheet grammar as reusable pieces: rules, mono labels,
//! status squares, zone labels, title blocks, ruled rows, readouts, segmented
//! controls, and the one flourish — hover brackets.
//!
//! The spec is `aesthetics/datasheet-mono/AESTHETIC.md`; the overlay's ring is
//! the in-repo reference for the brackets and the readout. Everything here is
//! pure paint over the [`Palette`]: no app state, no I/O.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, InteractiveElement, IntoElement, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement as _, Styled, Window, div, prelude::FluentBuilder as _,
    px,
};
use gpui_base::Button as BaseButton;
use gpui_component::{h_flex, v_flex};

use super::theme::{self, Palette, SelectableStyle as _, StatusMark, Typography as _};

/// Hover brackets: four L marks drawn outside a box's corners, a small gap
/// clear of the edges. Stroke 1.5 pt in ink at about 0.78. The same numbers
/// as the overlay's ring cells.
const BRACKET_GAP: f32 = 2.5;
const BRACKET_ARM: f32 = 8.0;
const BRACKET_STROKE: f32 = 1.5;
/// Edge of a status square.
const STATUS_SQUARE: f32 = 6.0;
/// Edge of the lettered square that heads a zone.
const ZONE_SQUARE: f32 = 16.0;

/// A 1 px section rule across its container.
pub fn rule(pal: Palette) -> Div {
    div().w_full().h(px(1.)).flex_none().bg(pal.border)
}

/// A 1 px hairline between rows, quieter than [`rule`].
pub fn rule_soft(pal: Palette) -> Div {
    div().w_full().h(px(1.)).flex_none().bg(pal.rule_soft)
}

/// Uppercase the text of a label. GPUI has no text-transform, and the catalog
/// strings are English, so the sheet casing is applied here, once.
fn uppercase(text: impl Into<SharedString>) -> SharedString {
    text.into().to_uppercase().into()
}

/// A mono uppercase label in the meta colour: a placard, a zone name, a table
/// header, a count. The text is uppercased here.
pub fn mono_label(text: impl Into<SharedString>, pal: Palette) -> Div {
    div()
        .text_placard()
        .text_color(pal.text_muted)
        .whitespace_nowrap()
        .child(uppercase(text))
}

/// [`mono_label`] in the primary text colour, for a value rather than a name.
pub fn mono_value(text: impl Into<SharedString>, pal: Palette) -> Div {
    div()
        .text_placard()
        .text_color(pal.text_primary)
        .whitespace_nowrap()
        .child(uppercase(text))
}

/// A status square: filled ink for on, filled orange for live, an outline for
/// off. Always sits beside a word ([`status`]).
pub fn status_square(mark: StatusMark, pal: Palette) -> Div {
    let square = div().flex_none().size(px(STATUS_SQUARE));
    match pal.status_fill(mark) {
        Some(fill) => square.bg(fill),
        None => square.border_1().border_color(pal.text_dim),
    }
}

/// A status square and its word: `■ CONNECTED`, `□ OFFLINE`. The word is
/// uppercased here; an off state reads in the meta colour.
pub fn status(mark: StatusMark, word: impl Into<SharedString>, pal: Palette) -> Div {
    let color = match mark {
        StatusMark::On | StatusMark::Live => pal.text_primary,
        StatusMark::Off => pal.text_muted,
    };
    h_flex()
        .items_center()
        .gap(px(7.))
        .child(status_square(mark, pal))
        .child(
            div()
                .text_placard()
                .text_color(color)
                .whitespace_nowrap()
                .child(uppercase(word)),
        )
}

/// A zone label: a lettered (or numbered) inverted square, the section name
/// in mono uppercase, and a 1 px rule running to the edge of the container.
pub fn zone_label(
    index: impl Into<SharedString>,
    name: impl Into<SharedString>,
    pal: Palette,
) -> Div {
    h_flex()
        .w_full()
        .items_center()
        .gap(px(10.))
        .child(
            div()
                .flex_none()
                .size(px(ZONE_SQUARE))
                .flex()
                .items_center()
                .justify_center()
                .bg(pal.inv_bg)
                .text_color(pal.inv_fg)
                .text_placard()
                .child(uppercase(index)),
        )
        .child(mono_value(name, pal))
        .child(div().flex_1().h(px(1.)).bg(pal.border))
}

/// The title block that heads a sheet: a mono placard (`01 / CONFIGURE`), the
/// title, an optional one-line lede, and a rule.
pub fn title_block(
    placard: impl Into<SharedString>,
    title: impl Into<SharedString>,
    lede: Option<SharedString>,
    pal: Palette,
) -> Div {
    v_flex()
        .w_full()
        .gap(px(4.))
        .child(mono_label(placard, pal))
        .child(div().text_title().text_color(pal.text_primary).child(title.into()))
        .when_some(lede, |block, lede| {
            block.child(div().text_body().text_color(pal.text_muted).child(lede))
        })
        .child(div().pt(px(12.)).w_full().child(rule(pal)))
}

/// A readout: mono semibold, right-aligned in a box reserved for the widest
/// value (`min_w`), so the number changes in place and nothing beside it
/// moves.
pub fn readout(text: impl Into<SharedString>, min_w: Pixels, pal: Palette) -> Div {
    div()
        .flex_none()
        .min_w(min_w)
        .text_right()
        .text_readout()
        .text_color(pal.text_primary)
        .whitespace_nowrap()
        .child(text.into())
}

/// Wrap `inner` so that four L brackets appear outside its corners while the
/// pointer is over it, and nowhere else. Pure paint: the brackets never change
/// layout or hit testing, and the inner element keeps its own handlers.
///
/// `group` must be unique per bracketed thing; GPUI shows a group's hover
/// style whenever the pointer is over *any* member of the group, so two
/// elements sharing a name would bracket together. Brackets sit outside the
/// box, so a full-width row must be inset from its container by at least
/// 4 px for them to fit.
pub fn bracketed(group: impl Into<SharedString>, pal: Palette, inner: impl IntoElement) -> Div {
    let group = group.into();
    let near = px(-(BRACKET_GAP + BRACKET_STROKE));
    let (arm, stroke) = (px(BRACKET_ARM), px(BRACKET_STROKE));
    let bar = |group: &SharedString| {
        div()
            .absolute()
            .bg(pal.bracket_ink)
            .opacity(0.)
            .group_hover(group.clone(), |style| style.opacity(1.))
    };
    div()
        .group(group.clone())
        .relative()
        .flex()
        .child(inner)
        // Top-left.
        .child(bar(&group).left(near).top(near).w(arm).h(stroke))
        .child(bar(&group).left(near).top(near).w(stroke).h(arm))
        // Top-right.
        .child(bar(&group).right(near).top(near).w(arm).h(stroke))
        .child(bar(&group).right(near).top(near).w(stroke).h(arm))
        // Bottom-left.
        .child(bar(&group).left(near).bottom(near).w(arm).h(stroke))
        .child(bar(&group).left(near).bottom(near).w(stroke).h(arm))
        // Bottom-right.
        .child(bar(&group).right(near).bottom(near).w(arm).h(stroke))
        .child(bar(&group).right(near).bottom(near).w(stroke).h(arm))
}

/// A segmented control of fixed-width cells with 1 px shared edges. The
/// selected cell is inverted; the others take brackets on hover. Labels are
/// set in mono uppercase, so the cells read as a row of placards.
pub fn segmented(
    id: impl Into<SharedString>,
    cell_w: Pixels,
    cells: Vec<(SharedString, bool)>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
    pal: Palette,
) -> Div {
    let id: SharedString = id.into();
    let on_pick: Rc<dyn Fn(usize, &mut Window, &mut App)> = Rc::new(on_pick);
    h_flex()
        .flex_none()
        .items_stretch()
        .children(cells.into_iter().enumerate().map(|(index, (label, selected))| {
            let on_pick = on_pick.clone();
            let group = SharedString::from(format!("segment:{id}:{index}"));
            let cell = BaseButton::new((id.clone(), index))
                .accessibility_label(label.clone())
                .aria_selected(selected)
                .selected(selected)
                .flex()
                .items_center()
                .justify_center()
                .w(cell_w)
                .h(px(theme::CONTROL_H))
                .border_t_1()
                .border_b_1()
                .border_r_1()
                .when(index == 0, gpui::Styled::border_l_1)
                .border_color(pal.border)
                .bg(pal.page)
                .text_placard()
                .text_color(pal.text_primary)
                .selected_fill(selected, pal)
                .cursor_pointer()
                .child(uppercase(label))
                .on_click(move |_, window, cx| on_pick(index, window, cx));
            bracketed(group, pal, cell)
        }))
}

/// A ruled settings row: label and help on the left, the control right-aligned,
/// a hairline under it. The label is grotesk medium; the help is a caption in
/// the meta colour. Rows stack with no gap so the hairlines read as a table.
pub fn sheet_row(
    label: impl Into<SharedString>,
    help: Option<SharedString>,
    control: impl IntoElement,
    pal: Palette,
) -> Div {
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_4()
                .py(px(14.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_body()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(pal.text_primary)
                                .child(label.into()),
                        )
                        .when_some(help, |column, help| {
                            column.child(
                                div()
                                    .text_caption()
                                    .text_color(pal.text_muted)
                                    .child(help),
                            )
                        }),
                )
                .child(div().flex_none().child(control)),
        )
        .child(rule_soft(pal))
}

/// A ruled row whose control stacks under the label instead of sitting
/// beside it, for wide controls (a grid of cards, a long segmented control).
pub fn sheet_row_stacked(
    label: impl Into<SharedString>,
    help: Option<SharedString>,
    control: impl IntoElement,
    pal: Palette,
) -> Div {
    v_flex()
        .w_full()
        .child(
            v_flex()
                .w_full()
                .gap(px(12.))
                .py(px(14.))
                .child(
                    v_flex()
                        .w_full()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_body()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(pal.text_primary)
                                .child(label.into()),
                        )
                        .when_some(help, |column, help| {
                            column.child(
                                div()
                                    .text_caption()
                                    .text_color(pal.text_muted)
                                    .child(help),
                            )
                        }),
                )
                .child(div().w_full().child(control)),
        )
        .child(rule_soft(pal))
}

/// A row of a ruled table of facts: a mono uppercase key on the left, the
/// value on the right, a hairline under it.
pub fn fact_row(
    key: impl Into<SharedString>,
    value: impl IntoElement,
    pal: Palette,
) -> Div {
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap_4()
                .py(px(9.))
                .child(mono_label(key, pal))
                .child(
                    div()
                        .min_w_0()
                        .text_right()
                        .text_body()
                        .text_color(pal.text_primary)
                        .child(value),
                ),
        )
        .child(rule_soft(pal))
}

/// A meter: a row of small square cells. Filled cells in ink, the live one in
/// orange, the rest outlined. A level meter of 16, a readiness meter of 3.
pub fn meter(count: usize, filled: usize, live: Option<usize>, cell: Pixels, pal: Palette) -> Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .children((0..count).map(|index| {
            let square = div().flex_none().size(cell);
            if live == Some(index) {
                square.bg(theme::accent())
            } else if index < filled {
                square.bg(pal.ink)
            } else {
                square.border_1().border_color(pal.text_dim)
            }
        }))
}

/// A boxed element: the plain 1 px edge every ruled surface shares.
pub fn edged(inner: impl IntoElement, pal: Palette) -> Div {
    div().border_1().border_color(pal.border).child(inner)
}

/// Build an [`AnyElement`] list from a status word pair for callers that keep
/// a fixed row count: an absent value is drawn as `—` rather than removing
/// the row, so nothing jumps.
pub fn dash_if_none(value: Option<SharedString>) -> SharedString {
    value.unwrap_or_else(|| "—".into())
}

/// Wrap any element so it can be passed where an [`AnyElement`] is wanted.
pub fn any(element: impl IntoElement) -> AnyElement {
    element.into_any_element()
}
