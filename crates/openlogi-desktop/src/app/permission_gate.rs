//! The first-run permission screens: one at a time, each with its reason, a
//! picture of the switch to turn on, and the button that opens the right page
//! of System Settings.

use gpui::{
    App, Context, InteractiveElement as _, IntoElement, ParentElement, SharedString, Styled, div,
    img, prelude::FluentBuilder as _, px, rgb,
};
use gpui_base::Button as BaseButton;
use gpui_component::{h_flex, v_flex};
use openlogi_core::brand::Helper;
use openlogi_ipc::AgentStatus;
use openlogi_permissions::{self as permissions, Permission};
use openlogi_ui::color::accent;

use super::{AppView, status, widgets};
use crate::app_assets;
use crate::state::AppState;
use crate::ui::dsm;
use crate::ui::theme::{self, ContentWidth, Palette, StatusMark, Typography as _};

/// The blue macOS paints a switch that is on, and its knob.
const SWITCH_ON: u32 = 0x000A_84FF;
const SWITCH_KNOB: u32 = 0x00FF_FFFF;

/// A permission the agent needs before the app is any use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PermissionGate {
    /// Seeing mouse buttons.
    Accessibility,
    /// Talking to the devices at all.
    InputMonitoring,
}

/// The gates the user put off for this window.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Dismissed {
    accessibility: bool,
    input_monitoring: bool,
}

impl Dismissed {
    fn contains(self, gate: PermissionGate) -> bool {
        match gate {
            PermissionGate::Accessibility => self.accessibility,
            PermissionGate::InputMonitoring => self.input_monitoring,
        }
    }

    fn insert(&mut self, gate: PermissionGate) {
        match gate {
            PermissionGate::Accessibility => self.accessibility = true,
            PermissionGate::InputMonitoring => self.input_monitoring = true,
        }
    }
}

impl PermissionGate {
    /// The first permission still missing, in the order they are asked for.
    pub(super) fn missing(status: &AgentStatus) -> Option<Self> {
        Self::next(status, Dismissed::default())
    }

    /// The screen to show: the first missing permission not put off yet.
    pub(super) fn next(status: &AgentStatus, dismissed: Dismissed) -> Option<Self> {
        [
            (!status.accessibility_granted, Self::Accessibility),
            (!status.input_monitoring_granted, Self::InputMonitoring),
        ]
        .into_iter()
        .find(|(missing, gate)| *missing && !dismissed.contains(*gate))
        .map(|(_, gate)| gate)
    }

    pub(super) fn headline(self) -> SharedString {
        match self {
            Self::Accessibility => tr!("permissions.accessibility_permission_required"),
            Self::InputMonitoring => tr!("permissions.input_monitoring_permission_required"),
        }
    }

    fn reason(self) -> SharedString {
        match self {
            Self::Accessibility => tr!("permissions.accessibility_permission_description"),
            Self::InputMonitoring => tr!("permissions.input_monitoring_permission_reason"),
        }
    }

    fn instructions(self) -> SharedString {
        match self {
            Self::Accessibility => tr!("permissions.accessibility_agent_instructions"),
            Self::InputMonitoring => tr!("permissions.input_monitoring_agent_instructions"),
        }
    }

    fn afterwards(self) -> SharedString {
        match self {
            Self::Accessibility => tr!("permissions.permission_applies_without_restart"),
            Self::InputMonitoring => tr!("permissions.input_monitoring_applies_by_itself"),
        }
    }

    fn skip(self) -> SharedString {
        match self {
            Self::Accessibility => tr!("permissions.not_now_use_dpi_and_other_features_only"),
            Self::InputMonitoring => tr!("common.not_now"),
        }
    }

    /// What System Settings calls the page.
    fn page(self) -> SharedString {
        match self {
            Self::Accessibility => tr!("permissions.accessibility"),
            Self::InputMonitoring => tr!("permissions.input_monitoring"),
        }
    }

    /// Open the page of System Settings that holds the switch.
    ///
    /// The *agent* raises the Accessibility prompt: it owns the hook, so the
    /// system dialog must name and authorize it, not the GUI. It asks for Input
    /// Monitoring when it starts, which is what puts it in that list.
    pub(super) fn request(self, cx: &mut App) {
        match self {
            Self::Accessibility => {
                if let Some(state) = AppState::try_global(cx) {
                    state.read(cx).request_accessibility_prompt();
                }
                permissions::open_pane(Permission::Accessibility);
            }
            Self::InputMonitoring => permissions::open_pane(Permission::InputMonitoring),
        }
    }

    /// The fail-closed screen, drawn as an empty-state sheet: the state as an
    /// orange square and a word (the one thing that needs the user on this
    /// screen), the reason, what the switch looks like, the one move, and a
    /// quiet way out.
    pub(super) fn screen(self, cx: &mut Context<AppView>) -> impl IntoElement {
        let pal = theme::palette(cx);
        let text = |content: SharedString| {
            div()
                .max_w(ContentWidth::Narrow.rems())
                .text_body()
                .text_color(pal.text_muted)
                .child(content)
        };
        status::notice_frame(
            StatusMark::Live,
            tr!("common.action_required"),
            self.headline(),
            v_flex()
                .gap(px(16.))
                .child(text(self.reason()))
                .child(text(self.instructions()))
                .when(cfg!(target_os = "macos"), |body| {
                    body.child(switch_picture(self.page(), pal))
                })
                .child(h_flex().child(widgets::primary_button(
                    "open-permission",
                    tr!("permissions.open_system_settings_to_grant_access"),
                    pal,
                    move |_, _, cx| self.request(cx),
                )))
                .child(
                    div()
                        .text_caption()
                        .text_color(pal.text_muted)
                        .child(self.afterwards()),
                )
                .child(
                    h_flex().child(dsm::bracketed(
                        "skip-permission",
                        pal,
                        BaseButton::new("skip-permission")
                            .accessibility_label(self.skip())
                            .h(px(24.))
                            .px_1()
                            .border_1()
                            .border_color(gpui::transparent_black())
                            .text_caption()
                            .text_color(pal.text_muted)
                            .cursor_pointer()
                            .focus_visible(move |s| s.border_color(pal.ink))
                            .child(self.skip())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dismissed_gates.insert(self);
                                cx.notify();
                            })),
                    )),
                ),
            pal,
        )
        .size_full()
    }
}

/// The row to look for in System Settings, drawn with its switch already on:
/// the page's name, then the agent's icon, its name and the switch, which an
/// orange frame points out. A picture, so nothing in it takes the pointer.
fn switch_picture(page: SharedString, pal: Palette) -> impl IntoElement {
    v_flex()
        .debug_selector(|| "permission-switch-picture".into())
        .w_full()
        .rounded(px(10.))
        .border_1()
        .border_color(pal.rule_soft)
        .bg(pal.sidebar)
        .child(
            div()
                .px_3()
                .py_2()
                .border_b_1()
                .border_color(pal.rule_soft)
                .text_caption()
                .text_color(pal.text_muted)
                .child(page),
        )
        .child(
            h_flex()
                .px_3()
                .py_2()
                .gap_3()
                .items_center()
                .child(img(app_assets::LOGO).size(px(28.)).flex_none())
                .child(
                    div()
                        .flex_1()
                        .text_body()
                        .text_color(pal.text_primary)
                        .child(Helper::Agent.display_name()),
                )
                .child(
                    div()
                        .flex_none()
                        .p(px(4.))
                        .border_2()
                        .border_color(accent())
                        .child(
                            h_flex()
                                .w(px(38.))
                                .h(px(22.))
                                .p(px(2.))
                                .justify_end()
                                .rounded_full()
                                .bg(rgb(SWITCH_ON))
                                .child(div().size(px(18.)).rounded_full().bg(rgb(SWITCH_KNOB))),
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use openlogi_ipc::InventoryHealth;

    fn status(accessibility: bool, input_monitoring: bool) -> AgentStatus {
        AgentStatus {
            accessibility_granted: accessibility,
            hook_installed: accessibility,
            launch_at_login: true,
            inventory: InventoryHealth::Ready,
            protocol_version: 0,
            agent_version: String::new(),
            input_monitoring_granted: input_monitoring,
            hid_open_failures: !input_monitoring,
        }
    }

    #[test]
    fn a_missing_input_monitoring_grant_is_asked_for() {
        let mut dismissed = Dismissed::default();
        assert_eq!(
            PermissionGate::next(&status(false, false), dismissed),
            Some(PermissionGate::Accessibility)
        );
        assert_eq!(
            PermissionGate::next(&status(true, false), dismissed),
            Some(PermissionGate::InputMonitoring)
        );
        assert_eq!(PermissionGate::next(&status(true, true), dismissed), None);

        // Putting one off still asks for the other.
        dismissed.insert(PermissionGate::Accessibility);
        assert_eq!(
            PermissionGate::next(&status(false, false), dismissed),
            Some(PermissionGate::InputMonitoring)
        );
    }
}
