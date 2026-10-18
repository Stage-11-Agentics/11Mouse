//! Permissions settings page (macOS / Linux).

use gpui::{App, ParentElement as _};
#[cfg(target_os = "macos")]
use gpui::{IntoElement, SharedString, Styled as _, div, px};
#[cfg(target_os = "macos")]
use gpui_component::h_flex;
#[cfg(target_os = "macos")]
use openlogi_permissions::Permission;
use openlogi_permissions::{self as permissions, PermissionStatus};

use super::sheet::{self, Sheet};
#[cfg(target_os = "macos")]
use crate::state::AppState;
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, StatusMark};
#[cfg(target_os = "macos")]
use crate::windows::SheetButton;

/// A slot wide enough for the widest status word (`NOT REQUESTED`), so the
/// action button beside it never moves when the status changes.
#[cfg(target_os = "macos")]
const STATUS_SLOT_W: f32 = 112.;

#[cfg_attr(
    not(target_os = "macos"),
    expect(
        unused_variables,
        reason = "`has_camera` only gates a macOS row; Linux has one device-access row"
    )
)]
pub(super) fn sheet(has_camera: bool, cx: &App) -> Sheet {
    let pal = theme::palette(cx);
    let rows = sheet::rows();

    #[cfg(target_os = "macos")]
    let rows = {
        // The agent owns the hook, so these are *its* grants, reported over
        // IPC; while not connected the state is genuinely unknown, not denied.
        let agent = AppState::try_global(cx)
            .map(|state| state.read(cx))
            .and_then(AppState::agent_status);
        let accessibility = match agent {
            Some(status) if status.accessibility_granted => PermissionStatus::Granted,
            Some(_) => PermissionStatus::Denied,
            None => PermissionStatus::Unknown,
        };
        let rows = rows
            .child(permission_row(
                "perm-accessibility",
                tr!("permissions.accessibility"),
                tr!("permissions.accessibility_permission_requirement"),
                Permission::Accessibility,
                accessibility,
                pal,
            ))
            .child(input_monitoring_row(cx, pal))
            .child(permission_row(
                "perm-bluetooth",
                tr!("permissions.bluetooth"),
                tr!("permissions.bluetooth_permission_description"),
                Permission::Bluetooth,
                permissions::bluetooth(),
                pal,
            ));
        // Camera access is only worth asking for once a Logitech webcam is
        // actually connected — it then appears on the main page, and granting
        // access turns on its live preview.
        if has_camera {
            rows.child(permission_row(
                "perm-camera",
                tr!("camera.camera"),
                tr!("permissions.camera_permission_description"),
                Permission::Camera,
                permissions::camera(),
                pal,
            ))
        } else {
            rows
        }
    };

    #[cfg(target_os = "linux")]
    let rows = {
        let status = permissions::input_device_access();
        // The hint is only shown when access is not yet granted — no noise
        // when everything is already working.
        let hint = match status {
            PermissionStatus::Denied => {
                Some(tr!("permissions.linux_input_access_denied_description"))
            }
            PermissionStatus::Unknown => {
                Some(tr!("permissions.linux_input_access_unknown_description"))
            }
            PermissionStatus::Granted => None,
        };
        rows.child(dsm::sheet_row(
            tr!("permissions.input_device_access"),
            hint,
            status_badge(status, pal),
            pal,
        ))
    };

    Sheet::new(tr!("permissions.permissions_lede")).zone(tr!("permissions.zone_privacy"), rows, pal)
}

/// Input Monitoring, with the one state the badge alone cannot express:
/// granted, yet every open is refused — an exclusive open elsewhere, or a
/// TCC session only a re-login refreshes (#704). That note joins the help.
#[cfg(target_os = "macos")]
fn input_monitoring_row(cx: &App, pal: Palette) -> impl IntoElement {
    let status = AppState::try_global(cx)
        .map(|state| state.read(cx))
        .and_then(AppState::agent_status);
    let stalled = status
        .as_ref()
        .is_some_and(|s| s.input_monitoring_granted && s.hid_open_failures);
    let badge = match status {
        Some(s) if s.input_monitoring_granted => PermissionStatus::Granted,
        Some(_) => PermissionStatus::Denied,
        None => PermissionStatus::Unknown,
    };
    let description = tr!("permissions.input_monitoring_permission_description");
    let help: SharedString = if stalled {
        format!(
            "{description}\n{}",
            tr!("permissions.input_monitoring_granted_but_unavailable")
        )
        .into()
    } else {
        description
    };
    dsm::sheet_row(
        tr!("permissions.input_monitoring"),
        Some(help),
        permission_field(
            "perm-input-monitoring",
            badge,
            Permission::InputMonitoring,
            pal,
        ),
        pal,
    )
}

#[cfg(target_os = "macos")]
fn permission_row(
    id: &'static str,
    title: SharedString,
    description: SharedString,
    permission: Permission,
    status: PermissionStatus,
    pal: Palette,
) -> impl IntoElement {
    dsm::sheet_row(
        title,
        Some(description),
        permission_field(id, status, permission, pal),
        pal,
    )
}

/// The status as a square and a word. Not granted is the one thing on this
/// page that needs the user, so it is the orange one.
fn status_badge(status: PermissionStatus, pal: Palette) -> gpui::Div {
    let (label, mark) = match status {
        PermissionStatus::Granted => (tr!("permissions.granted"), StatusMark::On),
        PermissionStatus::Denied => (tr!("permissions.not_granted"), StatusMark::Live),
        PermissionStatus::Unknown => (tr!("permissions.unknown"), StatusMark::Off),
    };
    dsm::status(mark, label, pal)
}

/// The right-side field for one permission row: live status in a reserved
/// slot plus an edged action button (a System Settings deep link, or the
/// Camera consent prompt).
#[cfg(target_os = "macos")]
fn permission_field(
    id: &'static str,
    status: PermissionStatus,
    permission: Permission,
    pal: Palette,
) -> impl IntoElement {
    // "Not determined" means never requested — Bluetooth deliberately never is
    // (BLE mice go through IOHIDManager) — so don't label it "Unknown".
    let never_requested = matches!(status, PermissionStatus::Unknown)
        && matches!(permission, Permission::Bluetooth | Permission::Camera);
    let status_el = if never_requested {
        dsm::status(StatusMark::Off, tr!("permissions.not_requested"), pal)
    } else {
        status_badge(status, pal)
    };
    let prompts_here = never_requested && matches!(permission, Permission::Camera);
    let action_label = if prompts_here {
        tr!("permissions.grant")
    } else {
        tr!("common.open")
    };

    h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(16.))
        .child(div().w(px(STATUS_SLOT_W)).child(status_el))
        .child(
            SheetButton::new(id, action_label).on_click(move |_, _, cx| {
                // Accessibility must be prompted in the agent (it owns the
                // hook); prompting in the GUI would authorize the wrong
                // binary. Other panes just deep-link to System Settings.
                if matches!(permission, Permission::Accessibility)
                    && let Some(state) = AppState::try_global(cx)
                {
                    state.read(cx).request_accessibility_prompt();
                }
                // The Camera pane only lists an app after its first
                // AVFoundation request, so a deep link can't grant it.
                if prompts_here {
                    crate::features::camera::request_camera_access(cx);
                    return;
                }
                permissions::open_pane(permission);
            }),
        )
}
