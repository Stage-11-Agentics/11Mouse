//! The Home (device gallery) screen: its title block, switchable
//! grid/list/carousel layouts, and the loading/empty states shown before the
//! agent reports an inventory.

mod views;

pub(super) use views::{device_gallery, ordered_device_indices};

use std::sync::Arc;

use gpui::{
    Anchor, AnyElement, App, AppContext as _, Context, Div, ElementId, Hsla, InteractiveElement,
    IntoElement, ParentElement, Rems, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled, Window, canvas, div, fill, img, point, prelude::FluentBuilder as _, px, rems,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    Icon, IconName, Selectable, WindowExt as _,
    button::ButtonVariant,
    dialog::DialogButtonProps,
    h_flex,
    input::InputState,
    menu::{DropdownMenu, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
    v_flex,
};
use openlogi_core::config::{DeviceViewMode, LightSettings};
use openlogi_core::device::{DeviceKind, DeviceTransports};
use openlogi_core::hid::DeviceRoute;

use super::AppView;
use super::status::{loading_body, notice_body, notice_frame};
use super::widgets::{
    add_device_button, connectivity_status, kind_label, meta_dot, primary_button, route_label,
    settings_button, transport_mark,
};
use crate::features::lighting::visual as light_visual;
use crate::services::assets::GlowGeometry;
use crate::state::{AppState, DeviceRecord};
use crate::ui::battery::{BatteryIndicator, glance_hint};
use crate::ui::components::control_input;
use crate::ui::dsm;
use crate::ui::theme::{self, ContentWidth, Palette, StatusMark, Typography as _};

/// Side inset of the Home sheet. The title block and the gallery share it, so
/// the title and the first card start on one line.
pub(super) const SHEET_PAD_X: Rems = rems(2.);
/// Space above the title block's placard.
const SHEET_PAD_TOP: Rems = rems(1.5);
/// Width reserved for the `ACTIVE` word on every card, so the active card's
/// meta row is laid out exactly like the others.
const ACTIVE_SLOT_W: f32 = 40.;
/// Edge of the reserved corner slot for a card's action menu.
const MENU_SLOT: f32 = 22.;

/// Home title block: the `00 / DEVICES` placard, the title, the device and
/// connection counts as its lede, and a rule across the sheet — with the
/// layout switcher, Settings, and Add Device seated on the lede's line at
/// the right. Every line is always present and never wraps, so the block
/// keeps one height and the gallery under it never shifts.
///
/// Drawn from the sheet kit's parts rather than [`dsm::title_block`]: that
/// block has no slot beside its lede, and laying the controls over it would
/// let them collide with the lede in a narrow window. Here the lede column
/// gives way (it truncates) and the controls keep their size.
pub(super) fn home_header(cx: &mut Context<AppView>) -> impl IntoElement {
    let pal = theme::palette(cx);
    let (device_count, connected_count) = AppState::try_read(cx).map_or((0, 0), |state| {
        let devices = state.devices();
        (
            devices.len(),
            devices.iter().filter(|record| record.online).count(),
        )
    });
    let current_mode = AppState::try_read(cx).map_or(DeviceViewMode::Grid, |state| {
        state.app_settings().device_view_mode
    });
    let view = cx.entity();
    let device_count_label = if device_count == 1 {
        tr!("device.device_count_singular", count => device_count)
    } else {
        tr!("device.device_count_plural", count => device_count)
    };
    let lede: SharedString = format!(
        "{device_count_label} · {}",
        tr!("device.connected_count", count => connected_count)
    )
    .into();
    v_flex()
        .flex_none()
        .w_full()
        .px(SHEET_PAD_X)
        .pt(SHEET_PAD_TOP)
        .gap(px(4.))
        .child(dsm::mono_label(
            format!("00 / {}", tr!("device.devices")),
            pal,
        ))
        .child(
            h_flex()
                .w_full()
                .items_end()
                .justify_between()
                .gap(px(24.))
                .child(
                    v_flex()
                        .min_w_0()
                        .gap(px(4.))
                        .child(
                            div()
                                .truncate()
                                .text_title()
                                .text_color(pal.text_primary)
                                .child(tr!("device.devices")),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_body()
                                .text_color(pal.text_muted)
                                .child(lede),
                        ),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .items_center()
                        .gap(px(12.))
                        .child(views::device_view_switcher(current_mode, view, pal))
                        .child(settings_button(pal))
                        .child(add_device_button(pal)),
                ),
        )
        .child(div().pt(px(12.)).w_full().child(dsm::rule(pal)))
}

/// Opacity the lighting colour is painted at over the device image, in both the
/// home gallery and the device-detail model.
const GLOW_OPACITY: f32 = 0.6;

/// The inter-key glow geometry and tinted colour for `record`, or `None` unless
/// it's a keyboard with lighting enabled and a depot that ships a baked mask.
/// The geometry is painted live by [`glow_canvas`] — no pre-rendered PNG, so a
/// colour change costs no new texture.
pub(crate) fn keyboard_glow(
    state: &AppState,
    record: &DeviceRecord,
) -> Option<(Arc<GlowGeometry>, Hsla)> {
    if record.kind != DeviceKind::Keyboard {
        return None;
    }
    let lighting = state
        .lighting_for(&record.config_key, &record.route_key)
        .filter(|l| l.enabled)?;
    let geom = record.asset.as_ref()?.glow.clone()?;
    let (r, g, b) = lighting.color.components();
    let color = gpui::Rgba {
        r: f32::from(r) / 255.,
        g: f32::from(g) / 255.,
        b: f32::from(b) / 255.,
        a: GLOW_OPACITY,
    };
    Some((geom, color.into()))
}

/// Paint a keyboard's baked inter-key holes in its lighting colour, scaled with
/// a contain-fit so the holes register with the keys at any render size. A
/// `canvas` of tinted quads — no pre-rendered PNG and no per-colour texture, so
/// the runtime footprint is just the depot's small segment list (#272).
pub(crate) fn glow_canvas(geom: Arc<GlowGeometry>, color: Hsla) -> impl IntoElement {
    canvas(
        move |_, _, _| (geom, color),
        move |bounds, (geom, color), window, _| {
            let bw = f32::from(bounds.size.width);
            let bh = f32::from(bounds.size.height);
            if bw <= 0. || bh <= 0. {
                return;
            }
            // Contain-fit a `geom.aspect` box inside the bounds, matching the
            // device image's object-fit so the holes line up with the keys.
            let (rw, rh) = if bw / bh > geom.aspect {
                (bh * geom.aspect, bh)
            } else {
                (bw, bw / geom.aspect)
            };
            let ox = f32::from(bounds.origin.x) + (bw - rw) / 2.;
            let oy = f32::from(bounds.origin.y) + (bh - rh) / 2.;
            for s in &geom.segments {
                let quad = gpui::Bounds {
                    origin: point(px(ox + s.x * rw), px(oy + s.y * rh)),
                    size: gpui::size(px((s.w * rw).max(1.)), px((s.h * rh).max(1.))),
                };
                window.paint_quad(fill(quad, color));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// What a card says about a device beyond its record: whether it is the
/// active device, and whether OpenLogi manages it.
#[derive(Clone, Copy)]
pub(super) struct CardMarks {
    /// The functionally active device (hook bindings, DPI follow it).
    pub active: bool,
    /// "Manage this device" is on.
    pub managed: bool,
}

/// A device card in the Home grid and carousel: a square ruled sheet with
/// the photo stage, a hairline, the name, a mono identity line, and one mono
/// meta row (connection, transport, battery, `ACTIVE`). The active card adds
/// a 2 px ink rule along its top edge; every card reserves that rule, its
/// `ACTIVE` slot and its menu slot, so no card is laid out differently from
/// another. Returns an unstyled semantic button so the gallery can add its
/// activation handler (and brackets) without giving up keyboard behaviour.
fn device_card(
    record: &DeviceRecord,
    marks: CardMarks,
    glow: Option<(Arc<GlowGeometry>, Hsla)>,
    light_enabled: bool,
    light_settings: LightSettings,
    pal: Palette,
) -> BaseButton {
    BaseButton::new((ElementId::from("device-card"), record.record_key()))
        .w_full()
        .flex_col()
        .items_stretch()
        .justify_start()
        .border_1()
        .border_color(pal.border)
        .bg(pal.page)
        .child(active_rule(marks.active, pal))
        .child(
            div()
                .w_full()
                .h(px(theme::GALLERY_PHOTO_H))
                .px_4()
                .pt_3()
                .pb_2()
                .child(
                    div()
                        .relative()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        // The green hardware LED is baked into several product
                        // renders. Dimming the complete render is the only
                        // truthful treatment available for an offline card
                        // without generating a second asset that edits the
                        // manufacturer's artwork.
                        .opacity(if record.online { 1. } else { 0.38 })
                        .when_some(glow, |this, (geom, color)| {
                            this.child(glow_canvas(geom, color))
                        })
                        .child(device_image(record, light_enabled, light_settings, pal)),
                ),
        )
        .child(dsm::rule_soft(pal))
        .child(card_identity(record, marks, pal).px_4().pt_3().pb(px(14.)))
}

/// The 2 px rule that marks the active card. Every card reserves it; only the
/// active one inks it.
fn active_rule(active: bool, pal: Palette) -> Div {
    div()
        .flex_none()
        .w_full()
        .h(px(2.))
        .when(active, |rule| rule.bg(pal.ink))
}

/// The identity block shared by the gallery card and the list row: the name
/// (with the action-menu slot beside it), the mono identity line (with
/// `□ UNMANAGED` when OpenLogi leaves the device alone), and the meta row.
/// Three rows on every card, whatever the device reports.
fn card_identity(record: &DeviceRecord, marks: CardMarks, pal: Palette) -> Div {
    v_flex()
        .w_full()
        .min_w_0()
        .gap(px(6.))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_subheading()
                        .text_color(pal.text_primary)
                        .child(record.display_name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .size(px(MENU_SLOT))
                        .when(record.persistent, |slot| {
                            slot.child(device_menu_button(record, pal))
                        }),
                ),
        )
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    dsm::mono_label(identity_line(record), pal)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .when(!marks.managed, |line| {
                    line.child(dsm::status(StatusMark::Off, tr!("device.unmanaged"), pal))
                }),
        )
        .child(meta_row(record, marks.active, pal))
}

/// The mono identity line under the name: the device class, preceded by the
/// model when the user has renamed the device.
fn identity_line(record: &DeviceRecord) -> SharedString {
    match custom_model_subtitle(record) {
        Some(model) => format!("{model} · {}", kind_label(record.kind)).into(),
        None => kind_label(record.kind).into(),
    }
}

/// The card's mono meta row: `■ CONNECTED · ⌁ BOLT · 84%`, with the `ACTIVE`
/// word right-aligned in a slot every card reserves.
fn meta_row(record: &DeviceRecord, active: bool, pal: Palette) -> Div {
    h_flex()
        .w_full()
        .min_w_0()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            h_flex()
                .min_w_0()
                .overflow_hidden()
                .items_center()
                .gap(px(6.))
                .child(connectivity_status(record.online, pal))
                .child(meta_dot(pal))
                .child(transport_glance(record, pal))
                .child(meta_dot(pal))
                .child(battery_glance(record, pal)),
        )
        .child(
            div()
                .flex_none()
                .w(px(ACTIVE_SLOT_W))
                .flex()
                .justify_end()
                .when(active, |slot| {
                    slot.child(dsm::mono_value(tr!("device.active"), pal))
                }),
        )
}

/// The connection glyph for `record`: a camera is always on the cable.
fn record_connection_icon(record: &DeviceRecord) -> &'static str {
    if matches!(record.kind, DeviceKind::Camera) {
        "action-icons/usb.svg"
    } else {
        connection_icon_path(
            record.route.as_ref(),
            record.model_info.as_ref().map(|model| &model.transports),
        )
    }
}

/// The transport glyph and its word, with the full connection summary
/// (receiver, channel) on its hover tip. A device the agent has no route to
/// shows `—`: the glyph would only be a guess (the default mark for an
/// unknown transport is Bluetooth), and the word must not assert it.
fn transport_glance(record: &DeviceRecord, pal: Palette) -> impl IntoElement {
    let hint: SharedString = format!(
        "{} · {}",
        if record.online {
            tr!("device.connected")
        } else {
            tr!("device.offline")
        },
        connection_summary(record)
    )
    .into();
    let known = record.route.is_some() || matches!(record.kind, DeviceKind::Camera);
    div()
        .id((ElementId::from("transport-glance"), record.record_key()))
        .flex_none()
        .child(if known {
            transport_mark(record_connection_icon(record), pal)
        } else {
            dsm::mono_label("—", pal)
        })
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
}

/// The battery as a mono value, with the status and last-known words on its
/// hover tip. A device that reports no battery shows `—` in the same place.
fn battery_glance(record: &DeviceRecord, pal: Palette) -> AnyElement {
    let Some(battery) = record.battery.as_ref() else {
        return dsm::mono_label("—", pal).flex_none().into_any_element();
    };
    let hint: SharedString = glance_hint(battery, record.online).into();
    div()
        .id((ElementId::from("battery-glance"), record.record_key()))
        .flex_none()
        .child(BatteryIndicator::meta(battery, record.online))
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .into_any_element()
}

/// The model name under a custom display name; `None` when the name already
/// is the model.
pub(super) fn custom_model_subtitle(record: &DeviceRecord) -> Option<SharedString> {
    (record.display_name != record.model_name).then(|| record.model_name.clone().into())
}

/// The card's action menu — rename, and for an offline device, delete. One
/// builder serves both the corner menu button and the card's context menu.
pub(super) fn device_menu(
    record: &DeviceRecord,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    let record_key = record.record_key();
    let custom_name = if record.display_name == record.model_name {
        String::new()
    } else {
        record.display_name.clone()
    };
    let model_name = record.model_name.clone();
    let display_name = record.display_name.clone();
    // A live device would simply re-register on the next inventory snapshot,
    // so deletion is only offered once it is offline.
    let deletable = record.persistent && !record.online;
    move |menu, _window, _cx| {
        let menu = menu.item(PopupMenuItem::new(tr!("common.rename_dialog")).on_click({
            let record_key = record_key.clone();
            let custom_name = custom_name.clone();
            let model_name = model_name.clone();
            move |_, window, cx| {
                open_rename_dialog(
                    window,
                    cx,
                    record_key.clone(),
                    custom_name.clone(),
                    model_name.clone(),
                );
            }
        }));
        if !deletable {
            return menu;
        }
        menu.item(PopupMenuItem::separator()).item(
            PopupMenuItem::new(tr!("device.delete_device_dialog")).on_click({
                let record_key = record_key.clone();
                let display_name = display_name.clone();
                move |_, window, cx| {
                    open_delete_confirmation(window, cx, record_key.clone(), display_name.clone());
                }
            }),
        )
    }
}

/// The card corner's ellipsis button, opening the same menu the card offers
/// on right-click. Brackets on hover; inverted while its menu is open.
pub(super) fn device_menu_button(record: &DeviceRecord, pal: Palette) -> impl IntoElement {
    let key = record.record_key();
    dsm::bracketed(
        format!("device-menu:{key}"),
        pal,
        MenuTrigger(
            BaseButton::new((ElementId::from("device-menu"), key))
                .size(px(MENU_SLOT))
                .border_1()
                .border_color(gpui::transparent_black())
                .text_color(pal.text_muted)
                .cursor_pointer()
                .styles(move |styles| {
                    styles.selected(move |style| style.bg(pal.inv_bg).text_color(pal.inv_fg))
                })
                .focus_visible(move |style| style.border_color(pal.ink))
                .child(Icon::new(IconName::Ellipsis).size(px(14.))),
        )
        .dropdown_menu_with_anchor(Anchor::TopRight, device_menu(record)),
    )
}

/// An unstyled semantic button that can open a dropdown menu: the framework's
/// own trigger is a styled button that fills on hover, which a datasheet
/// never does. The popover marks it selected while the menu is open.
#[derive(IntoElement)]
struct MenuTrigger(BaseButton);

impl Styled for MenuTrigger {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.0.style()
    }
}

impl InteractiveElement for MenuTrigger {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.0.interactivity()
    }
}

impl Selectable for MenuTrigger {
    fn selected(self, selected: bool) -> Self {
        Self(self.0.selected(selected))
    }

    fn is_selected(&self) -> bool {
        Selectable::is_selected(&self.0)
    }
}

impl RenderOnce for MenuTrigger {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        self.0
    }
}

impl DropdownMenu for MenuTrigger {}

/// Confirm before forgetting a device: the record, its custom name, and its
/// per-device settings all go.
fn open_delete_confirmation(window: &mut Window, cx: &mut App, record_key: String, name: String) {
    window.open_alert_dialog(cx, move |alert, _, _| {
        alert
            .title(tr!("device.delete_named_device_confirmation", name => name.clone()))
            .description(tr!("device.delete_device_description"))
            .button_props(
                DialogButtonProps::default()
                    .ok_text(tr!("device.delete_device"))
                    .ok_variant(ButtonVariant::Danger)
                    .cancel_text(tr!("common.cancel"))
                    .show_cancel(true),
            )
            .on_ok({
                let record_key = record_key.clone();
                move |_event, _window, cx| {
                    AppState::apply(cx, |state| state.forget_device(&record_key));
                    true
                }
            })
    });
}

fn open_rename_dialog(
    window: &mut Window,
    cx: &mut App,
    record_key: String,
    custom_name: String,
    model_name: String,
) {
    let input = cx.new(|cx| {
        let mut input = InputState::new(window, cx).placeholder(model_name);
        input.set_value(custom_name, window, cx);
        input
    });
    window.open_dialog(cx, move |dialog, window, cx| {
        input.update(cx, |input, cx| input.focus(window, cx));
        dialog
            .w(px(420.))
            .title(tr!("device.rename_device"))
            .child(
                v_flex().gap_2().child(control_input(&input)).child(
                    div()
                        .text_caption()
                        .text_color(theme::palette(cx).text_muted)
                        .child(tr!("device.leave_blank_to_use_the_model_name")),
                ),
            )
            .button_props(
                DialogButtonProps::default()
                    .ok_text(tr!("common.save"))
                    .cancel_text(tr!("common.cancel"))
                    .show_cancel(true),
            )
            .on_ok({
                let input = input.clone();
                let record_key = record_key.clone();
                move |_, _, cx| {
                    let custom_name = input.read(cx).value().to_string();
                    AppState::apply(cx, |state| {
                        state.commit_device_custom_name(&record_key, &custom_name)
                    });
                    true
                }
            })
    });
}

fn connection_summary(record: &DeviceRecord) -> String {
    let route = route_label(record.route.as_ref());
    if matches!(
        record.route,
        Some(DeviceRoute::Bolt { .. } | DeviceRoute::Unifying { .. })
    ) {
        format!("{route} · {} {}", tr!("device.channel"), record.slot)
    } else {
        route
    }
}

/// The device photo, scaled to fit its container (object-fit contain), or a
/// neutral placeholder when the depot ships no front render.
///
/// Sized with `max_*` rather than `size_full` so the image is bounded by the
/// container but keeps its intrinsic aspect: `size_full` makes gpui's `img`
/// fall back to the raw pixel dimensions when the box can't fully constrain it,
/// which (with an `overflow_hidden` parent) cropped the device into a zoomed
/// close-up. `object_fit` defaults to `Contain`, so the whole device shows.
fn device_image(
    record: &DeviceRecord,
    light_enabled: bool,
    light_settings: LightSettings,
    pal: Palette,
) -> AnyElement {
    if record.kind == DeviceKind::Light {
        return light_visual::gallery(
            record.asset.as_ref(),
            light_visual::LightView {
                online: record.online,
                enabled: light_enabled,
            },
            light_settings,
            pal,
        )
        .into_any_element();
    }
    if let Some(path) = record
        .asset
        .as_ref()
        .and_then(|a| a.hero_image_path.clone())
    {
        return img(path).max_w_full().max_h_full().into_any_element();
    }
    // Cameras carry no depot asset, so give them a recognisable glyph on their
    // gallery card instead of the generic chip fallback.
    let icon = if matches!(record.kind, DeviceKind::Camera) {
        IconName::Eye
    } else {
        IconName::Cpu
    };
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).size_8().text_color(pal.text_muted))
        .into_any_element()
}

/// Connection-type glyph for a gallery card: a dongle for receiver-paired
/// devices, a USB mark for radio-less direct ones (a wired keyboard is only
/// ever on the cable), a Bluetooth mark for the rest.
///
/// The route says how the device is *addressed*, not what medium carries it,
/// so `Direct` alone can't pick a glyph — the firmware transport table
/// (HID++ 0x0003) disambiguates. A radio-capable device on a direct route
/// keeps the Bluetooth mark: it *may* be on a cable right now, but the
/// current link medium isn't reported, and Bluetooth is how such devices are
/// normally attached.
pub(super) fn connection_icon_path(
    route: Option<&DeviceRoute>,
    transports: Option<&DeviceTransports>,
) -> &'static str {
    match route {
        Some(DeviceRoute::Bolt { .. }) => "action-icons/bolt.svg",
        Some(DeviceRoute::Unifying { .. }) => "action-icons/unifying.svg",
        // Explicit arms (not `_`) so a new DeviceRoute variant trips the
        // compiler here, matching the exhaustive sibling `route_label`.
        Some(DeviceRoute::Direct { .. }) | None => match transports {
            // No Bluetooth radio at all ⇒ the direct link can only be the
            // cable. eQuad counts as wired-capable here: eQuad is
            // receiver-only by definition, so it is never the *direct* link —
            // an equad-only table still means this connection is a cable.
            Some(t) if (t.usb || t.equad) && !t.bluetooth && !t.btle => "action-icons/usb.svg",
            // Unknown transports (no 0x0003 snapshot, or an all-false table)
            // keep the old default.
            _ => "action-icons/bluetooth.svg",
        },
        Some(DeviceRoute::RawHid { .. }) => "action-icons/usb.svg",
    }
}

/// Home body while the agent's first enumeration is still in flight: the
/// device set is *unknown*, not empty, so this keeps the quiet loading frame
/// rather than flashing the add-device empty state (icon, headline, CTA) at a
/// user whose devices are about to appear. Swaps to the gallery, to
/// [`device_empty_state`], or to [`scanning_unavailable_state`] the moment
/// the agent reports where its enumeration landed.
pub(super) fn device_scanning_state(cx: &App) -> Div {
    loading_body(tr!("agent.scanning_for_devices"), cx)
        .flex_1()
        .w_full()
        .min_h_0()
}

/// Home body when the agent reports enumeration as broken
/// ([`InventoryHealth::Unavailable`](openlogi_ipc::InventoryHealth::Unavailable)): scanning
/// never completed and won't
/// just by waiting, so showing a spinner (or claiming "no devices") would
/// both be wrong. The agent keeps retrying and a recovery flows back in as a
/// regular snapshot.
pub(super) fn scanning_unavailable_state(cx: &App) -> Div {
    notice_body(
        tr!("common.unavailable"),
        tr!("agent.device_scanning_is_unavailable"),
        tr!("agent.device_scan_failure_description"),
        None,
        cx,
    )
    .flex_1()
    .w_full()
    .min_h_0()
}

/// Body shown when the agent has completed an enumeration and found no
/// devices. The polling keeps running and `AppView`'s `AppState` observer
/// swaps the device UI back in the moment one appears, so this is purely a
/// wait-and-pair placeholder: an empty-state sheet whose one move is Add
/// Device.
pub(super) fn device_empty_state(cx: &App) -> Div {
    let pal = theme::palette(cx);
    notice_frame(
        StatusMark::Off,
        tr!("device.device_count_plural", count => 0),
        tr!("device.no_devices_connected"),
        v_flex()
            .gap(px(16.))
            .child(
                div()
                    .max_w(ContentWidth::Narrow.rems())
                    .text_body()
                    .text_color(pal.text_muted)
                    .child(tr!("device.device_connection_help")),
            )
            .child(h_flex().child(primary_button(
                "empty-add-device",
                tr!("pairing.add_device"),
                pal,
                |_, _, cx| crate::windows::add_device::open(cx),
            )))
            .child(
                div()
                    .text_caption()
                    .text_color(pal.text_muted)
                    .child(tr!("device.quit_logi_options_hid_access")),
            ),
        pal,
    )
    .flex_1()
    .w_full()
    .min_h_0()
}

#[cfg(test)]
mod tests {
    use gpui::{Context, Render, TestAppContext};
    use openlogi_core::device::{BatteryInfo, BatteryLevel, BatteryStatus};

    use super::*;
    use crate::app::tests::record;

    /// Debug selectors for the cards under test (they must be `'static`).
    const CARDS: [&str; 4] = ["card-0", "card-1", "card-2", "card-3"];

    struct CardsHarness {
        cards: Vec<(DeviceRecord, CardMarks)>,
    }

    impl Render for CardsHarness {
        fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let pal = theme::palette(cx);
            h_flex()
                .items_start()
                .gap_4()
                .children(self.cards.iter().zip(CARDS).map(|((record, marks), name)| {
                    div()
                        .w(px(320.))
                        .debug_selector(move || name.to_string())
                        .child(device_card(
                            record,
                            *marks,
                            None,
                            false,
                            LightSettings::default(),
                            pal,
                        ))
                }))
        }
    }

    /// Nothing jumps: the active rule, the `ACTIVE` word, `UNMANAGED`, a
    /// renamed device's model, a missing battery, and the menu slot are all
    /// reserved, so every card in the gallery has exactly one shape.
    #[gpui::test]
    fn every_gallery_card_keeps_one_shape(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let mut plain = record(DeviceKind::Mouse, None);
        plain.battery = Some(BatteryInfo {
            percentage: 84,
            level: BatteryLevel::Good,
            status: BatteryStatus::Discharging,
        });
        let mut offline = record(DeviceKind::Keyboard, None);
        offline.online = false;
        offline.persistent = false;
        let mut renamed = record(DeviceKind::Trackball, None);
        renamed.display_name = "Desk trackball".to_string();
        renamed.battery = Some(BatteryInfo {
            percentage: 0,
            level: BatteryLevel::Unknown,
            status: BatteryStatus::Charging,
        });
        let camera = record(DeviceKind::Camera, None);
        let cards = vec![
            (
                plain,
                CardMarks {
                    active: true,
                    managed: true,
                },
            ),
            (
                offline,
                CardMarks {
                    active: false,
                    managed: false,
                },
            ),
            (
                renamed,
                CardMarks {
                    active: false,
                    managed: true,
                },
            ),
            (
                camera,
                CardMarks {
                    active: true,
                    managed: false,
                },
            ),
        ];
        let (_, cx) = cx.add_window_view(move |_, _| CardsHarness { cards });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let first = cx.debug_bounds(CARDS[0]).expect("first card painted");
        for name in &CARDS[1..] {
            let card = cx.debug_bounds(name).expect("card painted");
            assert_eq!(card.size, first.size, "{name} differs from the first card");
        }
    }
}
