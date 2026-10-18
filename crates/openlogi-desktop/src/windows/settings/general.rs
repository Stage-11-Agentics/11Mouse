//! General settings page: how the pointer behaves and how OpenLogi runs.

use gpui::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::{
    Selectable as _, h_flex,
    slider::{Slider, SliderState},
};
use openlogi_core::config::{
    AppSettings, MouseProfileTarget, ThumbwheelSensitivity, VerticalScrollSensitivity,
};

use super::sheet::{self, Sheet};
use crate::platform::registration::ServiceStatus;
use crate::state::AppState;
use crate::ui::choice_card::ChoiceCard;
use crate::ui::components::Toggle;
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, SelectableStyle as _, StatusMark, Typography as _};
use crate::windows::SheetButton;

/// Width of the sensitivity sliders' track.
const SLIDER_W: f32 = 180.;
/// A readout box wide enough for the widest sensitivity value, `100`.
const READOUT_W: f32 = 32.;
/// The reserved slot beside a readout that says `DEFAULT` or `—`.
const DEFAULT_SLOT_W: f32 = 64.;
/// Width of one mouse-profile choice row.
const CHOICE_W: f32 = 280.;

/// The page's two sensitivity sliders, named so a call site cannot swap two
/// same-typed `Entity<SliderState>`s without the compiler noticing.
pub(super) struct SensitivitySliders {
    pub(super) vertical_scroll: Entity<SliderState>,
    pub(super) thumbwheel: Entity<SliderState>,
}

/// One stored switch, read live from [`AppState`].
fn setting(cx: &App, read: impl Fn(&AppSettings) -> bool) -> bool {
    AppState::try_read(cx).is_some_and(|state| read(state.app_settings()))
}

pub(super) fn sheet(
    sliders: SensitivitySliders,
    registration_status: ServiceStatus,
    cx: &App,
) -> Sheet {
    let pal = theme::palette(cx);
    let SensitivitySliders {
        vertical_scroll,
        thumbwheel,
    } = sliders;

    let input = sheet::rows()
        .child(dsm::sheet_row_stacked(
            tr!("pointer.mouse_button_profiles"),
            Some(tr!("pointer.mouse_profile_target_description")),
            mouse_profile_choices(cx, pal),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("pointer.smooth_scrolling"),
            Some(tr!("pointer.smooth_scrolling_description")),
            Toggle::new("smooth-scrolling")
                .selected(setting(cx, |s| s.smooth_scroll))
                .on_change(|enabled, _, cx| {
                    AppState::apply(cx, |state| state.commit_smooth_scroll(*enabled));
                }),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("pointer.vertical_scroll_sensitivity"),
            Some(tr!("pointer.vertical_scroll_sensitivity_description")),
            vertical_scroll_sensitivity_field(&vertical_scroll, cx, pal),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("pointer.thumb_wheel_sensitivity"),
            Some(tr!("pointer.thumbwheel_sensitivity_description")),
            thumbwheel_sensitivity_field(&thumbwheel, cx, pal),
            pal,
        ));

    let system = sheet::rows().child(dsm::sheet_row(
        tr!("app.launch_at_login"),
        Some(if cfg!(target_os = "macos") {
            tr!("app.launch_at_login_macos_description")
        } else {
            tr!("app.launch_at_login_description")
        }),
        // A persisted config value the agent reads (the sunk switch); the
        // setter never unregisters.
        Toggle::new("launch-at-login")
            .selected(setting(cx, |s| s.launch_at_login))
            .on_change(|enabled, _, cx| {
                AppState::apply(cx, |state| state.commit_launch_at_login(*enabled));
            }),
        pal,
    ));

    // Switched off under System Settings › Login Items: nothing can start
    // the service until the user flips it back on there — surface it instead
    // of letting the switch above claim a state macOS is overriding.
    let system = if registration_status == ServiceStatus::RequiresApproval {
        system.child(login_item_approval_notice(pal))
    } else {
        system
    };

    // One `show_in_menu_bar` setting drives the macOS status item and the
    // Windows notification-area icon (honored at next agent launch); Linux
    // has no tray, so no switch.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let system = system.child(dsm::sheet_row(
        if cfg!(target_os = "macos") {
            tr!("app.show_in_menu_bar")
        } else {
            tr!("app.show_in_the_notification_area")
        },
        Some(if cfg!(target_os = "macos") {
            tr!("app.menu_bar_visibility_description")
        } else {
            tr!("app.notification_area_visibility_description")
        }),
        Toggle::new("show-in-menu-bar")
            .selected(setting(cx, |s| s.show_in_menu_bar))
            .on_change(|enabled, _, cx| {
                AppState::apply(cx, |state| state.commit_show_in_menu_bar(*enabled));
            }),
        pal,
    ));

    Sheet::new(tr!("app.general_lede"))
        .zone(tr!("app.zone_input"), input, pal)
        .zone(tr!("app.zone_system"), system, pal)
}

/// Which app's mouse-button profile applies: a stacked pair of choices, the
/// chosen one inverted, the other bracketed on hover.
fn mouse_profile_choices(cx: &App, pal: Palette) -> impl IntoElement {
    let target = AppState::try_read(cx).map_or(MouseProfileTarget::Pointer, |s| {
        s.app_settings().mouse_profile_target
    });
    gpui_component::v_flex()
        .gap(px(8.))
        .child(profile_choice(
            "mouse-profile-pointer",
            tr!("pointer.mouse_profile_pointer"),
            MouseProfileTarget::Pointer,
            target,
            pal,
        ))
        .child(profile_choice(
            "mouse-profile-focused",
            tr!("pointer.mouse_profile_focused"),
            MouseProfileTarget::Focused,
            target,
            pal,
        ))
}

fn profile_choice(
    id: &'static str,
    label: SharedString,
    choice: MouseProfileTarget,
    current: MouseProfileTarget,
    pal: Palette,
) -> impl IntoElement {
    let selected = choice == current;
    let card = ChoiceCard::new(id, label.clone())
        .selected(selected)
        .debug_selector(move || id.into())
        .flex_row()
        .items_center()
        .gap(px(10.))
        .w(px(CHOICE_W))
        .h(px(theme::CONTROL_H))
        .px(px(10.))
        .border_1()
        .border_color(if selected { pal.ink } else { pal.border })
        .bg(pal.page)
        .text_color(pal.text_primary)
        .selected_fill(selected, pal)
        .cursor_pointer()
        .focus_visible(move |style| style.border_color(pal.ink))
        .child(choice_square(selected, pal))
        .child(div().text_body().child(label))
        .on_click(move |_, _, cx| {
            AppState::apply(cx, |state| state.commit_mouse_profile_target(choice));
        });
    sheet::bracket_unless_selected(selected, format!("profile-target:{id}"), pal, card)
}

/// The mark beside a choice: filled on the inverted chosen row (in the
/// inverted ink, so it reads on the ink fill), an outline otherwise.
pub(super) fn choice_square(selected: bool, pal: Palette) -> gpui::Div {
    if selected {
        div().flex_none().size(px(6.)).bg(pal.inv_fg)
    } else {
        dsm::status_square(StatusMark::Off, pal)
    }
}

fn thumbwheel_sensitivity_field(slider: &Entity<SliderState>, cx: &App, pal: Palette) -> gpui::Div {
    let value = ThumbwheelSensitivity::from_rounded(slider.read(cx).value().start());
    sensitivity_field(
        slider,
        value.to_string(),
        value == ThumbwheelSensitivity::DEFAULT,
        pal,
    )
}

fn vertical_scroll_sensitivity_field(
    slider: &Entity<SliderState>,
    cx: &App,
    pal: Palette,
) -> gpui::Div {
    let value = VerticalScrollSensitivity::from_rounded(slider.read(cx).value().start());
    sensitivity_field(
        slider,
        value.to_string(),
        value == VerticalScrollSensitivity::DEFAULT,
        pal,
    )
}

/// A slider with its value in a fixed readout box and a permanently reserved
/// slot that reads `DEFAULT` at the default value and `—` otherwise, so
/// dragging past the default never adds or removes a line.
fn sensitivity_field(
    slider: &Entity<SliderState>,
    value: String,
    is_default: bool,
    pal: Palette,
) -> gpui::Div {
    h_flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .child(div().w(px(SLIDER_W)).child(Slider::new(slider)))
        .child(dsm::readout(value, px(READOUT_W), pal))
        .child(div().w(px(DEFAULT_SLOT_W)).child(dsm::mono_label(
            if is_default {
                tr!("common.default")
            } else {
                SharedString::new_static("\u{2014}")
            },
            pal,
        )))
}

/// The `RequiresApproval` notice: with the direct-launch fallback gone, the
/// switched-off login item stops the agent entirely, whatever the preference.
/// The one thing on this page that needs the user, so its mark is orange.
fn login_item_approval_notice(pal: Palette) -> impl IntoElement {
    dsm::sheet_row(
        tr!("app.login_item_disabled_in_system_settings"),
        Some(tr!("app.login_item_disabled_description")),
        h_flex()
            .items_center()
            .gap(px(16.))
            .child(dsm::status(
                StatusMark::Live,
                tr!("app.login_item_blocked"),
                pal,
            ))
            .child(open_login_items_button()),
        pal,
    )
}

/// Deep link to System Settings › Login Items — the only place that can
/// re-enable a service switched off there.
fn open_login_items_button() -> SheetButton {
    SheetButton::new("open-login-items", tr!("app.open_login_items"))
        .on_click(|_, _, _| crate::platform::registration::open_login_items_settings())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::{assets::AssetResolver, i18n::LOCALE_LOCK};
    use crate::state::{ConfigPersistence, Sources};
    use crate::windows::{WindowRegistry, settings};
    use gpui::{
        AppContext as _, Bounds, Modifiers, TestAppContext, VisualTestContext, point, size,
    };
    use openlogi_core::config::{Config, UiScale};

    #[gpui::test]
    fn mouse_profile_target_choices_update_state_and_respect_failed_saves(cx: &mut TestAppContext) {
        let _locale = LOCALE_LOCK.lock().unwrap();
        cx.update(|cx| {
            gpui_component::init(cx);
            theme::register_builtin_themes(cx);
        });

        for (locale, scale, read_only) in [
            ("en", UiScale::Normal, false),
            ("zh-TW", UiScale::ExtraLarge, false),
            ("en", UiScale::Normal, true),
        ] {
            rust_i18n::set_locale(locale);
            let handle = cx.update(|cx| {
                let mut config = Config::ephemeral();
                config.app_settings.ui_scale = scale;
                let (commands, _) = tokio::sync::mpsc::unbounded_channel();
                let resolver = AssetResolver::new();
                let mut sources = Sources::in_memory(config, &resolver, commands);
                if read_only {
                    sources.persistence = ConfigPersistence::ReadOnly("read-only test".into());
                }
                AppState::set_global(cx.new(|_| AppState::new(sources)), cx);
                settings::open(cx);
                cx.global::<WindowRegistry>().settings.unwrap()
            });
            let mut visual = VisualTestContext::from_window(handle.into(), cx);
            visual.simulate_resize(size(px(920.), px(640.)));
            visual.update(|window, cx| window.draw(cx).clear(cx));
            let viewport = Bounds::new(point(px(0.), px(0.)), size(px(920.), px(640.)));
            let pointer = visual.debug_bounds("mouse-profile-pointer").unwrap();
            let focused = visual.debug_bounds("mouse-profile-focused").unwrap();
            assert!(focused.top() >= pointer.bottom());
            for bounds in [pointer, focused] {
                assert!(
                    viewport.contains(&bounds.origin) && viewport.contains(&bounds.bottom_right())
                );
            }

            visual.simulate_click(focused.center(), Modifiers::default());
            visual.update(|window, cx| {
                window.draw(cx).clear(cx);
                let state = AppState::try_read(cx).unwrap();
                assert_eq!(
                    state.app_settings().mouse_profile_target,
                    if read_only {
                        MouseProfileTarget::Pointer
                    } else {
                        MouseProfileTarget::Focused
                    }
                );
            });
            visual.simulate_click(pointer.center(), Modifiers::default());
            visual.update(|window, cx| {
                window.draw(cx).clear(cx);
                assert_eq!(
                    AppState::try_read(cx)
                        .unwrap()
                        .app_settings()
                        .mouse_profile_target,
                    MouseProfileTarget::Pointer
                );
                window.remove_window();
            });
        }
        rust_i18n::set_locale("en");
    }
}
