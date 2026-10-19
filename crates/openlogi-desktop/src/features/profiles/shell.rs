//! Reusable profile tabs and feature-independent controls.

use gpui::{
    App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled, Window, div, img, px,
};
use gpui_base::Button as BaseButton;
use gpui_component::{Icon, IconName, Selectable as _, h_flex, popover::Popover};

use super::catalog::{AppCatalogPicker, ApplicationIconState, ProfileIconCache};
use super::picker::add_app_popover;
use super::{ProfileChoice, ProfileScopeActions, ProfileScopeModel};
use crate::features::binding_editor::{compact_panel, divider, title};
use crate::ui::components::{MenuRow, ProfileTab};
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, Typography as _};

/// Height of the profile bar's chips and its two triggers, so the row reads
/// as one line of placards.
const BAR_CONTROL_H: f32 = 24.;
/// Inset of the scrolling tab strip, so the brackets of the first and last
/// chip stay inside its clip.
const TAB_STRIP_INSET: f32 = 6.;

/// Feature-independent profile switcher. Feature adapters provide the
/// profiles and own selection/removal behavior through [`ProfileScopeActions`].
#[derive(IntoElement)]
pub(crate) struct ProfileScopeShell {
    id_base: &'static str,
    model: ProfileScopeModel,
    catalog: Entity<AppCatalogPicker>,
    icons: ProfileIconCache,
    actions: ProfileScopeActions,
}

impl ProfileScopeShell {
    pub(super) fn new(
        id_base: &'static str,
        model: ProfileScopeModel,
        catalog: Entity<AppCatalogPicker>,
        icons: ProfileIconCache,
        actions: ProfileScopeActions,
    ) -> Self {
        Self {
            id_base,
            model,
            catalog,
            icons,
            actions,
        }
    }
}

impl RenderOnce for ProfileScopeShell {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        profile_scope_content(self, pal)
    }
}

/// The profile bar: a `PROFILE` placard, the profiles as square chips (the
/// one being edited inverted), the bracketed add-app trigger, and the options
/// trigger for a saved app profile. A ruled strip, never filled.
fn profile_scope_content(shell: ProfileScopeShell, pal: Palette) -> impl IntoElement + use<> {
    let default_selected = shell.model.editing_app.is_none();
    let selected_profile = shell
        .model
        .editing_app
        .as_deref()
        .and_then(|app| {
            shell
                .model
                .profiles
                .iter()
                .find(|profile| profile.app == app)
        })
        .cloned();
    let profile_tabs = shell
        .model
        .profiles
        .iter()
        .map(|profile| {
            let selected = shell.model.editing_app.as_deref() == Some(profile.app.as_str());
            let app = profile.app.clone();
            let actions = shell.actions.clone();
            ProfileTab::new(
                format!("{}:app:{}", shell.id_base, profile.app),
                profile.name.clone(),
            )
            .selected(selected)
            .on_click(move |_event, _window, cx| {
                actions.select(Some(app.clone()), cx);
            })
        })
        .collect::<Vec<_>>();
    let default_actions = shell.actions.clone();
    let options = selected_profile
        .filter(|profile| profile.persisted)
        .map(|profile| profile_options_popover(shell.id_base, profile, shell.actions.clone(), pal));

    h_flex()
        .flex_shrink_0()
        .w_full()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(pal.border)
        .bg(pal.page)
        .px_4()
        .py(px(10.))
        .child(dsm::mono_label(tr!("profiles.profile"), pal).flex_none())
        .child(
            h_flex()
                .id(format!("{}:tabs-scroll", shell.id_base))
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(8.))
                .px(px(TAB_STRIP_INSET))
                .overflow_x_scroll()
                .child(
                    ProfileTab::new(format!("{}:default", shell.id_base), tr!("common.default"))
                        .selected(default_selected)
                        .on_click(move |_event, _window, cx| {
                            default_actions.select(None, cx);
                        }),
                )
                .children(profile_tabs),
        )
        .child(add_app_popover(
            shell.id_base,
            shell.model.choices,
            shell.catalog,
            shell.icons,
            shell.actions,
            pal,
        ))
        .children(options)
}

/// A popover trigger in the profile bar: a square button at the chip height,
/// inverted while its popover is open. Its 1 px edge is clear until the
/// caller rules it. The caller wraps the popover in brackets.
pub(super) fn bar_trigger(id: impl Into<ElementId>, pal: Palette) -> BaseButton {
    BaseButton::new(id)
        .flex_none()
        .h(px(BAR_CONTROL_H))
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(pal.page)
        .text_caption()
        .text_color(pal.text_primary)
        .cursor_pointer()
        .styles(move |styles| {
            styles.selected(move |style| style.bg(pal.inv_bg).text_color(pal.inv_fg))
        })
        .focus_visible(move |style| style.border_color(pal.ink))
}

pub(super) fn application_mark(
    icon: ApplicationIconState,
    name: &str,
    edge: f32,
    pal: Palette,
) -> gpui::Div {
    let slot = h_flex()
        .size(px(edge))
        .flex_none()
        .items_center()
        .justify_center();
    match icon {
        ApplicationIconState::Ready(icon) => slot.child(img(icon).size(px(edge)).flex_none()),
        // A resolve in flight: an empty ruled tile, still, so a list of
        // loading rows never animates.
        ApplicationIconState::Loading => slot.border_1().border_color(pal.rule_soft),
        ApplicationIconState::Missing => {
            let initial = name
                .chars()
                .find(|character| !character.is_whitespace())
                .map_or_else(
                    || "?".to_string(),
                    |character| character.to_uppercase().to_string(),
                );
            slot.border_1()
                .border_color(pal.border)
                .text_mono()
                .text_color(pal.text_muted)
                .child(initial)
        }
    }
}

fn profile_options_popover(
    id_base: &'static str,
    profile: ProfileChoice,
    actions: ProfileScopeActions,
    pal: Palette,
) -> impl IntoElement {
    let trigger_id = SharedString::from(format!("{id_base}:profile-options"));
    dsm::bracketed(
        format!("{trigger_id}:brackets"),
        pal,
        Popover::new(format!("{id_base}:profile-options-popover"))
            .anchor(gpui::Anchor::TopRight)
            // `compact_panel` is the surface; the popover chrome would wrap it
            // in a second padded box.
            .appearance(false)
            .trigger(
                bar_trigger(trigger_id, pal)
                    .w(px(BAR_CONTROL_H))
                    .text_color(pal.text_muted)
                    .child(Icon::new(IconName::Ellipsis).size(px(14.))),
            )
            .content(move |_state, _window, cx| {
                let popover = cx.entity().downgrade();
                let profile = profile.clone();
                let actions = actions.clone();
                compact_panel(pal)
                    .w(px(224.))
                    .child(title(tr!("profiles.profile_options"), pal))
                    .child(divider(pal))
                    .child(
                        MenuRow::new(format!("{id_base}:remove-profile"))
                            .role(Role::MenuItem)
                            .child(div().child(tr!("profiles.remove_profile_dialog")))
                            .on_click(move |_event, window, cx| {
                                if let Some(popover) = popover.upgrade() {
                                    popover.update(cx, |state, cx| state.dismiss(window, cx));
                                }
                                actions.remove(profile.clone(), window, cx);
                            }),
                    )
            }),
    )
}
