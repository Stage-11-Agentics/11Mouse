//! Eight-slot Actions Ring editor for the active device, laid out as the
//! overlay's three-by-three keypad whichever shape the ring opens in: both
//! shapes put a slot in the same compass direction.

mod action_icons;
mod editor;

use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, Window, div, prelude::FluentBuilder as _, px, svg,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    Icon, IconName, Selectable as _, h_flex, input::InputState, tooltip::Tooltip, v_flex,
};
use openlogi_core::binding::{
    ActionRingConfig, ActionRingEntry, ActionRingIcon, ActionRingLayout, ActionRingSlot,
    ActionRingStyle,
};
use openlogi_ui::action_icons::RING_CANCEL_ICON;
use openlogi_ui::ring_keypad::{
    CANCEL_GLYPH, CELL, COMPASS_W, GLYPH, GRID, READOUT_H, SHEET_PAD as KEYPAD_PAD, cell_offset,
    compass, grid_position,
};

use self::action_icons::action_icon_path;
use self::editor::action_library;
use crate::state::{AppState, StateEvent};
use crate::ui::action::localized_action_label;
use crate::ui::components::{PanelCard, Toggle};
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, StatusMark, Typography as _};

/// Stateful Actions Ring editor. Ring configuration itself lives in
/// [`AppState`]; this entity owns selection and editor input state.
pub struct ActionRingPanel {
    focus_handle: FocusHandle,
    selected_slot: ActionRingSlot,
    application_input: Option<Entity<InputState>>,
    shortcut_input: Option<Entity<InputState>>,
    library_scroll: ScrollHandle,
    #[expect(dead_code, reason = "held to keep the AppState subscription alive")]
    state_obs: Subscription,
}

impl ActionRingPanel {
    /// Create the editor and repaint it after any config/device change.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let state_obs =
            AppState::repaint_on(cx, |event| matches!(event, StateEvent::BindingsChanged(_)));
        Self {
            focus_handle: cx.focus_handle(),
            selected_slot: ActionRingSlot::Top,
            application_input: None,
            shortcut_input: None,
            library_scroll: ScrollHandle::new(),
            state_obs,
        }
    }
}

impl Focusable for ActionRingPanel {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ActionRingPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pal = theme::palette(cx);
        let (ring, layout) = action_ring_editor_state(cx);
        let haptics_supported = current_device_supports_haptics(cx);
        let application_input = editor_input(
            &mut self.application_input,
            tr!("action_ring.application_folder_path_or_url"),
            window,
            cx,
        );
        let shortcut_input = editor_input(
            &mut self.shortcut_input,
            tr!("action_ring.shortcut_e_g_cmd_plus_shift_plus_p"),
            window,
            cx,
        );
        let view = cx.entity();

        let layout_zone = v_flex()
            .w_full()
            .gap_4()
            .child(
                div()
                    .text_caption()
                    .text_color(pal.text_muted)
                    .child(tr!("action_ring.action_ring_description")),
            )
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap_6()
                    .child(ring_preview(&layout, self.selected_slot, &view, pal))
                    .child(action_library(
                        self.selected_slot,
                        layout.slots.get(&self.selected_slot),
                        &application_input,
                        &shortcut_input,
                        &self.library_scroll,
                        pal,
                    )),
            );
        let general_zone = v_flex()
            .w_full()
            .child(dsm::sheet_row(
                tr!("action_ring.actions_ring"),
                Some(tr!("action_ring.open_at_the_current_cursor_position")),
                Toggle::new("ring-enabled")
                    .selected(ring.enabled)
                    .on_change(|enabled, _, cx| {
                        AppState::apply(cx, |state| state.commit_action_ring_enabled(*enabled));
                    }),
                pal,
            ))
            // The overlay draws the rose on macOS only; elsewhere every ring
            // is the keypad, so there is nothing to choose.
            .when(cfg!(target_os = "macos"), |rows| {
                rows.child(dsm::sheet_row(
                    tr!("action_ring.shape"),
                    Some(tr!("action_ring.shape_description")),
                    shape_switcher(ring.style, pal),
                    pal,
                ))
            })
            .when(haptics_supported, |rows| {
                rows.child(dsm::sheet_row(
                    tr!("action_ring.haptic_feedback"),
                    Some(tr!("action_ring.action_ring_haptic_description")),
                    Toggle::new("ring-haptics")
                        .selected(ring.haptics)
                        .on_change(|haptics, _, cx| {
                            AppState::apply(cx, |state| state.commit_action_ring_haptics(*haptics));
                        }),
                    pal,
                ))
            });

        v_flex()
            .w_full()
            .gap_8()
            .tab_group()
            .track_focus(&self.focus_handle)
            .child(
                PanelCard::new(tr!("action_ring.actions_ring"), Icon::empty(), layout_zone)
                    .index("A"),
            )
            .child(PanelCard::new(tr!("app.general"), Icon::empty(), general_zone).index("B"))
    }
}

/// The shapes in switcher order: the default first.
const SHAPES: [ActionRingStyle; 2] = [ActionRingStyle::Rose, ActionRingStyle::Keypad];
/// Fixed width of one shape cell: room for `KEYPAD` in mono, and for the
/// longest translation of it.
const SHAPE_CELL_W: f32 = 96.0;

/// `ROSE | KEYPAD`, the ring's shape inverted. Picking the current shape
/// again changes nothing.
fn shape_switcher(current: ActionRingStyle, pal: Palette) -> impl IntoElement {
    let cells = SHAPES
        .iter()
        .map(|shape| (shape_label(*shape), *shape == current))
        .collect();
    dsm::segmented(
        "ring-shape",
        px(SHAPE_CELL_W),
        cells,
        move |index, _, cx| {
            let Some(&shape) = SHAPES.get(index) else {
                return;
            };
            if shape != current {
                AppState::apply(cx, |state| state.commit_action_ring_style(shape));
            }
        },
        pal,
    )
}

fn shape_label(shape: ActionRingStyle) -> SharedString {
    match shape {
        ActionRingStyle::Rose => tr!("action_ring.rose"),
        ActionRingStyle::Keypad => tr!("action_ring.keypad"),
    }
}

fn action_ring_editor_state(cx: &Context<ActionRingPanel>) -> (ActionRingConfig, ActionRingLayout) {
    AppState::try_read(cx).map_or_else(
        || {
            let ring = ActionRingConfig::default();
            let layout = ring.default.clone();
            (ring, layout)
        },
        |state| {
            let ring = state.current_action_ring();
            let layout = state.current_action_ring_layout();
            (ring, layout)
        },
    )
}

fn editor_input(
    state: &mut Option<Entity<InputState>>,
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut Context<ActionRingPanel>,
) -> Entity<InputState> {
    let placeholder = placeholder.into();
    let state = state
        .get_or_insert_with(|| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder.clone()))
        })
        .clone();
    // Callers pass a per-render `tr!` string, so a cached input follows a live
    // language switch instead of keeping the placeholder it was built with.
    crate::ui::components::localize_placeholder(&state, placeholder, window, cx);
    state
}

fn current_device_supports_haptics(cx: &Context<ActionRingPanel>) -> bool {
    AppState::try_read(cx).is_some_and(|state| {
        state.current_record().is_some_and(|record| {
            record
                .capabilities
                .unwrap_or_else(|| {
                    openlogi_core::device::Capabilities::presumed_from_kind(record.kind)
                })
                .haptic_feedback
        })
    })
}

/// The ring as the overlay draws it: a three-by-three keypad on a ruled sheet,
/// with the readout row under it naming the selected slot.
fn ring_preview(
    layout: &ActionRingLayout,
    selected_slot: ActionRingSlot,
    view: &Entity<ActionRingPanel>,
    pal: Palette,
) -> impl IntoElement {
    let (center_left, center_top) = cell_offset(0.0, 0.0);
    v_flex()
        .flex_none()
        .w(px(GRID + 2.0 * KEYPAD_PAD + 2.0))
        .border_1()
        .border_color(pal.border)
        .bg(pal.page)
        .child(
            div()
                .relative()
                .flex_none()
                .m(px(KEYPAD_PAD))
                .size(px(GRID))
                .debug_selector(|| "action-ring-keypad".to_string())
                // The centre is where the cursor lands; the overlay cancels
                // there. Here it is only drawn, never clicked.
                .child(
                    div()
                        .absolute()
                        .left(px(center_left))
                        .top(px(center_top))
                        .size(px(CELL))
                        .flex()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(pal.border)
                        .child(
                            svg()
                                .path(RING_CANCEL_ICON)
                                .size(px(CANCEL_GLYPH))
                                .flex_none()
                                .text_color(pal.text_muted),
                        ),
                )
                .children(ActionRingSlot::ALL.into_iter().map(|slot| {
                    slot_cell(
                        slot,
                        layout.slots.get(&slot),
                        selected_slot == slot,
                        view,
                        pal,
                    )
                })),
        )
        .child(dsm::rule(pal))
        .child(keypad_readout(
            selected_slot,
            layout.slots.get(&selected_slot),
            pal,
        ))
}

/// The label a slot shows: its action, or the empty-slot word.
fn slot_label(entry: Option<&ActionRingEntry>) -> SharedString {
    entry.map_or_else(
        || tr!("action_ring.empty_slot"),
        |entry| localized_action_label(entry.action()),
    )
}

/// One keypad cell. A populated cell is a chip with the action's glyph; an
/// empty one keeps its outline with a `+`, so the keypad never changes shape.
/// The selected cell inverts; the hovered one takes brackets.
fn slot_cell(
    slot: ActionRingSlot,
    entry: Option<&ActionRingEntry>,
    selected: bool,
    view: &Entity<ActionRingPanel>,
    pal: Palette,
) -> impl IntoElement {
    let index = slot.index();
    let (column, row) = grid_position(slot);
    let (left, top) = cell_offset(column, row);
    let label = slot_label(entry);
    let icon_path = entry.map(|entry| {
        entry.custom_icon().map_or_else(
            || action_icon_path(entry.action()),
            ActionRingIcon::asset_path,
        )
    });
    let (fill, edge, ink) = match (selected, icon_path.is_some()) {
        (true, _) => (pal.inv_bg, pal.inv_bg, pal.inv_fg),
        (false, true) => (pal.control, pal.control, pal.text_primary),
        (false, false) => (pal.page, pal.border, pal.text_muted),
    };
    let tooltip_label = label.clone();
    let selected_view = view.clone();

    let cell = BaseButton::new(("action-ring-slot", index))
        .debug_selector(move || format!("action-ring-slot-{index}"))
        .selected(selected)
        .aria_selected(selected)
        .accessibility_label(label)
        .size(px(CELL))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .border_color(edge)
        .bg(fill)
        .cursor_pointer()
        .tooltip(move |window, cx| Tooltip::new(tooltip_label.clone()).build(window, cx))
        .child(match icon_path {
            Some(path) => svg()
                .path(path)
                .size(px(GLYPH))
                .flex_none()
                .text_color(ink)
                .into_any_element(),
            // The `+` of an empty cell, the cancel mark's size.
            None => Icon::new(IconName::Plus)
                .size_4()
                .text_color(ink)
                .into_any_element(),
        })
        .focus_visible(move |cell| cell.border_color(pal.ink))
        .on_click(move |_, _, cx| {
            selected_view.update(cx, |panel, cx| {
                panel.selected_slot = slot;
                cx.notify();
            });
        });
    dsm::bracketed(format!("action-ring-slot:{index}"), pal, cell)
        .absolute()
        .left(px(left))
        .top(px(top))
}

/// The ruled row under the keypad: a status square and the selected slot's
/// action on the left, its compass position on the right. Both boxes are
/// fixed, so a new selection only swaps the text in place.
fn keypad_readout(
    slot: ActionRingSlot,
    entry: Option<&ActionRingEntry>,
    pal: Palette,
) -> impl IntoElement {
    let (mark, label_color) = if entry.is_some() {
        (StatusMark::On, pal.text_primary)
    } else {
        (StatusMark::Off, pal.text_muted)
    };
    h_flex()
        .h(px(READOUT_H))
        .px(px(KEYPAD_PAD))
        .items_center()
        .justify_between()
        .gap_2()
        .text_placard()
        .debug_selector(|| "action-ring-readout".to_string())
        .child(
            h_flex()
                .min_w_0()
                .items_center()
                .gap(px(7.0))
                .child(dsm::status_square(mark, pal))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(label_color)
                        .child(SharedString::from(slot_label(entry).to_uppercase())),
                ),
        )
        .child(
            div()
                .flex_none()
                .w(px(COMPASS_W))
                .text_right()
                .text_color(pal.text_muted)
                .child(compass(slot)),
        )
}

#[cfg(test)]
mod tests;
