//! Switchable grid, list, and carousel layouts for the Home device gallery.

use gpui::{
    AnyElement, Context, ElementId, InteractiveElement, IntoElement, ParentElement, Rems,
    SharedString, StatefulInteractiveElement as _, Styled, div, prelude::FluentBuilder as _, px,
    rems,
};
use gpui_base::Button as BaseButton;
use gpui_component::{h_flex, menu::ContextMenuExt as _, scroll::ScrollableElement as _, v_flex};
use openlogi_core::config::DeviceViewMode;
use openlogi_core::device::DeviceKind;

use super::{
    AppView, CardMarks, SHEET_PAD_X, active_rule, card_identity, connection_summary, device_card,
    device_image, device_menu, keyboard_glow,
};
use crate::state::{AppState, DeviceRecord};
use crate::ui::battery::battery_charging_no_reading;
use crate::ui::carousel::Carousel;
use crate::ui::dsm;
use crate::ui::theme::{self, ContentWidth, Palette};

/// The three Home layouts, in switcher order.
const VIEW_MODES: [DeviceViewMode; 3] = [
    DeviceViewMode::Grid,
    DeviceViewMode::List,
    DeviceViewMode::Carousel,
];
/// Fixed width of one switcher cell: room for `CAROUSEL` in mono.
const SWITCHER_CELL_W: f32 = 84.;

/// The persisted layout switcher: `GRID | LIST | CAROUSEL` as fixed-width
/// segmented cells, the current layout inverted. Picking the current layout
/// again changes nothing, as before.
pub(super) fn device_view_switcher(
    current: DeviceViewMode,
    view: gpui::Entity<AppView>,
    pal: Palette,
) -> impl IntoElement {
    let cells = VIEW_MODES
        .iter()
        .map(|mode| (view_mode_label(*mode), *mode == current))
        .collect();
    dsm::segmented(
        "device-view",
        px(SWITCHER_CELL_W),
        cells,
        move |index, _, cx| {
            let Some(&mode) = VIEW_MODES.get(index) else {
                return;
            };
            if mode == current {
                return;
            }
            AppState::apply(cx, |state| state.commit_device_view_mode(mode));
            view.update(cx, |_, cx| cx.notify());
        },
        pal,
    )
}

fn view_mode_label(mode: DeviceViewMode) -> SharedString {
    match mode {
        DeviceViewMode::Grid => tr!("common.grid"),
        DeviceViewMode::List => tr!("common.list"),
        DeviceViewMode::Carousel => tr!("common.carousel"),
    }
}

/// Gap between gallery cards: wider than twice a bracket's reach, so the
/// brackets of a hovered card never touch its neighbour.
const GALLERY_GAP: Rems = rems(1.);
/// Fixed carousel width: three cards plus navigation fit the default window.
const CAROUSEL_CARD_W: Rems = rems(21.25);
/// Maximum width of the grid: three cards at their maximum width plus gaps.
const GALLERY_MAX_W: Rems = rems(77.9375);

/// Render the persisted Home layout. All three modes share ordering, metadata,
/// accessibility, and active-device semantics; only spatial density changes.
pub(in crate::app) fn device_gallery(cx: &mut Context<AppView>) -> AnyElement {
    let mode = AppState::try_read(cx).map_or(DeviceViewMode::Grid, |state| {
        state.app_settings().device_view_mode
    });
    match mode {
        DeviceViewMode::Grid => device_grid(cx).into_any_element(),
        DeviceViewMode::List => device_list(cx).into_any_element(),
        DeviceViewMode::Carousel => device_carousel(cx).into_any_element(),
    }
}

/// Connected devices first, preserving AppState's deterministic route order
/// within the connected and offline groups.
pub(in crate::app) fn ordered_device_indices(records: &[DeviceRecord]) -> Vec<usize> {
    let mut indices: Vec<_> = (0..records.len()).collect();
    indices.sort_by_key(|index| !records[*index].online);
    indices
}

fn device_grid(cx: &mut Context<AppView>) -> impl IntoElement {
    let view = cx.entity();
    let pal = theme::palette(cx);
    let cards = AppState::try_read(cx).map_or_else(Vec::new, |state| {
        let active_idx = state.selected_device_index().unwrap_or(0);
        ordered_device_indices(state.devices())
            .into_iter()
            .map(|idx| {
                bracketed_card(
                    &state.devices()[idx],
                    device_card_element(state, idx, active_idx, view.clone(), pal)
                        .context_menu(device_menu(&state.devices()[idx])),
                    pal,
                )
                .min_w(theme::GALLERY_CARD_MIN_W)
                .max_w(theme::GALLERY_CARD_MAX_W)
                .flex_1()
            })
            .collect()
    });

    v_flex()
        .flex_1()
        .w_full()
        .min_h_0()
        .items_center()
        .overflow_y_scrollbar()
        .px(SHEET_PAD_X)
        .py_6()
        .child(
            h_flex()
                .w_full()
                .max_w(GALLERY_MAX_W)
                .items_stretch()
                .flex_wrap()
                .gap(GALLERY_GAP)
                .children(cards),
        )
}

fn device_list(cx: &mut Context<AppView>) -> impl IntoElement {
    let view = cx.entity();
    let pal = theme::palette(cx);
    let rows = AppState::try_read(cx).map_or_else(Vec::new, |state| {
        let active_idx = state.selected_device_index().unwrap_or(0);
        ordered_device_indices(state.devices())
            .into_iter()
            .map(|idx| {
                bracketed_card(
                    &state.devices()[idx],
                    device_list_row(state, idx, active_idx, view.clone(), pal)
                        .context_menu(device_menu(&state.devices()[idx])),
                    pal,
                )
                .w_full()
            })
            .collect()
    });

    v_flex()
        .flex_1()
        .w_full()
        .min_h_0()
        .items_center()
        .overflow_y_scrollbar()
        .px(SHEET_PAD_X)
        .py_6()
        .child(
            v_flex()
                .w_full()
                .max_w(ContentWidth::ExtraLarge.rems())
                .gap(px(12.))
                .children(rows),
        )
}

fn device_carousel(cx: &mut Context<AppView>) -> impl IntoElement {
    let view = cx.entity();
    let (order, selected) = AppState::try_read(cx).map_or_else(
        || (Vec::new(), 0),
        |state| {
            let active_idx = state.selected_device_index().unwrap_or(0);
            let order = ordered_device_indices(state.devices());
            let selected = order.iter().position(|idx| *idx == active_idx).unwrap_or(0);
            (order, selected)
        },
    );
    let render_order = order.clone();
    let select_order = order.clone();

    v_flex().flex_1().w_full().min_h_0().child(
        Carousel::new("device-carousel", CAROUSEL_CARD_W)
            .len(order.len())
            .selected(selected)
            .gap(GALLERY_GAP)
            .render_item(move |position, _, _, cx| {
                let pal = theme::palette(cx);
                let Some(state) = AppState::try_read(cx) else {
                    return div().into_any_element();
                };
                let Some(&idx) = render_order.get(position) else {
                    return div().into_any_element();
                };
                let active_idx = state.selected_device_index().unwrap_or(0);
                bracketed_card(
                    &state.devices()[idx],
                    device_card_element(state, idx, active_idx, view.clone(), pal)
                        .context_menu(device_menu(&state.devices()[idx])),
                    pal,
                )
                .w_full()
                .into_any_element()
            })
            .on_select(cx.listener(move |_, position: &usize, _, cx| {
                let Some(&idx) = select_order.get(*position) else {
                    return;
                };
                AppState::apply(cx, |state| state.select_device(idx));
                AppState::load_current_device_reads(cx);
            })),
    )
}

/// Brackets around a whole gallery card or list row while the pointer is over
/// it: the card is clickable as a whole. The group is keyed by the record so
/// two cards never bracket together.
fn bracketed_card(record: &DeviceRecord, card: impl IntoElement, pal: Palette) -> gpui::Div {
    dsm::bracketed(format!("device-card:{}", record.record_key()), pal, card)
}

fn card_marks(state: &AppState, record: &DeviceRecord, active: bool) -> CardMarks {
    CardMarks {
        active,
        managed: state.device_enabled(&record.config_key),
    }
}

fn device_card_element(
    state: &AppState,
    idx: usize,
    active_idx: usize,
    view: gpui::Entity<AppView>,
    pal: Palette,
) -> BaseButton {
    let record = &state.devices()[idx];
    let active = idx == active_idx;
    let record_key = record.record_key();
    let light_enabled =
        record.kind == DeviceKind::Light && state.light_enabled_for(&record.device_key());
    let light_settings = state.light_for(&record.device_key());
    let glow = keyboard_glow(state, record);

    device_card(
        record,
        card_marks(state, record, active),
        glow,
        light_enabled,
        light_settings,
        pal,
    )
    .accessibility_label(record.display_name.clone())
    .aria_description(device_accessibility_description(record))
    .aria_selected(active)
    .cursor_pointer()
    .focus_visible(move |card| card.border_color(pal.ink))
    .on_click(move |_, _, cx| {
        view.update(cx, |this, cx| {
            this.open_device(record_key.clone(), cx);
        });
    })
}

/// A list row: the same identity block as a card, beside a small photo. The
/// active row's 2 px ink rule runs down its leading edge.
fn device_list_row(
    state: &AppState,
    idx: usize,
    active_idx: usize,
    view: gpui::Entity<AppView>,
    pal: Palette,
) -> BaseButton {
    let record = &state.devices()[idx];
    let active = idx == active_idx;
    let light_enabled =
        record.kind == DeviceKind::Light && state.light_enabled_for(&record.device_key());
    let light_settings = state.light_for(&record.device_key());
    let glow = keyboard_glow(state, record);
    let record_key = record.record_key();

    BaseButton::new((ElementId::from("device-list-row"), record_key.clone()))
        .w_full()
        .min_h(px(96.))
        .flex()
        .items_stretch()
        .justify_start()
        .border_1()
        .border_color(pal.border)
        .bg(pal.page)
        .child(active_rule(active, pal).w(px(2.)).h_auto())
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_4()
                .px_4()
                .py_3()
                .child(
                    div()
                        .relative()
                        .w(px(120.))
                        .h(px(68.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .opacity(if record.online { 1. } else { 0.38 })
                        .when_some(glow, |this, (geom, color)| {
                            this.child(super::glow_canvas(geom, color))
                        })
                        .child(device_image(record, light_enabled, light_settings, pal)),
                )
                .child(div().flex_none().w(px(1.)).h(px(68.)).bg(pal.rule_soft))
                .child(card_identity(record, card_marks(state, record, active), pal).flex_1()),
        )
        .accessibility_label(record.display_name.clone())
        .aria_description(device_accessibility_description(record))
        .aria_selected(active)
        .cursor_pointer()
        .focus_visible(move |row| row.border_color(pal.ink))
        .on_click(move |_, _, cx| {
            view.update(cx, |this, cx| {
                this.open_device(record_key.clone(), cx);
            });
        })
}

fn device_accessibility_description(record: &DeviceRecord) -> SharedString {
    let status = if record.online {
        tr!("device.connected")
    } else {
        tr!("device.offline")
    };
    let identity = if record.display_name == record.model_name {
        super::kind_label(record.kind)
    } else {
        format!("{}. {}", record.model_name, super::kind_label(record.kind))
    };
    let metadata = format!("{status}. {identity}. {}.", connection_summary(record));
    if let Some(battery) = record.battery.as_ref() {
        let battery = if battery_charging_no_reading(battery) {
            tr!("device.charging").to_string()
        } else if record.online {
            format!("{} {}%", tr!("device.battery"), battery.percentage)
        } else {
            format!(
                "{} {}%",
                tr!("device.last_known_battery"),
                battery.percentage
            )
        };
        format!("{metadata} {battery}.").into()
    } else {
        metadata.into()
    }
}
