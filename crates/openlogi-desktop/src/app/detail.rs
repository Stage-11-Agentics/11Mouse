//! The device-detail screen: the identity bar (back + name + battery +
//! connection), the numbered section rail, and the section bodies (Buttons,
//! Keys, Pointer, Lighting, Camera, Device).

use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, Rems, Role, SharedString,
    StatefulInteractiveElement as _, Styled, div, prelude::FluentBuilder as _, px, rems,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    Disableable as _, Icon, Selectable as _, h_flex, scroll::ScrollableElement as _, v_flex,
};
use openlogi_core::config::ScrollResolution;
use openlogi_core::device::DeviceKind;
use openlogi_core::hid::DeviceRoute;

use super::widgets::{back_button, connectivity_status, kind_label, outline_button, route_label};
use super::{AppView, DetailTab};
use crate::app::menu::file_url;
use crate::features::action_ring::ActionRingPanel;
use crate::features::camera::controls::CameraControlsPanel;
use crate::features::camera::preview::CameraPreview;
use crate::features::keyboard::function_row::FunctionRowView;
use crate::features::lighting::keyboard_rgb::LightingPanel;
use crate::features::lighting::standalone::LightPanel;
use crate::features::lighting::visual as light_visual;
use crate::features::mouse::view::MouseModelView;
use crate::features::pointer::dpi::DpiPanel;
use crate::features::pointer::smartshift::SmartShiftPanel;
use crate::features::profiles::{
    AppCatalogPicker, ProfileIconCache, action_ring_profile_scope_bar, button_profile_scope_bar,
};
use crate::state::{AppState, DeviceRecord, StateEvents};
use crate::ui::battery::BatteryIndicator;
use crate::ui::components::{PanelCard, Toggle};
use crate::ui::dsm;
use crate::ui::theme::{
    self, ContentWidth, DETAIL_RAIL_W, HEADER_H, Palette, SCREEN_PAD, SelectableStyle as _,
    StatusMark, Typography as _,
};

const CAMERA_PREVIEW_W: Rems = rems(32.125);
const CAMERA_CONTROLS_W: Rems = rems(31.25);
const LIGHT_CONTROLS_W: Rems = rems(25.);
const LIGHT_CONTROLS_MIN_W: Rems = rems(22.5);
const POINTER_CARD_MIN_W: Rems = rems(20.75);
/// Height of one numbered row in the section rail.
const RAIL_ROW_H: f32 = 32.;
/// Inset of a rail row from the rail's edges: room for its hover brackets.
const RAIL_INSET: f32 = 8.;
/// Fixed width of one wheel-resolution cell: room for `HIGH RESOLUTION`.
const RESOLUTION_CELL_W: f32 = 104.;

/// Compact device identity bar. Section navigation belongs to the workspace
/// rail below; pairing belongs to the Devices screen, so neither competes with
/// the device name and status here.
pub(super) fn detail_header(
    record: Option<&DeviceRecord>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let pal = theme::palette(cx);
    let name = record.map_or_else(
        || tr!("device.device").to_string(),
        |r| r.display_name.clone(),
    );
    let online = record.map(|r| r.online);
    let battery = record
        .and_then(|r| r.battery.as_ref())
        .map(BatteryIndicator::inline);
    h_flex()
        .h(px(HEADER_H))
        .flex_shrink_0()
        .w_full()
        .px_5()
        .gap(px(16.))
        .items_center()
        .border_b_1()
        .border_color(pal.border)
        .child(back_button(cx))
        .child(
            div()
                .min_w_0()
                .max_w(px(320.))
                .truncate()
                .text_heading()
                .text_color(pal.text_primary)
                .child(name),
        )
        .child(div().flex_1())
        .children(battery)
        .when_some(online, |this, online| {
            this.child(connectivity_status(online, pal))
        })
}

/// Long-lived child panels rendered by the device workspace.
pub(super) struct DetailPanels<'a> {
    pub mouse_model: &'a gpui::Entity<MouseModelView>,
    pub action_ring: &'a gpui::Entity<ActionRingPanel>,
    pub keyboard_model: &'a gpui::Entity<FunctionRowView>,
    pub dpi_panel: &'a gpui::Entity<DpiPanel>,
    pub smartshift_panel: &'a gpui::Entity<SmartShiftPanel>,
    pub lighting_panel: &'a gpui::Entity<LightingPanel>,
    pub camera_preview: &'a gpui::Entity<CameraPreview>,
    pub camera_controls: &'a gpui::Entity<CameraControlsPanel>,
    pub light_panel: &'a gpui::Entity<LightPanel>,
}

/// The device-detail workspace below the identity bar: stable navigation rail
/// beside the active section. `active` arrives pre-resolved against this
/// device's tab set.
pub(super) fn detail_content(
    panels: &DetailPanels<'_>,
    profile_icons: &ProfileIconCache,
    app_catalog: &gpui::Entity<AppCatalogPicker>,
    tabs: &[DetailTab],
    active: DetailTab,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let pal = theme::palette(cx);
    let online = AppState::try_read(cx)
        .and_then(AppState::current_record)
        .is_some_and(|record| record.online);
    let content = match active {
        DetailTab::Buttons => {
            buttons_tab(panels.mouse_model, profile_icons, app_catalog, cx).into_any_element()
        }
        DetailTab::ActionsRing => {
            action_ring_tab(panels.action_ring, profile_icons, app_catalog, cx).into_any_element()
        }
        DetailTab::Keys => keys_tab(panels.keyboard_model).into_any_element(),
        DetailTab::Pointer => {
            pointer_tab(panels.dpi_panel, panels.smartshift_panel, cx).into_any_element()
        }
        DetailTab::Lighting => lighting_tab(panels.lighting_panel).into_any_element(),
        DetailTab::Camera => {
            camera_tab(panels.camera_preview, panels.camera_controls).into_any_element()
        }
        DetailTab::Light => light_tab(panels.light_panel, cx).into_any_element(),
        DetailTab::Device => device_tab(cx).into_any_element(),
    };
    let navigation = detail_navigation(tabs, active, cx);
    v_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .when(!online, |this| {
            // A ruled row naming the state, not a banner: the square and the
            // word, then the consequence in prose.
            this.child(
                h_flex()
                    .flex_shrink_0()
                    .w_full()
                    .items_center()
                    .gap(px(16.))
                    .border_b_1()
                    .border_color(pal.border)
                    .px_5()
                    .py_2()
                    .child(dsm::status(StatusMark::Off, tr!("device.offline"), pal))
                    .child(
                        div()
                            .min_w_0()
                            .text_caption()
                            .text_color(pal.text_muted)
                            .child(tr!("device.device_offline_changes_pending")),
                    ),
            )
        })
        .child(
            h_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .items_stretch()
                .bg(pal.page)
                .child(navigation)
                .child(content),
        )
}

/// Stable workspace navigation, drawn as the sheet's margin: numbered mono
/// rows (`01 BUTTONS`), the current section inverted edge to edge, the others
/// bracketed under the pointer. The rows sit [`RAIL_INSET`] in from the
/// rail's edges so their brackets fit; the inverted band of the current row
/// runs the full width behind it.
fn detail_navigation(
    tabs: &[DetailTab],
    active: DetailTab,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let pal = theme::palette(cx);
    v_flex()
        .w(px(DETAIL_RAIL_W))
        .h_full()
        .flex_shrink_0()
        .border_r_1()
        .border_color(pal.border)
        .bg(pal.sidebar)
        .py_3()
        // Room for a hovered row's brackets, which reach 4 px past it, so the
        // current row's inverted band never paints over them.
        .gap(px(4.))
        .children(tabs.iter().copied().enumerate().map(|(index, tab)| {
            let selected = tab == active;
            let label = tab.label();
            let row = BaseButton::new(("detail-navigation", index))
                .role(Role::Tab)
                .selected(selected)
                .accessibility_label(label.clone())
                .aria_selected(selected)
                .w_full()
                .h(px(RAIL_ROW_H))
                .justify_start()
                .gap(px(10.))
                .px(px(RAIL_INSET))
                .border_1()
                .border_color(gpui::transparent_black())
                .cursor_pointer()
                .focus_visible(move |row| {
                    row.border_color(if selected { pal.inv_fg } else { pal.ink })
                })
                .child(
                    div()
                        .flex_none()
                        .text_placard()
                        .text_color(if selected { pal.inv_fg } else { pal.text_dim })
                        .child(format!("{:02}", index + 1)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_mono()
                        .text_color(if selected {
                            pal.inv_fg
                        } else {
                            pal.text_primary
                        })
                        .child(SharedString::from(label.to_uppercase())),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.active_tab = tab;
                    cx.notify();
                }));
            // The current section is a state, not an action: it inverts and
            // takes no brackets. One thing said at a time.
            let row = if selected {
                div().flex().w_full().child(row)
            } else {
                dsm::bracketed(format!("detail-navigation:{index}"), pal, row).w_full()
            };
            div()
                .w_full()
                .px(px(RAIL_INSET))
                .selected_fill(selected, pal)
                .child(row)
        }))
}

/// Buttons tab: profile context above the selectable device canvas and fixed
/// binding inspector.
fn buttons_tab(
    mouse_model: &gpui::Entity<MouseModelView>,
    profile_icons: &ProfileIconCache,
    app_catalog: &gpui::Entity<AppCatalogPicker>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .w_full()
        .min_h_0()
        .children(button_profile_scope_bar(profile_icons, app_catalog, cx))
        .child(mouse_model.clone())
}

fn tab_body(
    width: ContentWidth,
    content: impl IntoElement,
) -> gpui_component::scroll::Scrollable<gpui::Div> {
    v_flex()
        .flex_1()
        .w_full()
        .min_h_0()
        .items_center()
        .overflow_y_scrollbar()
        .p(SCREEN_PAD.rems())
        .child(div().w_full().max_w(width.rems()).child(content))
}

/// Keys tab: the function-row remapper for a keyboard.
fn keys_tab(keyboard_model: &gpui::Entity<FunctionRowView>) -> impl IntoElement {
    tab_body(ContentWidth::DoubleExtraLarge, keyboard_model.clone()).justify_center()
}

fn action_ring_tab(
    panel: &gpui::Entity<ActionRingPanel>,
    profile_icons: &ProfileIconCache,
    app_catalog: &gpui::Entity<AppCatalogPicker>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .w_full()
        .min_h_0()
        .children(action_ring_profile_scope_bar(
            profile_icons,
            app_catalog,
            cx,
        ))
        .child(tab_body(ContentWidth::Medium, panel.clone()))
}

/// Pointer tab: the DPI panel, the SmartShift wheel controls, and the
/// scroll-wheel preferences, as zones A, B and C of one sheet. A responsive
/// two-column grid that still fits the window's 720 px minimum width, so these
/// short controls don't force a vertical scroll.
fn pointer_tab(
    dpi_panel: &gpui::Entity<DpiPanel>,
    smartshift_panel: &gpui::Entity<SmartShiftPanel>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let pal = theme::palette(cx);
    tab_body(
        ContentWidth::Large,
        h_flex()
            .w_full()
            .items_stretch()
            .gap_x(px(32.))
            .gap_y(px(24.))
            .flex_wrap()
            .child(pointer_grid_card(
                PanelCard::new(
                    tr!("device.pointer_tuning"),
                    Icon::empty(),
                    dpi_panel.clone().into_any_element(),
                )
                .index("A")
                .fill(),
            ))
            .child(pointer_grid_card(
                PanelCard::new(
                    tr!("pointer.smartshift"),
                    Icon::empty(),
                    smartshift_panel.clone().into_any_element(),
                )
                .index("B")
                .fill(),
            ))
            .child(
                div()
                    .min_w(POINTER_CARD_MIN_W)
                    .flex_1()
                    .child(scrolling_card(pal, cx)),
            ),
    )
}

fn pointer_grid_card(card: impl IntoElement) -> impl IntoElement {
    // At 100%, two zones plus their gap fit inside the 720 px window minimum
    // after this tab's 20 px side insets and the rail, while still leaving a
    // usable slider. In rems, the whole relationship scales together.
    div()
        .min_w(POINTER_CARD_MIN_W)
        .flex_1()
        .h_full()
        .child(card)
}

/// What the scrolling card shows for the selected device — `Default` is the
/// no-device (or unreadable-state) blank.
#[derive(Default)]
struct ScrollingFacts {
    /// The persisted inversion setting. Independent of
    /// `inversion_supported` — a configured inversion on a link without
    /// support still renders, checked and disabled — so these are two named
    /// fields, not a sum type.
    inverted: bool,
    /// Whether the current link reports HID++ inversion support.
    inversion_supported: bool,
    resolution: Option<openlogi_core::config::ScrollResolution>,
    hires: HiresWheel,
}

/// Where the device offers hi-res wheel control.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum HiresWheel {
    /// On the current link.
    Here,
    /// Only on another of its links.
    Elsewhere,
    /// Nowhere.
    #[default]
    Nowhere,
}

/// Scrolling zone: per-device native inversion and wheel-resolution controls
/// as ruled sheet rows. Pure config — no hardware read — so it is a plain
/// settings block rather than an `Entity` panel like DPI / SmartShift.
fn scrolling_card(pal: Palette, cx: &mut Context<AppView>) -> impl IntoElement {
    let ScrollingFacts {
        inverted,
        inversion_supported,
        resolution,
        hires,
    } = AppState::try_read(cx).map_or_else(ScrollingFacts::default, |state| ScrollingFacts {
        inverted: state.current_invert_scroll(),
        inversion_supported: state.current_scroll_inversion_supported(),
        resolution: state.current_scroll_resolution(),
        hires: if state.current_hires_wheel_supported() {
            HiresWheel::Here
        } else if state.hires_wheel_supported_on_another_link() {
            HiresWheel::Elsewhere
        } else {
            HiresWheel::Nowhere
        },
    });
    let inversion_description = if inversion_supported {
        tr!("pointer.scroll_direction_description")
    } else {
        tr!("pointer.scroll_inversion_unsupported")
    };
    let inversion_row = dsm::sheet_row(
        tr!("pointer.invert_scroll_direction"),
        Some(inversion_description),
        Toggle::new("invert-scroll-toggle")
            .selected(inverted)
            .disabled(!inversion_supported)
            .label((!inversion_supported).then(|| tr!("common.unavailable")))
            .on_change(|inverted, _window, cx| {
                AppState::apply(cx, |state| state.commit_invert_scroll(*inverted));
            }),
        pal,
    );
    let resolution_description = match hires {
        HiresWheel::Here => match resolution {
            None => tr!("pointer.wheel_resolution_device_default_description"),
            Some(ScrollResolution::Low) => tr!("pointer.scrolls_once_per_physical_ratchet_step"),
            Some(ScrollResolution::High) => {
                tr!("pointer.high_resolution_scrolling_description")
            }
        },
        HiresWheel::Elsewhere => {
            tr!("pointer.wheel_resolution_other_connection")
        }
        HiresWheel::Nowhere => tr!("pointer.wheel_resolution_unsupported"),
    };
    let resolution_row = dsm::sheet_row_stacked(
        tr!("pointer.wheel_resolution"),
        Some(resolution_description),
        wheel_resolution_control(resolution, hires == HiresWheel::Here, pal),
        pal,
    );
    PanelCard::new(
        tr!("pointer.scrolling"),
        Icon::empty(),
        v_flex().w_full().child(inversion_row).child(resolution_row),
    )
    .index("C")
}

/// The wheel-resolution values, in segment order.
const RESOLUTIONS: [Option<ScrollResolution>; 3] = [
    None,
    Some(ScrollResolution::Low),
    Some(ScrollResolution::High),
];

/// `DEVICE DEFAULT | STANDARD | HIGH RESOLUTION` as fixed-width segmented
/// cells. Where the link offers no wheel-resolution control the same cells are
/// drawn frozen: dim, unbracketed, and inert, so the row keeps its shape.
fn wheel_resolution_control(
    selected: Option<ScrollResolution>,
    enabled: bool,
    pal: Palette,
) -> impl IntoElement {
    let labels = [
        tr!("pointer.device_default"),
        tr!("pointer.standard"),
        tr!("pointer.high_resolution"),
    ];
    let cells: Vec<(SharedString, bool)> = labels
        .into_iter()
        .zip(RESOLUTIONS)
        .map(|(label, value)| (label, value == selected))
        .collect();
    if !enabled {
        return frozen_segmented(px(RESOLUTION_CELL_W), cells, pal).into_any_element();
    }
    dsm::segmented(
        "wheel-resolution",
        px(RESOLUTION_CELL_W),
        cells,
        move |index, _window, cx| {
            let Some(value) = RESOLUTIONS.get(index) else {
                return;
            };
            AppState::apply(cx, |state| state.commit_scroll_resolution(*value));
        },
        pal,
    )
    .into_any_element()
}

/// A segmented control that cannot be used right now: the same fixed cells
/// and 1 px shared edges as [`dsm::segmented`], in the frozen colour, with no
/// buttons and no brackets (brackets mark only things you can click).
fn frozen_segmented(
    cell_w: gpui::Pixels,
    cells: Vec<(SharedString, bool)>,
    pal: Palette,
) -> impl IntoElement {
    h_flex()
        .flex_none()
        .items_stretch()
        .children(
            cells
                .into_iter()
                .enumerate()
                .map(|(index, (label, selected))| {
                    div()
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
                        .when(selected, |cell| cell.bg(pal.muted))
                        .text_placard()
                        .text_color(pal.text_dim)
                        .child(SharedString::from(label.to_uppercase()))
                }),
        )
}

/// Lighting tab: the RGB controls (swatches, on/off, brightness) as one zone.
/// Shown when the device reports a lighting capability — see
/// [`DetailTab::tabs_for`].
fn lighting_tab(lighting_panel: &gpui::Entity<LightingPanel>) -> impl IntoElement {
    tab_body(
        ContentWidth::Small,
        PanelCard::new(
            tr!("device.lighting"),
            Icon::empty(),
            lighting_panel.clone().into_any_element(),
        )
        .index("A"),
    )
}

/// Camera tab: the live webcam preview beside the device-level image controls,
/// as two zones. Side by side at the default window width so every control is
/// visible without scrolling; the zones wrap to a stacked column when the
/// window is too narrow. The preview drives the capture session via
/// [`CameraPreview::set_target`] (called from `AppView`'s [`Render::render`](gpui::Render::render));
/// the controls panel reads/writes UVC settings directly on the device.
fn camera_tab(
    camera_preview: &gpui::Entity<CameraPreview>,
    camera_controls: &gpui::Entity<CameraControlsPanel>,
) -> impl IntoElement {
    tab_body(
        ContentWidth::DoubleExtraLarge,
        h_flex()
            .w_full()
            .flex_wrap()
            .justify_center()
            .items_start()
            .gap(px(24.))
            .child(
                div().w(CAMERA_PREVIEW_W).flex_shrink_0().child(
                    PanelCard::new(
                        tr!("camera.camera"),
                        Icon::empty(),
                        camera_preview.clone().into_any_element(),
                    )
                    .index("A"),
                ),
            )
            .child(
                div().w(CAMERA_CONTROLS_W).flex_shrink_0().child(
                    PanelCard::new(
                        tr!("camera.camera_controls"),
                        Icon::empty(),
                        camera_controls.clone().into_any_element(),
                    )
                    .index("B"),
                ),
            ),
    )
}

/// Standalone-light controls in a separate panel from HID++ keyboard RGB.
fn light_tab(
    light_panel: &gpui::Entity<LightPanel>,
    cx: &mut Context<AppView>,
) -> impl IntoElement {
    let pal = theme::palette(cx);
    let (asset, online, enabled, settings) = AppState::try_read(cx).map_or_else(
        || {
            (
                None,
                false,
                false,
                openlogi_core::config::LightSettings::default(),
            )
        },
        |state| {
            let record = state.current_record();
            (
                record.and_then(|record| record.asset.as_ref()),
                record.is_some_and(|record| record.online),
                state.light_enabled(),
                state.light(),
            )
        },
    );
    tab_body(
        ContentWidth::ExtraLarge,
        h_flex()
            .w_full()
            .gap(px(24.))
            .flex_wrap()
            .items_start()
            .child(light_visual::detail(
                asset,
                light_visual::LightView { online, enabled },
                settings,
                pal,
            ))
            .child(
                div().w(LIGHT_CONTROLS_W).min_w(LIGHT_CONTROLS_MIN_W).child(
                    PanelCard::new(
                        tr!("device.lighting"),
                        Icon::empty(),
                        light_panel.clone().into_any_element(),
                    )
                    .index("A"),
                ),
            ),
    )
}

/// Device tab: the device's facts and its configuration as two zones of
/// ruled tables.
fn device_tab(cx: &mut Context<AppView>) -> impl IntoElement {
    let pal = theme::palette(cx);
    tab_body(
        ContentWidth::Small,
        v_flex()
            .w_full()
            .gap(px(32.))
            .child(device_details_card(pal, cx))
            .child(configuration_card(pal, cx)),
    )
}

fn device_details_card(pal: Palette, cx: &mut Context<AppView>) -> impl IntoElement {
    let content = AppState::try_read(cx)
        .and_then(AppState::current_record)
        .cloned()
        .map_or_else(
            || {
                div()
                    .text_body()
                    .text_color(pal.text_muted)
                    .child(tr!("device.no_active_device"))
                    .into_any_element()
            },
            |record| {
                v_flex()
                    .w_full()
                    .child(device_summary(
                        &record.display_name,
                        &record.model_name,
                        record.kind,
                        record.online,
                        pal,
                    ))
                    .child(dsm::rule_soft(pal))
                    .child(device_facts(record, pal))
                    .into_any_element()
            },
        );

    PanelCard::new(tr!("device.device_details"), Icon::empty(), content).index("A")
}

/// A mono value for a facts table: counts, channels, keys, serials.
fn mono_fact(value: impl Into<SharedString>) -> gpui::Div {
    div().text_mono().whitespace_nowrap().child(value.into())
}

fn configuration_card(pal: Palette, cx: &mut Context<AppView>) -> impl IntoElement {
    let device_enabled = AppState::try_read(cx)
        .and_then(|state| {
            state
                .current_record()
                .map(|r| state.device_enabled(&r.config_key))
        })
        .unwrap_or(true);
    let (binding_count, gesture_count, preset_count, app_profile) = AppState::try_read(cx)
        .map_or_else(
            || (0, 0, 0, tr!("profiles.default_profile").to_string()),
            |state| {
                (
                    state.button_bindings().len(),
                    // Device-level, not scope-level: this card describes the
                    // device, and a per-app profile holds no gestures at all.
                    state.device_gesture_binding_count(),
                    state.dpi_presets().len(),
                    state.active_profile_name().map_or_else(
                        || tr!("profiles.default_profile").to_string(),
                        str::to_owned,
                    ),
                )
            },
        );

    let content = v_flex()
        .w_full()
        .child(dsm::sheet_row(
            tr!("device.manage_this_device"),
            Some(tr!("actions.native_controls_when_disabled")),
            Toggle::new("device-enabled")
                .selected(device_enabled)
                .on_change(|checked, _window, cx| {
                    let enabled = *checked;
                    AppState::apply(cx, |state| {
                        state
                            .current_record()
                            .map(DeviceRecord::device_key)
                            .map_or_else(StateEvents::none, |key| {
                                state.commit_device_enabled(&key, enabled)
                            })
                    });
                }),
            pal,
        ))
        .child(dsm::fact_row(
            tr!("profiles.active_profile"),
            app_profile,
            pal,
        ))
        .child(dsm::fact_row(
            tr!("profiles.button_bindings"),
            mono_fact(binding_count.to_string()),
            pal,
        ))
        .child(dsm::fact_row(
            tr!("profiles.gesture_bindings"),
            mono_fact(gesture_count.to_string()),
            pal,
        ))
        .child(dsm::fact_row(
            tr!("pointer.dpi_presets"),
            mono_fact(preset_count.to_string()),
            pal,
        ))
        .child(
            h_flex()
                .gap(px(12.))
                .pt(px(16.))
                .child(outline_button(
                    "right-panel-settings",
                    tr!("app.settings"),
                    pal,
                    |_event, _window, cx| crate::windows::settings::open(cx),
                ))
                .child(outline_button(
                    "right-panel-config-folder",
                    tr!("profiles.config_folder"),
                    pal,
                    |_event, _window, cx| {
                        if let Ok(path) = openlogi_core::paths::config_dir()
                            && let Some(url) = file_url(&path)
                        {
                            cx.open_url(&url);
                        }
                    },
                )),
        );

    PanelCard::new(tr!("device.configuration"), Icon::empty(), content).index("B")
}

/// The identity line that heads the facts: the name, the model and class in
/// mono under it, and the connection state on the right.
fn device_summary(
    name: &str,
    model_name: &str,
    kind: DeviceKind,
    online: bool,
    pal: Palette,
) -> impl IntoElement {
    let subtitle = if name == model_name {
        kind_label(kind)
    } else {
        format!("{model_name} · {}", kind_label(kind))
    };
    h_flex()
        .w_full()
        .justify_between()
        .items_center()
        .gap(px(16.))
        .pb(px(12.))
        .child(
            v_flex()
                .gap(px(4.))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_subheading()
                        .text_color(pal.text_primary)
                        .child(name.to_string()),
                )
                .child(dsm::mono_label(subtitle, pal).truncate()),
        )
        .child(connectivity_status(online, pal))
}

/// The device's facts as a ruled table. The rows a device can lack (serial,
/// battery) stay in place with `—`, so two devices of one kind read alike.
fn device_facts(record: DeviceRecord, pal: Palette) -> impl IntoElement {
    // Cameras are plain UVC over the cable — no HID++ route, and their slot is
    // a synthetic 0 that would only mislead next to real receiver slots.
    let is_camera = matches!(record.kind, DeviceKind::Camera);
    let connection = if is_camera {
        tr!("device.usb").to_string()
    } else {
        route_label(record.route.as_ref())
    };
    let on_receiver = matches!(
        record.route,
        Some(DeviceRoute::Bolt { .. } | DeviceRoute::Unifying { .. })
    );
    let battery = record.battery.as_ref().map_or_else(
        || mono_fact("—").into_any_element(),
        |battery| BatteryIndicator::summary(battery).into_any_element(),
    );
    v_flex()
        .w_full()
        .child(dsm::fact_row(tr!("device.connection"), connection, pal))
        .when(on_receiver, |table| {
            table.child(dsm::fact_row(
                tr!("device.channel"),
                mono_fact(record.slot.to_string()),
                pal,
            ))
        })
        .child(dsm::fact_row(
            tr!("device.device_key"),
            mono_fact(elided_key(&record.config_key)),
            pal,
        ))
        .child(dsm::fact_row(
            tr!("device.serial"),
            mono_fact(dsm::dash_if_none(
                record.serial_number.map(SharedString::from),
            )),
            pal,
        ))
        .child(dsm::fact_row(tr!("device.battery"), battery, pal))
}

/// Show long machine keys (a camera's config key embeds the OS device path)
/// as head…tail instead of wrapping the details card; short HID++ keys pass
/// through whole. The full key stays in the config file for copying.
fn elided_key(key: &str) -> String {
    const HEAD: usize = 40;
    const TAIL: usize = 8;
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= HEAD + TAIL + 1 {
        return key.to_string();
    }
    let head: String = chars[..HEAD].iter().collect();
    let tail: String = chars[chars.len() - TAIL..].iter().collect();
    format!("{head}…{tail}")
}

#[cfg(test)]
mod tests {
    use super::elided_key;

    #[test]
    fn short_hid_keys_pass_through_whole() {
        let key = "direct:046d:b023:unit:a393cae0";
        assert_eq!(elided_key(key), key);
    }

    #[test]
    fn long_camera_keys_show_head_and_tail() {
        let key = r"camera-\?\usb#vid_046d&pid_0893&mi_00#9&56d9c30&0&0000#{65e8773d-8f56-11d0-a3b9-00a0c9223196}\global";
        let shown = elided_key(key);
        assert!(shown.contains('…'));
        assert!(shown.starts_with(r"camera-\?\usb#vid_046d&pid_0893"));
        assert!(shown.ends_with(r"}\global"));
        assert!(shown.chars().count() < 55);
    }

    #[test]
    fn exactly_at_the_threshold_is_not_elided() {
        let key = "k".repeat(49);
        assert_eq!(elided_key(&key), key);
    }
}
