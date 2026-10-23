use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext as _, Context, ElementId, Entity, FocusHandle, Focusable, Hsla,
    InteractiveElement, IntoElement, ParentElement, Render, RenderOnce,
    StatefulInteractiveElement as _, Styled, Subscription, Window, canvas, div, img,
    prelude::FluentBuilder as _, px,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    h_flex,
    input::{InputEvent, InputState},
    v_flex,
};
use openlogi_core::binding::{Action, ButtonId, DoublePressBinding, GestureDirection, PressCount};

use super::geometry::{
    LabelDistribution, asset_dimensions_for_png, asset_has_button_labels, asset_hotspots_for_png,
    default_labels, labels_from_hotspots,
};
use super::hotspots::{
    CalloutFocus, Hotspot, MOUSE_MODEL_SIZE, MouseControlId, Tone, default_hotspots,
};
use super::inspector::{BindingInspectorData, binding_inspector};
use super::leader_lines::{Geometry as LeaderGeometry, Label, paint as paint_leader_lines};
use crate::app::{glow_canvas, keyboard_glow};
use crate::features::profiles::{friendly_app_name, profile_canvas_status};
use crate::services::assets::{GlowGeometry, ResolvedAsset};
use crate::state::{AppState, DeviceKey, DeviceRecord, StateEvent};
use crate::ui::theme::{self, Palette};

const SIDE_GAP: f32 = 24.;
const LABEL_W: f32 = 156.;
const LABEL_GUTTER: f32 = LABEL_W + SIDE_GAP;
const TWO_SIDED_LABEL_MIN_W: f32 = 700.;

const CARD_EDGE_INSET: f32 = SIDE_GAP;

/// Edge of a callout's square terminus on its control. The hotspot around it
/// keeps its full size as the click target; only this mark is drawn.
const TERMINUS: f32 = 8.;
/// Vertical space occupied by the device bar, profile context, and canvas
/// padding. Normal operation no longer reserves a footer.
const MODEL_VERTICAL_RESERVE: f32 = 154.;

mod labels;
use labels::{binding_label_for_control, label_control};
/// Floor for the scaled model height. Below this the evenly-slotted side labels
/// (≈[`LABEL_H`](super::geometry::LABEL_H) each) start to overlap; the window's minimum height is sized to
/// keep the viewport above [`MODEL_VERTICAL_RESERVE`] + this.
const MODEL_MIN_H: f32 = 360.;

/// Max width the model (side gutter + image) may occupy, matching the
/// `buttons_tab` content cap so a wide keyboard image never overflows the panel.
const MODEL_CONTENT_MAX_W: f32 = 760.;
/// Horizontal chrome the model can't draw into (the buttons-tab padding).
const MODEL_HORIZONTAL_RESERVE: f32 =
    crate::ui::theme::DETAIL_RAIL_W + super::inspector::INSPECTOR_W + 48.;
/// Floor for the model's available width on a narrow window.
const MODEL_MIN_CONTENT_W: f32 = 200.;

struct MouseWorkspaceData<'a> {
    device_key: Option<DeviceKey>,
    asset: Option<&'a ResolvedAsset>,
    active: Option<MouseControlId>,
    bindings: &'a BTreeMap<ButtonId, Action>,
    gesture_maps: &'a BTreeMap<ButtonId, BTreeMap<GestureDirection, Action>>,
    double_presses: &'a BTreeMap<ButtonId, DoublePressBinding>,
    glow: Option<(Arc<GlowGeometry>, Hsla)>,
    thumbwheel: bool,
    dpi_gestures: bool,
    editing_app: Option<String>,
    overridden: Option<&'a BTreeMap<ButtonId, Action>>,
}

impl<'a> MouseWorkspaceData<'a> {
    fn read(cx: &'a App) -> Option<Self> {
        AppState::try_read(cx).map(|state| Self {
            device_key: state.current_record().map(DeviceRecord::device_key),
            asset: state
                .current_record()
                .and_then(|record| record.asset.as_ref()),
            active: state
                .active_button()
                .map(MouseControlId::from_active_button),
            bindings: state.button_bindings(),
            gesture_maps: state.gesture_bindings(),
            double_presses: state.double_press_bindings(),
            glow: state
                .current_record()
                .and_then(|record| keyboard_glow(state, record)),
            thumbwheel: state
                .current_record()
                .and_then(|record| record.capabilities)
                .is_some_and(|capabilities| capabilities.thumbwheel),
            dpi_gestures: state
                .current_record()
                .and_then(|record| record.capabilities)
                .is_some_and(|capabilities| capabilities.dpi_gestures),
            editing_app: state.editing_app().map(|app| {
                state
                    .recent_app_name(app)
                    .map_or_else(|| friendly_app_name(app), str::to_string)
            }),
            overridden: state.editing_app_overrides(),
        })
    }

    fn empty(
        bindings: &'a BTreeMap<ButtonId, Action>,
        gesture_maps: &'a BTreeMap<ButtonId, BTreeMap<GestureDirection, Action>>,
        double_presses: &'a BTreeMap<ButtonId, DoublePressBinding>,
    ) -> Self {
        Self {
            device_key: None,
            asset: None,
            active: None,
            bindings,
            gesture_maps,
            double_presses,
            glow: None,
            thumbwheel: false,
            dpi_gestures: false,
            editing_app: None,
            overridden: None,
        }
    }
}

/// Interactive mouse model with button hotspots.
pub struct MouseModelView {
    focus_handle: FocusHandle,
    current_device_key: Option<DeviceKey>,
    hovered: Option<MouseControlId>,
    selected: Option<MouseControlId>,
    /// The gesture direction whose action is open in the fixed inspector.
    gesture_active_dir: Option<GestureDirection>,
    /// The press of a double-press binding whose action is open in the
    /// fixed inspector.
    double_press_active: Option<PressCount>,
    action_picker_open: bool,
    action_search: Entity<InputState>,
    /// A control the screenshot hook asked to open selected, applied once a
    /// device is on screen (opening one resets the selection).
    preview_select: Option<ButtonId>,
    _state_obs: Subscription,
}

impl MouseModelView {
    /// Create the mouse model view.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let action_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("actions.search_actions")));
        cx.subscribe(&action_search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let state_obs = AppState::repaint_on(cx, |event| {
            matches!(
                event,
                StateEvent::ForegroundChanged
                    | StateEvent::BindingsChanged(_)
                    | StateEvent::LightingChanged(_)
            )
        });
        Self {
            focus_handle: cx.focus_handle(),
            current_device_key: None,
            hovered: None,
            selected: None,
            gesture_active_dir: None,
            double_press_active: None,
            action_picker_open: false,
            action_search,
            preview_select: None,
            _state_obs: state_obs,
        }
    }

    /// Set (or clear, with `None`) the activated gesture direction. Callers must
    /// `cx.notify()` to re-render.
    pub(crate) fn set_gesture_selected_dir(&mut self, dir: Option<GestureDirection>) {
        self.gesture_active_dir = dir;
        self.action_picker_open = false;
    }

    /// Set (or clear) the press of a double-press binding the inspector edits.
    /// Callers must `cx.notify()` to re-render.
    pub(crate) fn set_double_press_selected(&mut self, press: Option<PressCount>) {
        self.double_press_active = press;
        self.action_picker_open = false;
    }

    /// Open the inspector on `button` once the next device is on screen. Only
    /// the screenshot hook calls this.
    pub(crate) fn preview_select(&mut self, button: ButtonId) {
        self.preview_select = Some(button);
    }

    pub(super) fn toggle_action_picker(&mut self) {
        self.action_picker_open = !self.action_picker_open;
    }

    pub(super) fn close_action_picker(&mut self) {
        self.action_picker_open = false;
    }

    fn reset_for_device(&mut self, device_key: Option<DeviceKey>) {
        if self.current_device_key == device_key {
            return;
        }
        self.current_device_key = device_key;
        self.hovered = None;
        self.selected = None;
        self.gesture_active_dir = None;
        self.double_press_active = None;
        self.action_picker_open = false;
    }

    /// Follow the selected device, then apply a pending screenshot selection
    /// once one is on screen.
    fn sync_device(&mut self, device_key: Option<DeviceKey>) {
        self.reset_for_device(device_key);
        if self.current_device_key.is_some()
            && let Some(button) = self.preview_select.take()
        {
            self.select(MouseControlId::from_active_button(button));
        }
    }

    fn select(&mut self, control: MouseControlId) {
        if self.selected != Some(control) {
            self.selected = Some(control);
            self.gesture_active_dir = None;
            self.double_press_active = None;
            self.action_picker_open = false;
        }
    }
}

impl Focusable for MouseModelView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn set_control_hovered(
    view: &Entity<MouseModelView>,
    control: MouseControlId,
    hovered: bool,
    cx: &mut App,
) {
    view.update(cx, |this, cx| {
        if hovered {
            this.hovered = Some(control);
        } else if this.hovered == Some(control) {
            this.hovered = None;
        }
        cx.notify();
    });
}

/// The buttons whose global gesture or double-press shape the canvas labels
/// name: all of them in the global profile, and in a per-app profile those
/// the app does not override.
pub(super) struct GlobalShapes {
    pub(super) gesture_buttons: Vec<ButtonId>,
    pub(super) double_presses: BTreeMap<ButtonId, DoublePressBinding>,
}

impl GlobalShapes {
    fn shown(
        gesture_maps: &BTreeMap<ButtonId, BTreeMap<GestureDirection, Action>>,
        double_presses: &BTreeMap<ButtonId, DoublePressBinding>,
        editing_app: bool,
        overridden: Option<&BTreeMap<ButtonId, Action>>,
    ) -> Self {
        let inherits = |button: &ButtonId| {
            !editing_app || !overridden.is_some_and(|overrides| overrides.contains_key(button))
        };
        Self {
            gesture_buttons: gesture_maps.keys().copied().filter(inherits).collect(),
            double_presses: double_presses
                .iter()
                .filter(|(button, _)| inherits(button))
                .map(|(button, binding)| (*button, binding.clone()))
                .collect(),
        }
    }
}

impl Render for MouseModelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::ui::components::localize_placeholder(
            &self.action_search,
            tr!("actions.search_actions"),
            window,
            cx,
        );
        let (empty_bindings, empty_gesture_maps, empty_double_presses) =
            (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let MouseWorkspaceData {
            device_key,
            asset,
            active,
            bindings,
            gesture_maps,
            double_presses,
            glow,
            thumbwheel,
            dpi_gestures,
            editing_app,
            overridden,
        } = MouseWorkspaceData::read(cx).unwrap_or_else(|| {
            MouseWorkspaceData::empty(&empty_bindings, &empty_gesture_maps, &empty_double_presses)
        });

        self.sync_device(device_key);

        let shapes = GlobalShapes::shown(
            gesture_maps,
            double_presses,
            editing_app.is_some(),
            overridden,
        );

        let viewport_h = f32::from(window.viewport_size().height);
        let viewport_w = f32::from(window.viewport_size().width);
        let ModelLayout {
            canvas_w,
            mouse_left,
            mouse_w,
            mouse_h,
            hotspots,
            labels,
        } = model_layout(asset, viewport_w, viewport_h, thumbwheel);
        let canvas_h = mouse_h;

        let focus = CalloutFocus {
            hovered: self.hovered,
            selected: self.selected,
            active,
        };
        let view = cx.entity();
        let pal = theme::palette(cx);
        let profile_status = profile_canvas_status(cx);

        let hotspots_outer = hotspots.clone();
        let labels_outer = labels.clone();
        let leader_canvas = leader_canvas(hotspots, labels, focus, mouse_left, mouse_w, pal);
        let breathing_art = breathing_art(asset, mouse_left, mouse_w, mouse_h, glow);
        let model = ModelRect {
            left: mouse_left,
            width: mouse_w,
            height: mouse_h,
        };
        let hotspots_layer = hotspots_layer(&hotspots_outer, model, focus, &view);
        let canvas = div()
            .relative()
            .w(px(canvas_w))
            .h(px(canvas_h))
            .child(breathing_art)
            .child(leader_canvas)
            .children(labels_outer.iter().enumerate().map(|(idx, label)| {
                let binding = binding_label_for_control(label.id, bindings, &shapes);
                label_control(
                    idx,
                    *label,
                    binding,
                    focus.tone(label.id),
                    model,
                    self.selected == Some(label.id),
                    &view,
                )
            }))
            .child(hotspots_layer);

        let inspector = binding_inspector(
            BindingInspectorData {
                selected: self.selected,
                gesture_direction: self.gesture_active_dir,
                double_press: self.double_press_active,
                action_picker_open: self.action_picker_open,
                bindings,
                gesture_maps,
                double_presses,
                dpi_gestures,
                editing_app: editing_app.as_deref(),
                overridden,
            },
            &self.action_search,
            &view,
            cx,
        );
        workspace_layout(canvas, profile_status, inspector, &self.focus_handle)
    }
}

fn workspace_layout(
    canvas: impl IntoElement,
    profile_status: Option<gpui::Div>,
    inspector: impl IntoElement,
    focus_handle: &FocusHandle,
) -> impl IntoElement {
    h_flex()
        .flex_1()
        .min_h_0()
        .w_full()
        .items_stretch()
        .tab_group()
        .track_focus(focus_handle)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_hidden()
                .children(profile_status)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_4()
                        .child(canvas),
                ),
        )
        .child(inspector)
}

struct ModelLayout {
    canvas_w: f32,
    mouse_left: f32,
    mouse_w: f32,
    mouse_h: f32,
    hotspots: Vec<Hotspot>,
    labels: Vec<Label>,
}

/// Scale the model to fit the content area in both axes. A tall mouse is bound
/// by the viewport height; a wide keyboard is bound by the available width and
/// drops the label gutter so it remains centred.
fn model_layout(
    asset: Option<&ResolvedAsset>,
    viewport_w: f32,
    viewport_h: f32,
    thumbwheel: bool,
) -> ModelLayout {
    let target_h = (viewport_h - MODEL_VERTICAL_RESERVE).clamp(MODEL_MIN_H, MOUSE_MODEL_SIZE.1);
    let has_labels = asset.is_none_or(asset_has_button_labels) && viewport_w >= 960.;
    let content_w =
        (viewport_w - MODEL_HORIZONTAL_RESERVE).clamp(MODEL_MIN_CONTENT_W, MODEL_CONTENT_MAX_W);
    let label_distribution = if has_labels && content_w >= TWO_SIDED_LABEL_MIN_W {
        LabelDistribution::BothSides
    } else {
        LabelDistribution::LeftOnly
    };
    let left_gutter = if has_labels { LABEL_GUTTER } else { 0. };
    let right_gutter = if label_distribution == LabelDistribution::BothSides {
        LABEL_GUTTER
    } else {
        0.
    };
    let max_image_w = (content_w - left_gutter - right_gutter).max(MODEL_MIN_CONTENT_W / 2.);
    let (mouse_w, mouse_h, hotspots, mut labels) =
        scaled_model(asset, target_h, max_image_w, thumbwheel, label_distribution);
    if !has_labels {
        labels.clear();
    }

    ModelLayout {
        canvas_w: left_gutter + mouse_w + right_gutter,
        mouse_left: left_gutter,
        mouse_w,
        mouse_h,
        hotspots,
        labels,
    }
}

/// Model geometry fit inside a `max_w` × `target_h` box. With a real asset the
/// hotspots and labels are recomputed from the scaled dimensions; the synthetic
/// silhouette's authored coordinates are scaled by the same factor. Returns
/// `(mouse_w, mouse_h, hotspots, labels)`.
fn scaled_model(
    asset: Option<&ResolvedAsset>,
    target_h: f32,
    max_w: f32,
    thumbwheel: bool,
    label_distribution: LabelDistribution,
) -> (f32, f32, Vec<Hotspot>, Vec<Label>) {
    if let Some(a) = asset {
        let (w, h) = asset_dimensions_for_png(a, target_h, max_w);
        let hotspots = asset_hotspots_for_png(a, w, h);
        let labels = labels_from_hotspots(&hotspots, h, label_distribution);
        (w, h, hotspots, labels)
    } else {
        let scale = (target_h / MOUSE_MODEL_SIZE.1).min(max_w / MOUSE_MODEL_SIZE.0);
        let hotspots = default_hotspots(thumbwheel)
            .into_iter()
            .map(|hs| Hotspot {
                x: hs.x * scale,
                y: hs.y * scale,
                w: hs.w * scale,
                h: hs.h * scale,
                ..hs
            })
            .collect();
        let labels = default_labels(thumbwheel, label_distribution)
            .into_iter()
            .map(|l| Label {
                y: l.y * scale,
                ..l
            })
            .collect();
        (
            MOUSE_MODEL_SIZE.0 * scale,
            MOUSE_MODEL_SIZE.1 * scale,
            hotspots,
            labels,
        )
    }
}

fn leader_canvas(
    hotspots: Vec<Hotspot>,
    labels: Vec<Label>,
    focus: CalloutFocus,
    mouse_left: f32,
    mouse_w: f32,
    pal: Palette,
) -> impl IntoElement {
    canvas(
        move |_bounds, _, _| (hotspots, labels),
        move |bounds, payload, window, _app| {
            let (hotspots, labels) = payload;
            paint_leader_lines(
                bounds,
                LeaderGeometry {
                    mouse_origin: gpui::point(px(mouse_left), px(0.)),
                    mouse_w,
                    card_edge_inset: CARD_EDGE_INSET,
                },
                &hotspots,
                &labels,
                focus,
                pal,
                window,
            );
        },
    )
    .size_full()
}

fn breathing_art(
    asset: Option<&ResolvedAsset>,
    mouse_left: f32,
    mouse_w: f32,
    mouse_h: f32,
    glow: Option<(Arc<GlowGeometry>, Hsla)>,
) -> impl IntoElement {
    let device_art: AnyElement = match asset {
        Some(a) => img(a.image_path.clone())
            .w(px(mouse_w))
            .h(px(mouse_h))
            .into_any_element(),
        None => Silhouette {
            w: mouse_w,
            h: mouse_h,
        }
        .into_any_element(),
    };
    div()
        .absolute()
        .left(px(mouse_left))
        .top(px(0.))
        .w(px(mouse_w))
        .h(px(mouse_h))
        // Paint the keyboard's RGB *behind* the render so the opaque keys occlude
        // it and the colour only reads through the inter-key gaps — light from
        // behind, not specks on top. Same effect as the home gallery, scaled to
        // this render with no pre-baked PNG (#272).
        .when_some(glow, |this, (geom, color)| {
            this.child(glow_canvas(geom, color))
        })
        .child(device_art)
}

#[derive(Clone, Copy)]
struct ModelRect {
    left: f32,
    width: f32,
    height: f32,
}

fn hotspots_layer(
    hotspots: &[Hotspot],
    model: ModelRect,
    focus: CalloutFocus,
    view: &Entity<MouseModelView>,
) -> impl IntoElement {
    div()
        .absolute()
        .left(px(model.left))
        .top(px(0.))
        .w(px(model.width))
        .h(px(model.height))
        .children(hotspots.iter().enumerate().map(|(idx, hotspot)| {
            hotspot_control(
                idx,
                *hotspot,
                focus.tone(hotspot.id),
                focus.selected == Some(hotspot.id),
                view,
            )
        }))
}

/// Shape-based silhouette used when no asset is cached for the device: a
/// square line drawing of the body, the wheel, its centre line and the two
/// side buttons, the way a datasheet draws a part it has no photo of.
#[derive(IntoElement)]
struct Silhouette {
    w: f32,
    h: f32,
}

impl RenderOnce for Silhouette {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { w, h } = self;
        let pal = theme::palette(cx);
        let part = |left: f32, top: f32, width: f32, height: f32| {
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .border_1()
                .border_color(pal.text_dim)
                .bg(pal.control)
        };
        div()
            .absolute()
            .inset_0()
            .w(px(w))
            .h(px(h))
            .border_1()
            .border_color(pal.text_muted)
            .bg(pal.muted)
            .child(part(w / 2. - 14., 90., 28., 110.))
            .child(
                div()
                    .absolute()
                    .left(px(w / 2.))
                    .top(px(20.))
                    .w(px(1.))
                    .h(px(240.))
                    .bg(pal.border),
            )
            .child(part(8., 210., 34., 150.))
    }
}

fn hotspot_control(
    idx: usize,
    hotspot: Hotspot,
    tone: Tone,
    selected: bool,
    view: &Entity<MouseModelView>,
) -> gpui::Div {
    let view = view.clone();
    let trigger = HotspotTrigger {
        id: ("hotspot-trigger", idx).into(),
        hotspot,
        tone,
        view,
        selected,
    };
    div()
        .absolute()
        .left(px(hotspot.x))
        .top(px(hotspot.y))
        .w(px(hotspot.w))
        .h(px(hotspot.h))
        .child(trigger)
}

#[derive(IntoElement)]
struct HotspotTrigger {
    id: ElementId,
    hotspot: Hotspot,
    tone: Tone,
    view: Entity<MouseModelView>,
    selected: bool,
}

/// Fill and edge of a callout terminus. At rest it is an ink square with a
/// 1 px halo in the sheet colour, so it reads over any product photo; lit, it
/// inverts; live, it is the diagram's one orange mark.
fn terminus_colors(tone: Tone, pal: Palette) -> (Hsla, Hsla) {
    match tone {
        Tone::Rest => (pal.ink, pal.page),
        Tone::Lit => (pal.inv_fg, pal.inv_bg),
        Tone::Live => (theme::accent(), pal.page),
    }
}

impl RenderOnce for HotspotTrigger {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        let (fill, edge) = terminus_colors(self.tone, pal);
        let selected = self.selected;
        let view = self.view;
        let click_view = view.clone();
        let hotspot = self.hotspot;
        let btn = hotspot.id;

        BaseButton::new(self.id)
            .selected(selected)
            .accessibility_label(tr!(
                "actions.bind_control",
                name => tr!(btn.translation_key())
            ))
            .aria_selected(selected)
            .flex()
            .items_center()
            .justify_center()
            .w(px(hotspot.w))
            .h(px(hotspot.h))
            .child(
                div()
                    .flex_none()
                    .size(px(TERMINUS))
                    .border_1()
                    .border_color(edge)
                    .bg(fill),
            )
            .focus_visible(move |style| style.border_1().border_color(pal.ink))
            .on_click(move |_event, _window, cx| {
                click_view.update(cx, |this, cx| {
                    this.select(btn);
                    cx.notify();
                });
            })
            .on_hover(move |hovered, _window, cx| {
                set_control_hovered(&view, btn, *hovered, cx);
            })
    }
}

#[cfg(test)]
mod tests;
