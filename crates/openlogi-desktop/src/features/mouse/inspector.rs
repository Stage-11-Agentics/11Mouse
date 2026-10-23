//! Fixed binding inspector for the Buttons workspace.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement as _, Styled, div, prelude::FluentBuilder as _, px, svg,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    Disableable as _, Selectable as _, button::Button, h_flex, input::InputState,
    scroll::ScrollableElement as _, v_flex,
};
use openlogi_core::binding::{
    Action, ButtonId, DoublePressBinding, GestureDirection, PressCount, default_binding,
};

use super::hotspots::MouseControlId;
use super::thumbwheel::ThumbwheelPreset;
use super::view::MouseModelView;
use crate::features::binding_editor::{
    PickFn, action_rows_matching, editor_section, gesture_direction_icon, row_glyph, selected_mark,
};
use crate::state::AppState;
use crate::ui::action::localized_action_label;
use crate::ui::components::{MenuRow, control_button, control_input};
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, Typography as _};

pub(super) const INSPECTOR_W: f32 = 328.;

#[derive(Clone, Copy)]
pub(super) struct BindingInspectorData<'a> {
    pub selected: Option<MouseControlId>,
    pub gesture_direction: Option<GestureDirection>,
    pub double_press: Option<PressCount>,
    pub action_picker_open: bool,
    pub bindings: &'a BTreeMap<ButtonId, Action>,
    pub gesture_maps: &'a BTreeMap<ButtonId, BTreeMap<GestureDirection, Action>>,
    pub double_presses: &'a BTreeMap<ButtonId, DoublePressBinding>,
    pub dpi_gestures: bool,
    pub editing_app: Option<&'a str>,
    pub overridden: Option<&'a BTreeMap<ButtonId, Action>>,
}

#[derive(Clone, Copy)]
struct ActionPickerContext<'a> {
    open: bool,
    search: &'a Entity<InputState>,
    view: &'a Entity<MouseModelView>,
}

pub(super) fn binding_inspector(
    data: BindingInspectorData<'_>,
    action_search: &Entity<InputState>,
    view: &Entity<MouseModelView>,
    cx: &Context<MouseModelView>,
) -> gpui::Div {
    let pal = theme::palette(cx);
    let picker = ActionPickerContext {
        open: data.action_picker_open,
        search: action_search,
        view,
    };
    let body = match data.selected {
        None => empty_inspector(
            data.editing_app,
            data.overridden.map_or(0, BTreeMap::len),
            pal,
        ),
        Some(MouseControlId::ThumbwheelRotation) => thumbwheel_inspector(
            data.bindings,
            data.editing_app,
            data.overridden,
            picker,
            pal,
        ),
        Some(MouseControlId::Button(button)) => button_inspector(button, &data, picker, pal, cx),
    };

    v_flex()
        .w(px(INSPECTOR_W))
        .h_full()
        .min_h_0()
        .flex_shrink_0()
        .border_l_1()
        .border_color(pal.border)
        .bg(pal.panel)
        .child(
            div()
                .id("button-inspector-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .p_4()
                .child(body),
        )
}

fn empty_inspector(app: Option<&str>, override_count: usize, pal: Palette) -> gpui::Div {
    let summary = match (app, override_count) {
        (Some(app), 0) => tr!(
            "profiles.app_profile_no_overrides",
            app => app.to_string()
        ),
        (Some(app), 1) => tr!(
            "profiles.app_profile_single_override",
            app => app.to_string()
        ),
        (Some(app), count) => tr!(
            "profiles.app_profile_override_count",
            app => app.to_string(),
            count => count.to_string()
        ),
        (None, _) => tr!("profiles.select_device_button_description"),
    };
    v_flex()
        .gap_3()
        .child(inspector_heading(
            tr!("actions.button_inspector"),
            None,
            pal,
        ))
        .child(div().text_body().text_color(pal.text_muted).child(summary))
}

fn button_inspector(
    button: ButtonId,
    data: &BindingInspectorData<'_>,
    picker: ActionPickerContext<'_>,
    pal: Palette,
    cx: &Context<MouseModelView>,
) -> gpui::Div {
    let gesture_map = data.gesture_maps.get(&button);
    let overridden = data
        .overridden
        .is_some_and(|overrides| overrides.contains_key(&button));
    if data.editing_app.is_none()
        && let Some(gesture_map) = gesture_map
    {
        return gesture_inspector(button, gesture_map, data.gesture_direction, picker, pal, cx);
    }
    if let Some(app) = data.editing_app
        && !overridden
        && gesture_map.is_some()
    {
        return inherited_gesture_inspector(button, app, picker, pal, cx);
    }
    let double_press = data.double_presses.get(&button);
    if data.editing_app.is_none()
        && let Some(binding) = double_press
    {
        return double_press_inspector(button, binding, data.double_press, picker, pal, cx);
    }
    if let Some(app) = data.editing_app
        && !overridden
        && let Some(binding) = double_press
    {
        return inherited_double_press_inspector(button, binding, app, picker, pal, cx);
    }

    let action = data
        .bindings
        .get(&button)
        .cloned()
        .unwrap_or_else(|| default_binding(button));
    let status = match (
        data.editing_app,
        overridden,
        action == default_binding(button),
    ) {
        (Some(app), true, _) => tr!("actions.overridden_in_app", app => app.to_string()),
        (Some(_), false, _) => tr!("profiles.inherited_from_default"),
        (None, _, true) => tr!("pointer.device_default"),
        (None, _, false) => tr!("profiles.customized"),
    };
    let observer = picker.view.clone();
    let on_pick: PickFn = Rc::new(move |action, _window, cx| {
        AppState::apply(cx, |state| state.commit_binding(button, action));
        observer.update(cx, |view, cx| {
            view.close_action_picker();
            cx.notify();
        });
    });

    v_flex()
        .gap_3()
        .child(inspector_heading(
            tr!(button.translation_key()),
            Some(status),
            pal,
        ))
        .child(current_action_card(&action, picker, pal))
        .when(overridden, |panel| {
            let observer = picker.view.clone();
            panel.child(row_action(
                "inspector-use-default",
                control_button("inspector-use-default")
                    .label(tr!("profiles.use_the_default_profile"))
                    .on_click(move |_, _, cx| {
                        AppState::apply(cx, |state| state.clear_app_binding(button));
                        observer.update(cx, |view, cx| {
                            view.close_action_picker();
                            cx.notify();
                        });
                    }),
                pal,
            ))
        })
        .when(can_enable_gestures(button, data.editing_app), |panel| {
            panel.child(use_gestures_row(button, data.dpi_gestures, picker, pal))
        })
        .when(can_enable_double_press(button, data.editing_app), |panel| {
            panel.child(use_double_press_row(button, picker, pal))
        })
        .when(picker.open, |panel| {
            panel.child(action_library(
                "inspector-action",
                Some(&action),
                picker.search,
                &on_pick,
                pal,
                cx,
            ))
        })
}

/// The control that puts `button` into gesture mode, disabled with its reason
/// when the device cannot report DPI-button swipes.
fn use_gestures_row(
    button: ButtonId,
    dpi_gestures: bool,
    picker: ActionPickerContext<'_>,
    pal: Palette,
) -> gpui::Div {
    let observer = picker.view.clone();
    let unavailable = button == ButtonId::DpiToggle && !dpi_gestures;
    let use_gestures = control_button("inspector-use-gestures")
        .label(tr!("actions.use_gestures"))
        .disabled(unavailable)
        .on_click(move |_, _, cx| {
            AppState::apply(cx, |state| state.commit_gesture_mode(button, true));
            observer.update(cx, |view, cx| {
                view.set_gesture_selected_dir(Some(GestureDirection::Click));
                cx.notify();
            });
        });
    v_flex()
        .w_full()
        .gap_3()
        // A disabled button cannot be clicked, so it takes no brackets.
        .child(if unavailable {
            div().w_full().child(use_gestures.w_full())
        } else {
            row_action("inspector-use-gestures", use_gestures, pal)
        })
        .when(unavailable, |panel| {
            panel.child(
                div()
                    .text_caption()
                    .text_color(pal.text_muted)
                    .child(tr!("actions.dpi_gestures_unavailable")),
            )
        })
}

/// The control that puts `button` into double-press mode, opening the second
/// press for editing since that is the one the user came to set.
fn use_double_press_row(
    button: ButtonId,
    picker: ActionPickerContext<'_>,
    pal: Palette,
) -> gpui::Div {
    let observer = picker.view.clone();
    row_action(
        "inspector-use-double-press",
        control_button("inspector-use-double-press")
            .label(tr!("actions.use_double_press"))
            .on_click(move |_, _, cx| {
                AppState::apply(cx, |state| state.commit_double_press_mode(button, true));
                observer.update(cx, |view, cx| {
                    view.set_double_press_selected(Some(PressCount::Double));
                    cx.notify();
                });
            }),
        pal,
    )
}

fn inherited_gesture_inspector(
    button: ButtonId,
    app: &str,
    picker: ActionPickerContext<'_>,
    pal: Palette,
    cx: &Context<MouseModelView>,
) -> gpui::Div {
    let observer = picker.view.clone();
    let on_pick: PickFn = Rc::new(move |action, _window, cx| {
        AppState::apply(cx, |state| state.commit_binding(button, action));
        observer.update(cx, |view, cx| {
            view.close_action_picker();
            cx.notify();
        });
    });
    let edit_default = picker.view.clone();
    v_flex()
        .gap_3()
        .child(inspector_heading(
            tr!(button.translation_key()),
            Some(tr!("profiles.inherited_from_default")),
            pal,
        ))
        .child(gesture_summary_card(picker, pal))
        .child(div().text_caption().text_color(pal.text_muted).child(tr!(
            "actions.app_profile_action_replaces_gestures",
            app => app.to_string()
        )))
        .child(row_action(
            "inspector-edit-default-gestures",
            control_button("inspector-edit-default-gestures")
                .label(tr!("actions.edit_default_gestures"))
                .on_click(move |_, _, cx| {
                    AppState::apply(cx, |state| state.set_editing_app(None));
                    edit_default.update(cx, |view, cx| {
                        view.set_gesture_selected_dir(Some(GestureDirection::Click));
                        cx.notify();
                    });
                }),
            pal,
        ))
        .when(picker.open, |panel| {
            panel.child(action_library(
                "inspector-gesture-override",
                None,
                picker.search,
                &on_pick,
                pal,
                cx,
            ))
        })
}

fn gesture_inspector(
    button: ButtonId,
    gesture_map: &BTreeMap<GestureDirection, Action>,
    selected_direction: Option<GestureDirection>,
    picker: ActionPickerContext<'_>,
    pal: Palette,
    cx: &Context<MouseModelView>,
) -> gpui::Div {
    let direction = selected_direction.unwrap_or(GestureDirection::Click);
    let current = gesture_action(gesture_map, button, direction);
    let observer = picker.view.clone();
    let on_pick: PickFn = Rc::new(move |action, _window, cx| {
        AppState::apply(cx, |state| {
            state.commit_gesture_binding(button, direction, action)
        });
        observer.update(cx, |view, cx| {
            view.close_action_picker();
            cx.notify();
        });
    });
    let turn_off = picker.view.clone();

    v_flex()
        .gap_3()
        .child(inspector_heading(
            tr!(button.translation_key()),
            Some(tr!("actions.five_directions")),
            pal,
        ))
        .child(gesture_directions(
            direction,
            gesture_map,
            button,
            picker.view,
            pal,
        ))
        .child(current_action_card(&current, picker, pal))
        .child(row_action(
            "inspector-single-action",
            control_button("inspector-single-action")
                .label(tr!("actions.use_a_single_action"))
                .on_click(move |_, _, cx| {
                    AppState::apply(cx, |state| state.commit_gesture_mode(button, false));
                    turn_off.update(cx, |view, cx| {
                        view.set_gesture_selected_dir(None);
                        cx.notify();
                    });
                }),
            pal,
        ))
        .when(picker.open, |panel| {
            panel.child(action_library(
                "inspector-gesture-action",
                Some(&current),
                picker.search,
                &on_pick,
                pal,
                cx,
            ))
        })
}

fn gesture_directions(
    active: GestureDirection,
    gesture_map: &BTreeMap<GestureDirection, Action>,
    button: ButtonId,
    view: &Entity<MouseModelView>,
    pal: Palette,
) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(editor_section(tr!("actions.direction"), pal))
        .children(
            GestureDirection::ALL
                .into_iter()
                .enumerate()
                .map(|(index, direction)| {
                    let selected = direction == active;
                    let action = gesture_action(gesture_map, button, direction);
                    let view = view.clone();
                    MenuRow::new(("inspector-direction", index))
                        .selected(selected)
                        .role(Role::Button)
                        .child(
                            h_flex()
                                .min_w_0()
                                .gap_2()
                                // `.size_4()` is not decoration: a bare `Icon`
                                // falls through to the current font size, which
                                // would leave these a step under the 16px leading
                                // column the action rows below use. It takes the
                                // row's ink, so it follows the inversion.
                                .child(gesture_direction_icon(direction).size_4())
                                .child(
                                    v_flex()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_body()
                                                .child(tr!(direction.translation_key())),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_caption()
                                                .text_color(if selected {
                                                    pal.inv_fg
                                                } else {
                                                    pal.text_muted
                                                })
                                                .child(localized_action_label(&action)),
                                        ),
                                ),
                        )
                        .when(selected, |row| row.child(selected_mark(pal)))
                        .on_click(move |_, _, cx| {
                            view.update(cx, |view, cx| {
                                view.set_gesture_selected_dir(Some(direction));
                                cx.notify();
                            });
                        })
                }),
        )
}

fn double_press_inspector(
    button: ButtonId,
    binding: &DoublePressBinding,
    selected_press: Option<PressCount>,
    picker: ActionPickerContext<'_>,
    pal: Palette,
    cx: &Context<MouseModelView>,
) -> gpui::Div {
    let press = selected_press.unwrap_or(PressCount::Single);
    let current = binding.action(press).clone();
    let observer = picker.view.clone();
    let on_pick: PickFn = Rc::new(move |action, _window, cx| {
        AppState::apply(cx, |state| {
            state.commit_double_press_action(button, press, action)
        });
        observer.update(cx, |view, cx| {
            view.close_action_picker();
            cx.notify();
        });
    });
    let turn_off = picker.view.clone();

    v_flex()
        .gap_3()
        .child(inspector_heading(
            tr!(button.translation_key()),
            Some(tr!("actions.double_press")),
            pal,
        ))
        .child(press_rows(press, binding, picker.view, pal))
        .child(
            div()
                .text_caption()
                .text_color(pal.text_muted)
                .child(tr!("actions.double_press_hint")),
        )
        .child(current_action_card(&current, picker, pal))
        .child(row_action(
            "inspector-double-press-single-action",
            control_button("inspector-double-press-single-action")
                .label(tr!("actions.use_a_single_action"))
                .on_click(move |_, _, cx| {
                    AppState::apply(cx, |state| state.commit_double_press_mode(button, false));
                    turn_off.update(cx, |view, cx| {
                        view.set_double_press_selected(None);
                        cx.notify();
                    });
                }),
            pal,
        ))
        .when(picker.open, |panel| {
            panel.child(action_library(
                "inspector-double-press-action",
                Some(&current),
                picker.search,
                &on_pick,
                pal,
                cx,
            ))
        })
}

fn inherited_double_press_inspector(
    button: ButtonId,
    binding: &DoublePressBinding,
    app: &str,
    picker: ActionPickerContext<'_>,
    pal: Palette,
    cx: &Context<MouseModelView>,
) -> gpui::Div {
    let observer = picker.view.clone();
    let on_pick: PickFn = Rc::new(move |action, _window, cx| {
        AppState::apply(cx, |state| state.commit_binding(button, action));
        observer.update(cx, |view, cx| {
            view.close_action_picker();
            cx.notify();
        });
    });
    let edit_default = picker.view.clone();
    v_flex()
        .gap_3()
        .child(inspector_heading(
            tr!(button.translation_key()),
            Some(tr!("profiles.inherited_from_default")),
            pal,
        ))
        .child(selection_card(
            "inspector-current-double-press-summary",
            tr!("actions.current_action"),
            double_press_summary(binding),
            picker,
            pal,
        ))
        .child(div().text_caption().text_color(pal.text_muted).child(tr!(
            "actions.app_profile_action_replaces_double_press",
            app => app.to_string()
        )))
        .child(row_action(
            "inspector-edit-default-double-press",
            control_button("inspector-edit-default-double-press")
                .label(tr!("actions.edit_default_double_press"))
                .on_click(move |_, _, cx| {
                    AppState::apply(cx, |state| state.set_editing_app(None));
                    edit_default.update(cx, |view, cx| {
                        view.set_double_press_selected(Some(PressCount::Single));
                        cx.notify();
                    });
                }),
            pal,
        ))
        .when(picker.open, |panel| {
            panel.child(action_library(
                "inspector-double-press-override",
                None,
                picker.search,
                &on_pick,
                pal,
                cx,
            ))
        })
}

/// One row per press, each naming its action, like the gesture directions.
fn press_rows(
    active: PressCount,
    binding: &DoublePressBinding,
    view: &Entity<MouseModelView>,
    pal: Palette,
) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(editor_section(tr!("actions.press"), pal))
        .children(
            PressCount::ALL
                .into_iter()
                .enumerate()
                .map(|(index, press)| {
                    let selected = press == active;
                    let view = view.clone();
                    MenuRow::new(("inspector-press", index))
                        .selected(selected)
                        .role(Role::Button)
                        .child(
                            h_flex()
                                .min_w_0()
                                .gap_2()
                                .child(row_glyph(press_icon(press), selected, pal))
                                .child(
                                    v_flex()
                                        .min_w_0()
                                        .child(
                                            div().text_body().child(tr!(press.translation_key())),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_caption()
                                                .text_color(if selected {
                                                    pal.inv_fg
                                                } else {
                                                    pal.text_muted
                                                })
                                                .child(localized_action_label(
                                                    binding.action(press),
                                                )),
                                        ),
                                ),
                        )
                        .when(selected, |row| row.child(selected_mark(pal)))
                        .on_click(move |_, _, cx| {
                            view.update(cx, |view, cx| {
                                view.set_double_press_selected(Some(press));
                                cx.notify();
                            });
                        })
                }),
        )
}

fn press_icon(press: PressCount) -> &'static str {
    match press {
        PressCount::Single => "action-icons/press-once.svg",
        PressCount::Double => "action-icons/press-twice.svg",
    }
}

fn double_press_summary(binding: &DoublePressBinding) -> gpui::SharedString {
    tr!(
        "actions.double_press_summary",
        single => localized_action_label(binding.single()).to_string(),
        double => localized_action_label(binding.double()).to_string()
    )
}

/// Whether the default-profile inspector may put `button` into double-press
/// mode. Per-app bindings are single-action overrides.
fn can_enable_double_press(button: ButtonId, editing_app: Option<&str>) -> bool {
    editing_app.is_none() && button.supports_double_press()
}

/// Whether the default-profile inspector may promote `button` into gesture
/// mode. Per-app bindings are single-action overrides, so they cannot carry a
/// direction map.
fn can_enable_gestures(button: ButtonId, editing_app: Option<&str>) -> bool {
    editing_app.is_none() && button.supports_gesture_mode()
}

fn thumbwheel_inspector(
    bindings: &BTreeMap<ButtonId, Action>,
    editing_app: Option<&str>,
    overridden: Option<&BTreeMap<ButtonId, Action>>,
    picker: ActionPickerContext<'_>,
    pal: Palette,
) -> gpui::Div {
    let backward = bindings
        .get(&ButtonId::ThumbwheelScrollDown)
        .cloned()
        .unwrap_or_else(|| default_binding(ButtonId::ThumbwheelScrollDown));
    let forward = bindings
        .get(&ButtonId::ThumbwheelScrollUp)
        .cloned()
        .unwrap_or_else(|| default_binding(ButtonId::ThumbwheelScrollUp));
    let current = ThumbwheelPreset::recognize(&backward, &forward);
    let is_overridden = overridden.is_some_and(|overrides| {
        overrides.contains_key(&ButtonId::ThumbwheelScrollDown)
            || overrides.contains_key(&ButtonId::ThumbwheelScrollUp)
    });
    let status = match (editing_app, is_overridden) {
        (Some(app), true) => tr!("actions.overridden_in_app", app => app.to_string()),
        (Some(_), false) => tr!("profiles.inherited_from_default"),
        (None, _) => tr!("profiles.default_profile"),
    };
    let current_label = current.map_or_else(
        || tr!("common.custom"),
        |preset| tr!(preset.translation_key()),
    );
    let observer = picker.view.clone();

    v_flex()
        .gap_3()
        .child(inspector_heading(
            tr!("pointer.thumb_wheel"),
            Some(status),
            pal,
        ))
        .child(selection_card(
            "inspector-current-thumbwheel-preset",
            tr!("common.preset"),
            current_label,
            picker,
            pal,
        ))
        .when(picker.open, |panel| {
            panel.child(
                v_flex()
                    .gap_1()
                    .child(editor_section(tr!("common.preset"), pal))
                    .children(ThumbwheelPreset::ALL.into_iter().enumerate().map(
                        |(index, preset)| {
                            let selected = current == Some(preset);
                            let observer = observer.clone();
                            MenuRow::new(("inspector-thumbwheel", index))
                                .selected(selected)
                                .role(Role::Button)
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(row_glyph(preset.icon(), selected, pal))
                                        .child(div().child(tr!(preset.translation_key()))),
                                )
                                .when(selected, |row| row.child(selected_mark(pal)))
                                .on_click(move |_, _, cx| {
                                    AppState::apply(cx, |state| {
                                        state.commit_thumbwheel_preset(preset)
                                    });
                                    observer.update(cx, |view, cx| {
                                        view.close_action_picker();
                                        cx.notify();
                                    });
                                })
                        },
                    )),
            )
        })
        .when(is_overridden, |panel| {
            let observer = picker.view.clone();
            panel.child(row_action(
                "inspector-thumbwheel-use-default",
                control_button("inspector-thumbwheel-use-default")
                    .label(tr!("profiles.use_the_default_profile"))
                    .on_click(move |_, _, cx| {
                        AppState::apply(cx, AppState::clear_app_thumbwheel);
                        observer.update(cx, |view, cx| {
                            view.close_action_picker();
                            cx.notify();
                        });
                    }),
                pal,
            ))
        })
}

/// The inspector's heading: the control's name, and under it its state
/// (default, customised, inherited, overridden) as a mono label.
fn inspector_heading(
    title: gpui::SharedString,
    status: Option<gpui::SharedString>,
    pal: Palette,
) -> impl IntoElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_heading()
                .text_color(pal.text_primary)
                .child(title),
        )
        .children(status.map(|status| dsm::mono_label(status, pal)))
}

/// A full-width button that is its row's one action: the house control,
/// bracketed under the pointer.
fn row_action(group: &'static str, button: Button, pal: Palette) -> gpui::Div {
    dsm::bracketed(group, pal, button.w_full()).w_full()
}

fn current_action_card(
    action: &Action,
    picker: ActionPickerContext<'_>,
    pal: Palette,
) -> impl IntoElement {
    selection_card(
        "inspector-current-action",
        tr!("actions.current_action"),
        localized_action_label(action),
        picker,
        pal,
    )
}

fn gesture_summary_card(picker: ActionPickerContext<'_>, pal: Palette) -> impl IntoElement {
    selection_card(
        "inspector-current-gesture-summary",
        tr!("actions.current_action"),
        tr!("actions.five_directions"),
        picker,
        pal,
    )
}

/// The edged row that names the current choice and opens the picker under
/// it: a mono caption over the value in the grotesk, and the chevron that
/// says which way the picker goes. No fill; brackets under the pointer.
fn selection_card(
    id: &'static str,
    caption: gpui::SharedString,
    value: gpui::SharedString,
    picker: ActionPickerContext<'_>,
    pal: Palette,
) -> impl IntoElement {
    let toggle = picker.view.clone();
    let search = picker.search.clone();
    let opening = !picker.open;
    let accessible_label = value.clone();
    let card = BaseButton::new(id)
        .accessibility_label(accessible_label)
        .aria_expanded(picker.open)
        .w_full()
        .flex()
        .flex_col()
        .items_stretch()
        .gap_1()
        .border_1()
        .border_color(pal.border)
        .px_3()
        .py_2p5()
        .cursor_pointer()
        .focus_visible(move |card| card.border_color(pal.ink))
        .child(dsm::mono_label(caption, pal))
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .text_color(pal.text_primary)
                        .child(value),
                )
                .child(
                    svg()
                        .path(if picker.open {
                            "action-icons/chevrons-up.svg"
                        } else {
                            "action-icons/chevrons-down.svg"
                        })
                        .size_3()
                        .flex_none()
                        .text_color(pal.text_muted),
                ),
        )
        .on_click(move |_, window, cx| {
            if opening {
                search.update(cx, |search, cx| search.set_value("", window, cx));
            }
            toggle.update(cx, |view, cx| {
                view.toggle_action_picker();
                cx.notify();
            });
        });
    dsm::bracketed(id, pal, card).w_full()
}

fn action_library(
    id_prefix: &'static str,
    current: Option<&Action>,
    action_search: &Entity<InputState>,
    on_pick: &PickFn,
    pal: Palette,
    cx: &Context<MouseModelView>,
) -> impl IntoElement {
    let query = action_search.read(cx).value();
    let rows = action_rows_matching(id_prefix, current, &query, on_pick, pal);
    v_flex()
        .gap_2()
        .pt_1()
        .child(editor_section(tr!("actions.actions"), pal))
        .child(control_input(action_search).cleanable(true))
        .child(
            v_flex()
                .gap_0p5()
                .when(rows.is_empty(), |list| {
                    list.child(
                        div()
                            .py_3()
                            .text_body()
                            .text_color(pal.text_muted)
                            .child(tr!("actions.no_actions_found")),
                    )
                })
                .children(rows),
        )
}

fn gesture_action(
    gesture_map: &BTreeMap<GestureDirection, Action>,
    button: ButtonId,
    direction: GestureDirection,
) -> Action {
    gesture_map.get(&direction).cloned().unwrap_or_else(|| {
        if direction == GestureDirection::Click {
            default_binding(button)
        } else {
            Action::None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_offers_gestures_for_every_supported_button() {
        let supported: Vec<_> = ButtonId::ALL
            .into_iter()
            .filter(|button| can_enable_gestures(*button, None))
            .collect();

        assert_eq!(
            supported,
            vec![
                ButtonId::Back,
                ButtonId::Forward,
                ButtonId::DpiToggle,
                ButtonId::GestureButton,
                ButtonId::HapticPanel,
            ]
        );
    }

    #[test]
    fn per_app_profile_does_not_offer_forward_gesture_mode() {
        assert!(!can_enable_gestures(
            ButtonId::Forward,
            Some("com.apple.Safari")
        ));
    }
}
