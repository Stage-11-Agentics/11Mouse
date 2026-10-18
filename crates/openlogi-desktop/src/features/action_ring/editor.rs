//! Categorized action, shortcut, path, and icon editor for one ring slot.

use gpui::{
    App, ClickEvent, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled, Window, div,
    prelude::FluentBuilder as _, px, svg,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    Selectable as _, h_flex, input::InputState, scroll::ScrollableElement as _, tooltip::Tooltip,
    v_flex,
};
use openlogi_core::binding::{
    Action, ActionRingEntry, ActionRingIcon, ActionRingSlot, ApplicationTarget, Category, KeyCombo,
    RingAction,
};
use openlogi_ui::ring_keypad::compass;

use super::action_icons::action_icon_path;
use crate::features::binding_editor::{editor_section, row_glyph, selected_mark};
use crate::state::AppState;
use crate::ui::action::localized_action_label;
use crate::ui::components::{MenuRow, control_button, control_input};
use crate::ui::dsm;
use crate::ui::theme::{Palette, Typography as _};

/// Edge of one square cell in the icon picker.
const ICON_CELL: f32 = 32.0;

pub(super) fn action_library(
    slot: ActionRingSlot,
    current: Option<&ActionRingEntry>,
    application_input: &Entity<InputState>,
    shortcut_input: &Entity<InputState>,
    library_scroll: &ScrollHandle,
    pal: Palette,
) -> impl IntoElement {
    let current_action = current.map(ActionRingEntry::action).cloned();
    let current_label = current_action
        .as_ref()
        .map_or_else(|| tr!("action_ring.empty_slot"), localized_action_label);

    v_flex()
        .flex_1()
        .min_w(px(280.0))
        .max_w(px(320.0))
        .h(px(420.0))
        .overflow_hidden()
        .border_1()
        .border_color(pal.border)
        .bg(pal.panel)
        .child(
            v_flex()
                .flex_none()
                .gap_1()
                .border_b_1()
                .border_color(pal.border)
                .p_3()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        // The slot being edited, by its keypad position.
                        .child(dsm::mono_label(
                            format!("{} {}", tr!("device.slot"), compass(slot)),
                            pal,
                        ))
                        .child(dsm::bracketed(
                            "ring-clear-slot",
                            pal,
                            control_button("ring-clear-slot")
                                .label(tr!("action_ring.clear_slot"))
                                .on_click(move |_, _, cx| commit_slot(slot, None, cx)),
                        )),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .text_color(pal.text_primary)
                        .child(current_label),
                ),
        )
        .child(action_rows_scroller(
            v_flex()
                .p_1p5()
                .when_some(current_action.as_ref(), |library, action| {
                    library.child(icon_editor(
                        slot,
                        action,
                        current.and_then(ActionRingEntry::custom_icon),
                        pal,
                    ))
                })
                .child(shortcut_editor(slot, shortcut_input, pal))
                .child(path_editor(slot, application_input, pal))
                .children(action_sections(slot, current_action.as_ref(), pal)),
            library_scroll,
        ))
}

fn action_rows_scroller(content: impl IntoElement, scroll: &ScrollHandle) -> impl IntoElement {
    div()
        .id("ring-action-library")
        .flex_1()
        .min_h_0()
        .track_scroll(scroll)
        .overflow_y_scroll()
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .vertical_scrollbar(scroll)
        .child(content)
}

fn icon_editor(
    slot: ActionRingSlot,
    action: &Action,
    current: Option<ActionRingIcon>,
    pal: Palette,
) -> impl IntoElement {
    let default = icon_cell(
        IconCell {
            id: "ring-default-icon".into(),
            group: "ring-icon:default".into(),
            path: action_icon_path(action),
            label: tr!("action_ring.use_action_icon"),
            selected: current.is_none(),
        },
        move |_, _, cx| commit_icon(slot, None, cx),
        pal,
    );

    v_flex()
        .gap_1()
        .child(editor_section(tr!("action_ring.icon"), pal))
        .child(
            // Gaps wide enough for a hovered cell's brackets to clear its
            // neighbours, and a pad so the edge cells' brackets stay inside.
            h_flex().flex_wrap().gap_2().p_1().child(default).children(
                ActionRingIcon::ALL
                    .into_iter()
                    .enumerate()
                    .map(move |(index, icon)| {
                        icon_cell(
                            IconCell {
                                id: ("ring-custom-icon", index).into(),
                                group: format!("ring-icon:{index}").into(),
                                path: icon.asset_path(),
                                label: tr!(icon.translation_key()),
                                selected: current == Some(icon),
                            },
                            move |_, _, cx| commit_icon(slot, Some(icon), cx),
                            pal,
                        )
                    }),
            ),
        )
}

/// What one icon-picker cell shows.
struct IconCell {
    id: ElementId,
    /// Unique per cell: the bracket hover group.
    group: SharedString,
    path: &'static str,
    label: SharedString,
    selected: bool,
}

/// A square icon-picker cell: the glyph on a chip, inverted when it is the
/// slot's icon, bracketed under the pointer.
fn icon_cell(
    cell: IconCell,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    pal: Palette,
) -> impl IntoElement {
    let IconCell {
        id,
        group,
        path,
        label,
        selected,
    } = cell;
    let (fill, ink) = if selected {
        (pal.inv_bg, pal.inv_fg)
    } else {
        (pal.control, pal.text_primary)
    };
    let tooltip_label = label.clone();
    dsm::bracketed(
        group,
        pal,
        BaseButton::new(id)
            .selected(selected)
            .aria_selected(selected)
            .accessibility_label(label)
            .size(px(ICON_CELL))
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .border_color(fill)
            .bg(fill)
            .cursor_pointer()
            .tooltip(move |window, cx| Tooltip::new(tooltip_label.clone()).build(window, cx))
            .focus_visible(move |cell| cell.border_color(pal.ink))
            .child(svg().path(path).size_4().flex_none().text_color(ink))
            .on_click(on_click),
    )
}

fn shortcut_editor(
    slot: ActionRingSlot,
    input: &Entity<InputState>,
    pal: Palette,
) -> impl IntoElement {
    let submit_input = input.clone();
    v_flex()
        .gap_1()
        .child(editor_section(tr!("action_ring.custom_shortcut"), pal))
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(control_input(input).cleanable(true)),
                )
                .child(dsm::bracketed(
                    "ring-add-shortcut",
                    pal,
                    control_button("ring-add-shortcut")
                        .label(tr!("common.add"))
                        .on_click(move |_, _, cx| {
                            let shortcut = submit_input.read(cx).value().to_string();
                            if let Ok(combo) = shortcut.parse::<KeyCombo>() {
                                commit_action(slot, Action::CustomShortcut(combo), cx);
                            }
                        }),
                )),
        )
}

fn path_editor(slot: ActionRingSlot, input: &Entity<InputState>, pal: Palette) -> impl IntoElement {
    let submit_input = input.clone();
    v_flex()
        .gap_1()
        .child(editor_section(
            tr!("action_ring.open_application_or_folder"),
            pal,
        ))
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(control_input(input).cleanable(true)),
                )
                .child(dsm::bracketed(
                    "ring-add-path",
                    pal,
                    control_button("ring-add-path")
                        .label(tr!("common.add"))
                        .on_click(move |_, _, cx| {
                            let path = submit_input.read(cx).value().to_string();
                            if let Ok(target) = ApplicationTarget::new(path, "") {
                                commit_action(slot, Action::OpenApplication(target), cx);
                            }
                        }),
                )),
        )
}

fn action_sections(
    slot: ActionRingSlot,
    current: Option<&Action>,
    pal: Palette,
) -> impl Iterator<Item = impl IntoElement> {
    let mut index = 0usize;
    ring_catalog().into_iter().map(move |(category, actions)| {
        v_flex()
            .child(editor_section(
                rust_i18n::t!(category.translation_key()),
                pal,
            ))
            .children(actions.into_iter().map(|action| {
                let selected = current == Some(&action);
                let action_to_commit = action.clone();
                let label = localized_action_label(&action);
                let icon_path = action_icon_path(&action);
                let row_index = index;
                index += 1;
                MenuRow::new(("ring-action", row_index))
                    .role(Role::MenuItem)
                    .aria_label(label.clone())
                    .selected(selected)
                    .child(
                        h_flex()
                            .items_center()
                            .gap_2()
                            .child(row_glyph(icon_path, selected, pal))
                            .child(label),
                    )
                    .when(selected, |row| row.child(selected_mark(pal)))
                    .on_click(move |_, _, cx| {
                        commit_action(slot, action_to_commit.clone(), cx);
                    })
            }))
    })
}

fn ring_catalog() -> Vec<(Category, Vec<Action>)> {
    let mut sections: Vec<(Category, Vec<Action>)> = Vec::new();
    for action in Action::catalog() {
        if RingAction::new(action.clone()).is_err() {
            continue;
        }
        let category = action.category();
        if let Some((_, actions)) = sections
            .iter_mut()
            .find(|(candidate, _)| *candidate == category)
        {
            actions.push(action);
        } else {
            sections.push((category, vec![action]));
        }
    }
    sections
}

fn commit_action(slot: ActionRingSlot, action: Action, cx: &mut gpui::App) {
    let Ok(action) = RingAction::new(action) else {
        return;
    };
    commit_slot(slot, Some(action), cx);
}

fn commit_slot(slot: ActionRingSlot, action: Option<RingAction>, cx: &mut gpui::App) {
    AppState::apply(cx, |state| state.commit_action_ring_slot(slot, action));
}

fn commit_icon(slot: ActionRingSlot, icon: Option<ActionRingIcon>, cx: &mut gpui::App) {
    AppState::apply(cx, |state| state.commit_action_ring_icon(slot, icon));
}

#[cfg(test)]
mod tests {
    use gpui::{
        Context, PlatformInput, Render, ScrollDelta, ScrollHandle, ScrollWheelEvent,
        TestAppContext, Window, point, size,
    };

    use super::*;

    struct NestedScrollView {
        page_scroll: ScrollHandle,
        sidebar_scroll: ScrollHandle,
    }

    impl Render for NestedScrollView {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .id("page-scroll")
                .size_full()
                .track_scroll(&self.page_scroll)
                .overflow_y_scroll()
                .child(
                    v_flex()
                        .h(px(300.0))
                        .child(v_flex().h(px(100.0)).child(action_rows_scroller(
                            div().h(px(240.0)),
                            &self.sidebar_scroll,
                        )))
                        .child(div().h(px(200.0))),
                )
        }
    }

    #[gpui::test]
    fn sidebar_scroll_does_not_move_the_page(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let page_scroll = ScrollHandle::new();
        let sidebar_scroll = ScrollHandle::new();
        let window = cx.open_window(size(px(160.0), px(120.0)), {
            let page_scroll = page_scroll.clone();
            let sidebar_scroll = sidebar_scroll.clone();
            move |_, _| NestedScrollView {
                page_scroll,
                sidebar_scroll,
            }
        });
        cx.run_until_parked();

        window
            .update(cx, |_, window, cx| {
                window.dispatch_event(
                    PlatformInput::ScrollWheel(ScrollWheelEvent {
                        position: point(px(80.0), px(50.0)),
                        delta: ScrollDelta::Pixels(point(px(0.0), px(-20.0))),
                        ..Default::default()
                    }),
                    cx,
                );
            })
            .unwrap();

        assert_eq!(sidebar_scroll.offset().y, px(-20.0));
        assert_eq!(page_scroll.offset().y, px(0.0));
    }

    #[test]
    fn ring_catalog_is_categorized_and_excludes_invalid_actions() {
        let sections = ring_catalog();
        assert!(
            sections
                .iter()
                .any(|(category, _)| *category == Category::Navigation)
        );
        let actions = sections
            .into_iter()
            .flat_map(|(_, actions)| actions)
            .collect::<Vec<_>>();
        assert!(actions.contains(&Action::MissionControl));
        assert!(!actions.contains(&Action::None));
        assert!(!actions.contains(&Action::ShowActionsRing));
    }
}
