//! Reusable, theme-aware desktop components, drawn in Datasheet Mono.
//!
//! These components own their semantic state and resolve the active palette at
//! render time, so callers do not have to thread colours through free-function
//! builders. Selection is inversion, hover is brackets, and nothing jumps: a
//! toggle's state word sits in a fixed box, a chip keeps its edge at rest.

use gpui::{
    AnyElement, App, ClickEvent, ElementId, Entity, InteractiveElement, Interactivity, IntoElement,
    ParentElement, Pixels, RenderOnce, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    Disableable, Icon, IconName, Selectable, Sizable, Size, h_flex,
    input::{Input, InputState},
    searchable_list::SearchableListDelegate,
    select::{Select, SelectState},
    switch::Switch,
    v_flex,
};

use super::dsm;
use super::theme::{self, SelectableStyle as _, Typography as _};

/// A gpui-component button at the house control height.
///
/// gpui-component's size ladder (20/24/32/44 px) has no step at the app's
/// 30 px control rhythm, and this rev's custom `Size::Size` is broken for
/// heights (`input_h` falls through to 24 px, and the text scales with the
/// size). Standalone form controls therefore take `.small()` typography and
/// pin [`theme::CONTROL_H`] explicitly — construct them through these
/// helpers; a bare `.small()` on one is a bug. Ghost and link affordances,
/// pills, and icon-only toggles stay on the stock ladder on purpose.
pub(crate) fn control_button(id: impl Into<ElementId>) -> gpui_component::button::Button {
    gpui_component::button::Button::new(id)
        .small()
        .h(px(theme::CONTROL_H))
}

/// A single-line input at the house control height; see [`control_button`].
/// Pins via `min_h` because the inherent `Input::h` is multi-line-only.
pub(crate) fn control_input(state: &Entity<InputState>) -> Input {
    Input::new(state).small().min_h(px(theme::CONTROL_H))
}

/// Re-derive an input's placeholder from the current locale.
///
/// Placeholders are stored inside [`InputState`] at construction, so a live
/// language switch leaves them stale — the owning view calls this from render
/// with a fresh `tr!` string to keep them current. Guarded, because
/// `set_placeholder` notifies unconditionally and a bare per-render call would
/// re-render forever.
pub(crate) fn localize_placeholder(
    state: &Entity<InputState>,
    text: SharedString,
    window: &mut Window,
    cx: &mut App,
) {
    if *state.read(cx).presentation().placeholder() != text {
        state.update(cx, |state, cx| state.set_placeholder(text, window, cx));
    }
}

/// A select trigger at the house control height; see [`control_button`].
pub(crate) fn control_select<D: SearchableListDelegate + 'static>(
    state: &Entity<SelectState<D>>,
) -> Select<D> {
    Select::new(state).small().min_h(px(theme::CONTROL_H))
}

/// Width reserved for a toggle's state word, so `ON` and `OFF` (or a custom
/// word) swap in place and the switch beside them never moves.
const TOGGLE_WORD_W: f32 = 30.;

/// A controlled on/off switch with a fixed-width mono state word beside it.
/// The switch takes brackets on hover; the word is a readout, not a control.
#[derive(IntoElement)]
pub(crate) struct Toggle {
    id: ElementId,
    selected: bool,
    disabled: bool,
    size: Size,
    label: Option<SharedString>,
    icon: Option<IconName>,
    min_width: Option<Pixels>,
    on_change: Option<SwitchHandler>,
}

type SwitchHandler = std::rc::Rc<dyn Fn(&bool, &mut Window, &mut App)>;

impl Toggle {
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            selected: false,
            disabled: false,
            size: Size::Small,
            label: None,
            icon: None,
            min_width: None,
            on_change: None,
        }
    }

    /// A word to show in place of the ON / OFF default (e.g. "unavailable").
    #[must_use]
    pub(crate) fn label(mut self, label: impl Into<Option<SharedString>>) -> Self {
        self.label = label.into();
        self
    }

    #[must_use]
    pub(crate) fn icon(mut self, icon: impl Into<Option<IconName>>) -> Self {
        self.icon = icon.into();
        self
    }

    #[must_use]
    pub(crate) fn min_width(mut self, width: impl Into<Option<Pixels>>) -> Self {
        self.min_width = width.into();
        self
    }

    #[must_use]
    pub(crate) fn on_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(std::rc::Rc::new(handler));
        self
    }
}

impl Selectable for Toggle {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl Disableable for Toggle {
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Sizable for Toggle {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl RenderOnce for Toggle {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        let word = self.label.unwrap_or_else(|| {
            if self.selected {
                tr!("common.on")
            } else {
                tr!("common.off")
            }
        });
        let mut toggle = Switch::new(self.id.clone())
            .checked(self.selected)
            .disabled(self.disabled)
            .with_size(self.size)
            .accessibility_label(word.clone())
            .color(pal.ink);
        if let Some(handler) = self.on_change {
            toggle = toggle.on_click(move |selected, window, cx| handler(selected, window, cx));
        }
        let word_color = if self.selected && !self.disabled {
            pal.text_primary
        } else {
            pal.text_muted
        };
        h_flex()
            .items_center()
            .gap_2()
            .when_some(self.min_width, |row, width| {
                row.min_w(width).justify_center()
            })
            .when_some(self.icon, |row, icon| row.child(Icon::new(icon).size_3()))
            .child(dsm::bracketed(
                format!("toggle:{:?}", self.id),
                pal,
                toggle,
            ))
            .child(
                div()
                    .flex_none()
                    .w(px(TOGGLE_WORD_W))
                    .text_placard()
                    .text_color(word_color)
                    .whitespace_nowrap()
                    .child(word.to_uppercase()),
            )
    }
}

/// A zone of a sheet: a lettered zone label with a rule running to the edge,
/// and the content under it. The datasheet's unit of grouping, in place of a
/// filled, rounded card. Used by the device-detail panels.
#[derive(IntoElement)]
pub(crate) struct PanelCard {
    title: SharedString,
    index: Option<SharedString>,
    content: AnyElement,
    fill: bool,
}

impl PanelCard {
    /// A zone named `title`. The `icon` the old card carried is no longer
    /// drawn — Datasheet Mono has no decorative icons — and is accepted only
    /// so call sites keep compiling until each names its zone with
    /// [`Self::index`].
    pub(crate) fn new(
        title: impl Into<SharedString>,
        _icon: Icon,
        content: impl IntoElement,
    ) -> Self {
        Self {
            title: title.into(),
            index: None,
            content: content.into_any_element(),
            fill: false,
        }
    }

    /// The zone's letter or number (`A`, `01`), drawn in the inverted square
    /// that heads it.
    #[must_use]
    pub(crate) fn index(mut self, index: impl Into<SharedString>) -> Self {
        self.index = Some(index.into());
        self
    }

    #[must_use]
    pub(crate) fn fill(mut self) -> Self {
        self.fill = true;
        self
    }
}

impl RenderOnce for PanelCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        v_flex()
            .w_full()
            .when(self.fill, gpui::Styled::h_full)
            .max_w_full()
            .min_w_0()
            .gap(theme::CARD_GAP.rems())
            .when(!self.title.is_empty(), |this| {
                this.child(match self.index {
                    Some(index) => dsm::zone_label(index, self.title, pal),
                    None => h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(10.))
                        .child(dsm::mono_value(self.title, pal))
                        .child(div().flex_1().h(px(1.)).bg(pal.border)),
                })
            })
            .child(self.content)
    }
}

type ClickHandler = std::rc::Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A full-width row in an action menu or picker list. Selected rows invert;
/// every row takes brackets on hover. Lists that hold these must inset their
/// rows from the list edge so the brackets fit outside.
#[derive(IntoElement)]
pub(crate) struct MenuRow {
    id: ElementId,
    base: BaseButton,
    selected: bool,
    children: Vec<AnyElement>,
    on_click: Option<ClickHandler>,
}

impl MenuRow {
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: BaseButton::new(id.clone()),
            id,
            selected: false,
            children: Vec::new(),
            on_click: None,
        }
    }

    /// Set the accessibility role for this row's semantic button.
    #[must_use]
    pub(crate) fn role(mut self, role: Role) -> Self {
        self.base = self.base.role(role);
        self
    }

    #[must_use]
    pub(crate) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(std::rc::Rc::new(handler));
        self
    }
}

impl Selectable for MenuRow {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl ParentElement for MenuRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for MenuRow {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for MenuRow {}

impl RenderOnce for MenuRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        let selected = self.selected;
        let row = self
            .base
            .selected(selected)
            .aria_selected(selected)
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1p5()
            .text_body()
            .text_color(pal.text_primary)
            .selected_fill(selected, pal)
            .cursor_pointer()
            .children(self.children)
            .when_some(self.on_click, |row, handler| {
                row.on_click(move |event, window, cx| handler(event, window, cx))
            });
        dsm::bracketed(format!("menu-row:{:?}", self.id), pal, row).w_full()
    }
}

/// A selectable profile chip: a square, edged tab that inverts when selected
/// and takes brackets on hover.
#[derive(IntoElement)]
pub(crate) struct ProfileTab {
    id: ElementId,
    base: BaseButton,
    label: SharedString,
    icon: Option<Icon>,
    selected: bool,
    children: Vec<AnyElement>,
    on_click: Option<ClickHandler>,
    delete: Option<(ElementId, ClickHandler)>,
}

impl ProfileTab {
    pub(crate) fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            base: BaseButton::new(id.clone()).role(Role::Tab),
            id,
            label: label.into(),
            icon: None,
            selected: false,
            children: Vec::new(),
            on_click: None,
            delete: None,
        }
    }

    /// A mark before the label, for a tab that is an action rather than a
    /// profile (the one that creates a new profile).
    #[must_use]
    pub(crate) fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    #[must_use]
    pub(crate) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(std::rc::Rc::new(handler));
        self
    }

    #[must_use]
    pub(crate) fn on_delete(
        mut self,
        id: impl Into<ElementId>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.delete = Some((id.into(), std::rc::Rc::new(handler)));
        self
    }
}

impl Selectable for ProfileTab {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl ParentElement for ProfileTab {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl InteractiveElement for ProfileTab {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl StatefulInteractiveElement for ProfileTab {}

impl RenderOnce for ProfileTab {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        let has_delete = self.delete.is_some();
        let label = self.label;
        let selected = self.selected;
        let tab = self
            .base
            .selected(selected)
            .aria_selected(selected)
            .accessibility_label(label.clone())
            .when(!has_delete, gpui::Styled::px_2)
            .when(has_delete, |tab| tab.pl_2().pr_1())
            .flex()
            .h(px(24.))
            .gap_1p5()
            .items_center()
            .selected_border(selected, pal)
            .text_caption()
            .text_color(pal.text_primary)
            .bg(pal.page)
            .selected_fill(selected, pal)
            .cursor_pointer()
            .when_some(self.icon, |tab, icon| tab.child(icon.size_3()))
            .child(label.clone())
            .children(self.children)
            .when_some(self.on_click, |tab, handler| {
                tab.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .when_some(self.delete, |tab, (id, handler)| {
                let ink = if selected { pal.inv_fg } else { pal.text_muted };
                tab.child(
                    BaseButton::new(id)
                        .accessibility_label(
                            tr!("common.remove_named_item", name => label.to_string()),
                        )
                        .px_0p5()
                        .text_color(ink)
                        .child(Icon::new(IconName::Close).size_3())
                        .on_click(move |event, window, cx| {
                            cx.stop_propagation();
                            handler(event, window, cx);
                        }),
                )
            });
        dsm::bracketed(format!("profile-tab:{:?}", self.id), pal, tab)
    }
}

/// A container for one DPI preset and its actions: an edged square chip that
/// inverts when it is the active preset and takes brackets on hover.
#[derive(IntoElement)]
pub(crate) struct PresetChip {
    id: ElementId,
    base: Stateful<gpui::Div>,
    selected: bool,
    children: Vec<AnyElement>,
}

impl PresetChip {
    pub(crate) fn new(id: impl Into<ElementId>) -> Self {
        let id = id.into();
        Self {
            base: h_flex().id(id.clone()),
            id,
            selected: false,
            children: Vec::new(),
        }
    }
}

impl Selectable for PresetChip {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl ParentElement for PresetChip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PresetChip {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        let selected = self.selected;
        let chip = self
            .base
            .h(px(28.))
            .px_1()
            .gap_1()
            .items_center()
            .selected_border(selected, pal)
            .bg(pal.page)
            .text_mono()
            .text_color(pal.text_primary)
            .selected_fill(selected, pal)
            .children(self.children);
        dsm::bracketed(format!("preset-chip:{:?}", self.id), pal, chip)
    }
}

#[cfg(test)]
mod tests;
