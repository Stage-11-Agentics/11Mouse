//! The callout labels beside the mouse render: what each control's label says
//! and how it is placed in the side gutter.
//!
//! A label is the name half of an engineering-drawing callout: the button
//! name in mono uppercase over its binding in the grotesk, with one plain 1 px
//! line under both that takes the leader's tone. A selected label inverts as a
//! box; a hovered one takes brackets; the pressed control's label lights its
//! line and a status square in orange.

use super::super::geometry::LABEL_H;
use super::super::hotspots::{MouseControlId, Tone};
use super::super::leader_lines::{Label, Side, leader_color};
use super::super::thumbwheel::ThumbwheelPreset;
use crate::ui::action::localized_action_label;
use crate::ui::dsm;
use crate::ui::theme::{self, SelectableStyle as _, StatusMark, Typography as _};
use gpui::{
    App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_base::Button as BaseButton;
use gpui_component::h_flex;
use openlogi_core::binding::{Action, ButtonId, default_binding};

use super::{GlobalShapes, LABEL_W, ModelRect, MouseModelView, SIDE_GAP, set_control_hovered};

/// Room a status square takes in a label's name row, reserved whether or not
/// it is drawn, so the name never moves when the control is pressed.
const LIVE_MARK_W: f32 = 6.;

/// Position a selectable callout label at the label's slot in the side
/// gutter. Selection updates the fixed inspector; labels never own editor
/// overlays.
pub(super) fn label_control(
    idx: usize,
    label: Label,
    binding: SharedString,
    tone: Tone,
    model: ModelRect,
    selected: bool,
    view: &Entity<MouseModelView>,
) -> gpui::Div {
    let x = match label.side {
        Side::Left => model.left - SIDE_GAP - LABEL_W,
        Side::Right => model.left + model.width + SIDE_GAP,
    };
    let view = view.clone();
    let control = label.id;
    let trigger = LabelTrigger {
        id: ("label-trigger", idx).into(),
        label,
        binding,
        tone,
        selected,
        view,
    };
    div()
        .absolute()
        .left(px(x))
        .top(px(label.y - LABEL_H / 2.))
        .w(px(LABEL_W))
        .h(px(LABEL_H))
        .debug_selector(move || format!("label-card-{control:?}"))
        .child(trigger)
}

#[derive(IntoElement)]
struct LabelTrigger {
    id: ElementId,
    label: Label,
    binding: SharedString,
    tone: Tone,
    selected: bool,
    view: Entity<MouseModelView>,
}

impl RenderOnce for LabelTrigger {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let selected = self.selected;
        let btn = self.label.id;
        let view = self.view;
        let click_view = view.clone();
        let pal = theme::palette(cx);
        let live = self.tone == Tone::Live;
        // Always show the action the button actually performs, in the same
        // neutral value colour whether it is the default or customised.
        let binding_description = self.binding.clone();
        let button_name = tr!(self.label.id.translation_key());
        // The underline continues the leader: dim, ink, or orange. Inverted,
        // the box itself is the mark and the line melts into it.
        let rule = if selected {
            pal.inv_bg
        } else {
            leader_color(self.tone, pal)
        };
        let (name_color, binding_color) = if selected {
            (pal.inv_fg, pal.inv_fg)
        } else {
            (pal.text_muted, pal.text_primary)
        };
        let trigger = BaseButton::new(self.id)
            .selected(selected)
            .accessibility_label(tr!("actions.bind_control", name => button_name.clone()))
            .aria_description(binding_description)
            .aria_selected(selected)
            .flex()
            .flex_col()
            .items_stretch()
            .justify_center()
            .w(px(LABEL_W))
            .h(px(LABEL_H))
            .border_1()
            .border_color(gpui::transparent_black())
            .selected_fill(selected, pal)
            .cursor_pointer()
            .focus_visible(move |s| s.border_color(pal.ink))
            .child(
                h_flex()
                    .px_2()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_placard()
                            .text_color(name_color)
                            .child(SharedString::from(button_name.to_uppercase())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(px(LIVE_MARK_W))
                            .when(live, |slot| {
                                slot.child(dsm::status_square(StatusMark::Live, pal))
                            }),
                    ),
            )
            // Current binding: the value, the same size as the action rows it
            // edits. Shrink and ellipsize so a long action name stays inside.
            .child(
                div()
                    .px_2()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_body()
                    .text_color(binding_color)
                    .child(self.binding)
                    .debug_selector(move || format!("label-value-row-{btn:?}")),
            )
            .child(div().mt_1().w_full().h(px(1.)).flex_none().bg(rule))
            .on_click(move |_event, _window, cx| {
                click_view.update(cx, |this, cx| {
                    this.select(btn);
                    cx.notify();
                });
            })
            .on_hover(move |hovered, _window, cx| {
                set_control_hovered(&view, btn, *hovered, cx);
            });
        dsm::bracketed(format!("callout-label:{btn:?}"), pal, trigger)
    }
}

/// What a control's callout label says it does.
pub(super) fn binding_label_for_control(
    control: MouseControlId,
    bindings: &std::collections::BTreeMap<ButtonId, Action>,
    shapes: &GlobalShapes,
) -> SharedString {
    if control
        .button()
        .is_some_and(|button| shapes.gesture_buttons.contains(&button))
    {
        return tr!("actions.five_directions");
    }
    if let Some(binding) = control
        .button()
        .and_then(|button| shapes.double_presses.get(&button))
    {
        return tr!(
            "actions.double_press_summary",
            single => localized_action_label(binding.single()).to_string(),
            double => localized_action_label(binding.double()).to_string()
        );
    }

    match control {
        MouseControlId::Button(button) => {
            let action = bindings
                .get(&button)
                .cloned()
                .unwrap_or_else(|| default_binding(button));
            localized_action_label(&action)
        }
        MouseControlId::ThumbwheelRotation => {
            let backward = bindings
                .get(&ButtonId::ThumbwheelScrollDown)
                .cloned()
                .unwrap_or_else(|| default_binding(ButtonId::ThumbwheelScrollDown));
            let forward = bindings
                .get(&ButtonId::ThumbwheelScrollUp)
                .cloned()
                .unwrap_or_else(|| default_binding(ButtonId::ThumbwheelScrollUp));
            ThumbwheelPreset::recognize(&backward, &forward).map_or_else(
                || tr!("common.custom"),
                |preset| tr!(preset.translation_key()),
            )
        }
    }
}
