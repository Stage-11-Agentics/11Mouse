//! Small leaf UI pieces shared between the Home and device-detail screens:
//! the sheet buttons, the connectivity status word, and the labels that name
//! a device's kind, route and transport.

use gpui::{
    App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement as _, Styled, Window, div, px,
};
use gpui_base::Button as BaseButton;
use gpui_component::{Icon, IconName};
use openlogi_core::device::DeviceKind;
use openlogi_core::hid::DeviceRoute;

use super::AppView;
use crate::state::AppState;
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, StatusMark, Typography as _};

/// Horizontal inset of a sheet button's label.
const BUTTON_PAD_X: f32 = 14.;

/// What a sheet button says about itself: the screen's one move (inverted)
/// or any other action (a ruled outline).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonWeight {
    Outline,
    Primary,
}

/// The sheet's button: a square box at the control height, brackets outside
/// its corners under the pointer, the label dimmed while the mouse is down.
fn sheet_button(
    id: impl Into<ElementId>,
    label: SharedString,
    leading: Option<IconName>,
    weight: ButtonWeight,
    pal: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    let id = id.into();
    let (fill, ink) = match weight {
        ButtonWeight::Outline => (pal.page, pal.text_primary),
        ButtonWeight::Primary => (pal.inv_bg, pal.inv_fg),
    };
    let edge = match weight {
        ButtonWeight::Outline => pal.border,
        ButtonWeight::Primary => pal.inv_bg,
    };
    let button = BaseButton::new(id.clone())
        .accessibility_label(label.clone())
        .flex_none()
        .gap_1p5()
        .h(px(theme::CONTROL_H))
        .px(px(BUTTON_PAD_X))
        .border_1()
        .border_color(edge)
        .bg(fill)
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .whitespace_nowrap()
        .cursor_pointer()
        // Armed: the label dims while the mouse is down. Nothing moves and
        // nothing fills.
        .active(move |style| style.text_color(ink.opacity(0.55)))
        .focus_visible(move |style| match weight {
            ButtonWeight::Outline => style.border_color(pal.ink),
            ButtonWeight::Primary => style.border_color(pal.inv_fg),
        })
        .children(leading.map(|icon| Icon::new(icon).size(px(14.)).flex_none()))
        .child(label)
        .on_click(on_click);
    dsm::bracketed(format!("sheet-button:{id:?}"), pal, button)
}

/// A ruled outline button with brackets on hover: every action that is not
/// the screen's one move.
pub(super) fn outline_button(
    id: impl Into<ElementId>,
    label: SharedString,
    pal: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    sheet_button(id, label, None, ButtonWeight::Outline, pal, on_click)
}

/// The screen's one move: an inverted button with brackets on hover.
pub(super) fn primary_button(
    id: impl Into<ElementId>,
    label: SharedString,
    pal: Palette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> gpui::Div {
    sheet_button(id, label, None, ButtonWeight::Primary, pal, on_click)
}

/// "‹ Devices" on the detail screen; returns to the gallery without changing
/// the active-device selection. The chevron is the content (a direction), so
/// it stays.
pub(super) fn back_button(cx: &mut gpui::Context<AppView>) -> impl IntoElement {
    let view = cx.entity();
    let pal = theme::palette(cx);
    sheet_button(
        "detail-back",
        tr!("device.devices"),
        Some(IconName::ChevronLeft),
        ButtonWeight::Outline,
        pal,
        move |_, _, cx| view.update(cx, AppView::go_home),
    )
}

/// Settings button in the Home header: opens the Settings window.
pub(super) fn settings_button(pal: Palette) -> impl IntoElement {
    outline_button("home-settings", tr!("app.settings"), pal, |_, _, cx| {
        crate::windows::settings::open(cx);
    })
}

/// The Home screen's one move: open the pairing window. The empty state
/// carries its own equivalent, so this never floats alone in an empty header.
pub(super) fn add_device_button(pal: Palette) -> impl IntoElement {
    primary_button(
        "header-add-device",
        tr!("pairing.add_device"),
        pal,
        |_, _, cx| {
            crate::windows::add_device::open(cx);
        },
    )
}

pub(super) fn main_window_title(show_device: bool, cx: &gpui::Context<AppView>) -> SharedString {
    if !show_device {
        return SharedString::from(openlogi_core::brand::APP_NAME);
    }
    AppState::try_global(cx)
        .map(|state| state.read(cx))
        .and_then(AppState::current_record)
        .map_or_else(
            || SharedString::from(openlogi_core::brand::APP_NAME),
            |record| {
                SharedString::from(format!(
                    "{} - {}",
                    openlogi_core::brand::APP_NAME,
                    record.display_name
                ))
            },
        )
}

/// `■ CONNECTED` or `□ OFFLINE`: the state is the square and the word, never
/// a hue.
pub(super) fn connectivity_status(online: bool, pal: Palette) -> gpui::Div {
    if online {
        dsm::status(StatusMark::On, tr!("device.connected"), pal)
    } else {
        dsm::status(StatusMark::Off, tr!("device.offline"), pal)
    }
}

/// A transport glyph in ink beside its mono word: `⌁ BOLT`. The glyph is the
/// transport's own mark, so it is content rather than decoration.
pub(super) fn transport_mark(path: &'static str, pal: Palette) -> gpui::Div {
    gpui_component::h_flex()
        .flex_none()
        .items_center()
        .gap_1()
        .child(
            gpui::svg()
                .path(path)
                .size(px(12.))
                .flex_none()
                .text_color(pal.text_primary),
        )
        .child(dsm::mono_value(transport_word(path), pal))
}

/// The one-word name of the transport a connection glyph stands for.
pub(super) fn transport_word(path: &str) -> SharedString {
    match path {
        "action-icons/bolt.svg" => tr!("device.bolt"),
        "action-icons/unifying.svg" => tr!("device.unifying"),
        "action-icons/usb.svg" => tr!("device.usb"),
        _ => tr!("device.bluetooth"),
    }
}

/// A mono separator dot between meta values.
pub(super) fn meta_dot(pal: Palette) -> gpui::Div {
    div()
        .flex_none()
        .text_placard()
        .text_color(pal.text_dim)
        .child("·")
}

pub(super) fn route_label(route: Option<&DeviceRoute>) -> String {
    match route {
        Some(DeviceRoute::Bolt { .. }) => tr!("device.bolt_receiver").to_string(),
        Some(DeviceRoute::Unifying { .. }) => tr!("device.unifying_receiver").to_string(),
        Some(DeviceRoute::Direct { .. } | DeviceRoute::RawHid { .. }) => {
            tr!("device.direct_connection").to_string()
        }
        None => tr!("common.unavailable").to_string(),
    }
}

pub(super) fn kind_label(kind: DeviceKind) -> String {
    match kind {
        DeviceKind::Mouse => tr!("device.mouse").to_string(),
        DeviceKind::Keyboard => tr!("device.keyboard").to_string(),
        DeviceKind::Numpad => tr!("device.numpad").to_string(),
        DeviceKind::Presenter => tr!("device.presenter").to_string(),
        DeviceKind::Remote => tr!("device.remote").to_string(),
        DeviceKind::Trackball => tr!("device.trackball").to_string(),
        DeviceKind::Touchpad => tr!("device.touchpad").to_string(),
        DeviceKind::Tablet => tr!("device.tablet").to_string(),
        DeviceKind::Gamepad => tr!("device.gamepad").to_string(),
        DeviceKind::Joystick => tr!("device.joystick").to_string(),
        DeviceKind::Headset => tr!("device.headset").to_string(),
        DeviceKind::Camera => tr!("camera.camera").to_string(),
        DeviceKind::Unknown => tr!("device.device").to_string(),
        DeviceKind::Light => tr!("device.lighting").to_string(),
    }
}
