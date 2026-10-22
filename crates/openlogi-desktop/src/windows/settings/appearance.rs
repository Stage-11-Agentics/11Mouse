//! Appearance settings page: language, mode, theme grid, app icon, radius,
//! scale.

use std::rc::Rc;

use gpui::{
    App, ElementId, Entity, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div, img, prelude::FluentBuilder as _, px,
};
use gpui_component::{
    ActiveTheme as _, Selectable as _, Theme, ThemeColor, ThemeMode, ThemeRegistry, h_flex,
    input::InputState, select::SelectState, theme::ThemeConfig, v_flex,
};
use openlogi_core::config::{AppIcon, Appearance, UiScale};

use super::language::{LanguageOption, language_select_field};
use super::sheet::{self, Sheet};
use super::{SettingsView, ThemeFilter};
use crate::platform::app_icon::AppIconExt as _;
use crate::state::AppState;
use crate::ui::choice_card::ChoiceCard;
use crate::ui::components::control_input;
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, SelectableStyle as _, Typography as _};

/// Fixed segment widths, sized for the widest English label in each control
/// so the cells never change width as the selection moves.
const MODE_CELL_W: f32 = 112.;
const RADIUS_CELL_W: f32 = 80.;
const SCALE_CELL_W: f32 = 60.;
const FILTER_CELL_W: f32 = 64.;
/// A theme card's width and its swatch's height.
const THEME_CARD_W: f32 = 132.;
const THEME_SWATCH_H: f32 = 54.;
/// Height of the name row under a swatch or an icon preview.
const NAME_ROW_H: f32 = 24.;
/// An app-icon card's preview box and the icon render inside it.
const ICON_CARD_W: f32 = 104.;
const ICON_PREVIEW: f32 = 64.;
/// Gap between cards in a choice grid: wide enough for hover brackets.
const CARD_GAP: f32 = 12.;

/// The Appearance page: the interface language; the light/dark mode, the
/// theme grid and (macOS) the app icon; corner radius and interface scale.
/// Every theme here re-skins the whole app — the bespoke surfaces read the
/// same `cx.theme()` tokens as the framework widgets.
pub(super) fn sheet(
    view: &Entity<SettingsView>,
    filter: ThemeFilter,
    theme_search: &Entity<InputState>,
    language_select: &Entity<SelectState<Vec<LanguageOption>>>,
    cx: &App,
) -> Sheet {
    let pal = theme::palette(cx);

    let language = sheet::rows().child(dsm::sheet_row(
        tr!("appearance.interface_language"),
        Some(tr!("appearance.choose_the_interface_language")),
        language_select_field(language_select),
        pal,
    ));

    let theme_rows = sheet::rows()
        .child(dsm::sheet_row(
            tr!("appearance.appearance_mode"),
            Some(tr!("appearance.appearance_mode_description")),
            mode_segment(cx, pal),
            pal,
        ))
        .child(dsm::sheet_row_stacked(
            tr!("appearance.color_theme"),
            None,
            theme_picker(view, theme_search, filter, cx, pal),
            pal,
        ));
    // Only macOS can wear a chosen icon: Windows embeds one into the executable
    // at build time and Linux installs a fixed one from the package.
    let theme_rows = theme_rows.when(cfg!(target_os = "macos"), |rows| {
        rows.child(dsm::sheet_row_stacked(
            tr!("appearance.app_icon"),
            Some(tr!("appearance.app_icon_description")),
            icon_picker(cx, pal),
            pal,
        ))
    });

    let interface = sheet::rows()
        .child(dsm::sheet_row(
            tr!("appearance.corner_radius"),
            Some(tr!("appearance.roundness_of_buttons_cards_and_controls")),
            radius_segment(cx, pal),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("appearance.interface_scale"),
            Some(tr!("appearance.scale_text_and_interface_spacing")),
            scale_segment(cx, pal),
            pal,
        ));

    Sheet::new(tr!("appearance.appearance_lede"))
        .zone(tr!("appearance.language"), language, pal)
        .zone(tr!("appearance.theme"), theme_rows, pal)
        .zone(tr!("appearance.zone_interface"), interface, pal)
}

/// The stored light/dark preference (defaults to following the OS).
fn appearance_of(cx: &App) -> Appearance {
    AppState::try_read(cx).map_or(Appearance::System, |s| s.app_settings().appearance)
}

/// Persist an appearance-mode choice and re-apply the live theme.
fn set_appearance(cx: &mut App, appearance: Appearance) {
    AppState::apply(cx, |state| state.commit_appearance(appearance));
    theme::apply_from_settings(None, cx);
}

/// Persist a corner-radius choice and re-apply the live theme. `None` defers to
/// the active theme's own radius.
fn set_radius(cx: &mut App, radius: Option<u8>) {
    AppState::apply(cx, |state| state.commit_ui_radius(radius));
    theme::apply_from_settings(None, cx);
}

/// Persist an interface-scale choice and repaint every desktop window. Each
/// root applies its own rem size on that repaint, avoiding a re-entrant update
/// of the Settings window currently dispatching this click.
fn set_scale(cx: &mut App, scale: UiScale) {
    AppState::apply(cx, |state| state.commit_ui_scale(scale));
    cx.refresh_windows();
}

/// LIGHT | DARK | FOLLOW SYSTEM, as fixed segments.
fn mode_segment(cx: &App, pal: Palette) -> impl IntoElement {
    const MODES: [Appearance; 3] = [Appearance::Light, Appearance::Dark, Appearance::System];
    let current = appearance_of(cx);
    let labels = [
        tr!("common.light"),
        tr!("appearance.dark"),
        tr!("appearance.follow_system"),
    ];
    dsm::segmented(
        "appearance-mode",
        px(MODE_CELL_W),
        MODES
            .into_iter()
            .zip(labels)
            .map(|(mode, label)| (label, mode == current))
            .collect(),
        |index, _, cx| {
            if let Some(mode) = MODES.get(index) {
                set_appearance(cx, *mode);
            }
        },
        pal,
    )
}

/// SHARP | DEFAULT | ROUND. "Default" stores `None` — defer to the active
/// theme's own radius — rather than a fixed 6px, so it neither mis-highlights
/// under themes with a different radius nor traps the user away from the
/// theme default.
fn radius_segment(cx: &App, pal: Palette) -> impl IntoElement {
    const OPTIONS: [Option<u8>; 3] = [Some(0), None, Some(12)];
    let current = AppState::try_read(cx).and_then(|s| s.app_settings().ui_radius);
    let labels = [
        tr!("common.sharp"),
        tr!("common.default"),
        tr!("appearance.round"),
    ];
    dsm::segmented(
        "corner-radius",
        px(RADIUS_CELL_W),
        OPTIONS
            .into_iter()
            .zip(labels)
            .map(|(radius, label)| (label, radius == current))
            .collect(),
        |index, _, cx| {
            if let Some(radius) = OPTIONS.get(index) {
                set_radius(cx, *radius);
            }
        },
        pal,
    )
}

/// The supported interface-scale presets. Keeping this finite makes every
/// layout state reviewable and avoids arbitrary values that can render a
/// window unusable.
fn scale_segment(cx: &App, pal: Palette) -> impl IntoElement {
    let current =
        AppState::try_read(cx).map_or_else(UiScale::default, |state| state.app_settings().ui_scale);
    dsm::segmented(
        "interface-scale",
        px(SCALE_CELL_W),
        UiScale::ALL
            .iter()
            .map(|scale| {
                (
                    SharedString::from(format!("{}%", scale.percent())),
                    *scale == current,
                )
            })
            .collect(),
        |index, _, cx| {
            if let Some(scale) = UiScale::ALL.get(index) {
                set_scale(cx, *scale);
            }
        },
        pal,
    )
}

/// The app-icon picker: one card per icon, each showing a render of the
/// compiled icon rather than its artwork, so the choice looks like what macOS
/// will draw.
fn icon_picker(cx: &App, pal: Palette) -> impl IntoElement {
    let current =
        AppState::try_read(cx).map_or_else(AppIcon::default, |state| state.app_settings().app_icon);
    h_flex()
        .flex_wrap()
        .gap(px(CARD_GAP))
        .items_start()
        .children(AppIcon::ALL.map(|icon| icon_card(icon, current == icon, pal)))
}

/// One icon card: a square edged preview over a name row. The icon the app is
/// wearing has a 1 px ink edge and an inverted name row.
fn icon_card(icon: AppIcon, selected: bool, pal: Palette) -> impl IntoElement {
    let preview = icon.preview();
    let label = icon_label(icon);
    let card = ChoiceCard::new(SharedString::from(icon.to_string()), label.clone())
        .selected(selected)
        .w(px(ICON_CARD_W))
        .border_1()
        .border_color(if selected { pal.ink } else { pal.border })
        .bg(pal.page)
        .cursor_pointer()
        .focus_visible(move |style| style.border_color(pal.ink))
        .child(
            div()
                .w_full()
                .h(px(ICON_CARD_W - 16.))
                .flex()
                .items_center()
                .justify_center()
                // No preview means a bundle built before this icon existed;
                // the card stays, empty, rather than shifting the row.
                .when_some(preview, |this, path| {
                    this.child(img(path).size(px(ICON_PREVIEW)))
                }),
        )
        .child(name_row(label, None, selected, pal))
        .on_click(move |_, _, cx| AppState::apply(cx, |state| state.commit_app_icon(icon)));
    sheet::bracket_unless_selected(selected, format!("icon-card:{icon}"), pal, card)
}

/// What an icon is called in the picker. Proper nouns, so they are not
/// translated — the same reasoning as the theme names in the grid above.
fn icon_label(icon: AppIcon) -> SharedString {
    match icon {
        AppIcon::Openlogi => "OpenLogi".into(),
        AppIcon::Prism => "Prism".into(),
        AppIcon::Trackball => "Trackball".into(),
    }
}

/// The name row under a card's preview: a choice square, the name, and an
/// optional mono tag at the right edge. Inverted when the card is chosen;
/// a 1 px rule separates it from the preview otherwise.
fn name_row(
    name: SharedString,
    tag: Option<SharedString>,
    selected: bool,
    pal: Palette,
) -> impl IntoElement {
    let tag_ink = if selected { pal.inv_fg } else { pal.text_muted };
    h_flex()
        .w_full()
        .h(px(NAME_ROW_H))
        .px(px(8.))
        .gap(px(6.))
        .items_center()
        .border_t_1()
        .border_color(if selected { pal.ink } else { pal.border })
        .text_color(pal.text_primary)
        .selected_fill(selected, pal)
        .child(super::general::choice_square(selected, pal))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_caption()
                .child(name),
        )
        .when_some(tag, |row, tag| {
            row.child(
                div()
                    .flex_none()
                    .text_placard()
                    .text_color(tag_ink)
                    .child(tag.to_uppercase()),
            )
        })
}

/// The mode filter and name search over the theme grid. Each card previews
/// the theme's own colours and, on click, stores it for the matching mode.
fn theme_picker(
    view: &Entity<SettingsView>,
    theme_search: &Entity<InputState>,
    filter: ThemeFilter,
    cx: &App,
    pal: Palette,
) -> impl IntoElement {
    const FILTERS: [ThemeFilter; 3] = [ThemeFilter::All, ThemeFilter::Light, ThemeFilter::Dark];
    let active = cx.theme().theme_name().clone();
    let query = theme_search.read(cx).value().trim().to_lowercase();
    // Collect just the preview colours per theme (small + `Copy`), so the 1.8 KB
    // `ThemeColor` isn't held across the element build.
    let themes: Vec<(SharedString, ThemeMode, Swatch)> = {
        let registry = ThemeRegistry::global(cx);
        registry
            .sorted_themes()
            .into_iter()
            .filter(|cfg| match filter {
                ThemeFilter::All => true,
                ThemeFilter::Light => !cfg.mode.is_dark(),
                ThemeFilter::Dark => cfg.mode.is_dark(),
            })
            .filter(|cfg| query.is_empty() || cfg.name.to_lowercase().contains(&query))
            .map(|cfg| {
                let colors = resolved_colors(cfg);
                let swatch = Swatch {
                    bg: colors.background,
                    primary: colors.primary,
                    foreground: colors.foreground,
                };
                (cfg.name.clone(), cfg.mode, swatch)
            })
            .collect()
    };

    let grid = if themes.is_empty() {
        div()
            .py(px(8.))
            .text_body()
            .text_color(pal.text_muted)
            .child(tr!("appearance.no_themes_match_query", query => query))
    } else {
        h_flex()
            .w_full()
            .flex_wrap()
            .gap(px(CARD_GAP))
            .children(themes.into_iter().map(|(name, mode, swatch)| {
                let selected = name == active;
                theme_card(name, mode, swatch, selected, pal)
            }))
    };

    let view = view.clone();
    let labels = [
        tr!("common.all"),
        tr!("common.light"),
        tr!("appearance.dark"),
    ];
    v_flex()
        .w_full()
        .gap(px(16.))
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .child(dsm::segmented(
                    "theme-filter",
                    px(FILTER_CELL_W),
                    FILTERS
                        .into_iter()
                        .zip(labels)
                        .map(|(value, label)| (label, value == filter))
                        .collect(),
                    move |index, _, cx| {
                        let Some(value) = FILTERS.get(index).copied() else {
                            return;
                        };
                        view.update(cx, |this, cx| {
                            this.theme_filter = value;
                            cx.notify();
                        });
                    },
                    pal,
                ))
                .child(
                    div()
                        .w(px(200.))
                        .flex_shrink_0()
                        .child(control_input(theme_search).cleanable(true)),
                ),
        )
        .child(grid)
}

/// Resolve a theme config's colours into a concrete [`ThemeColor`] for its
/// preview, without touching the global theme (mirrors gpui-component's own
/// theme picker).
fn resolved_colors(cfg: &Rc<ThemeConfig>) -> ThemeColor {
    let base = if cfg.mode.is_dark() {
        ThemeColor::dark()
    } else {
        ThemeColor::light()
    };
    let mut temp = Theme::from(base.as_ref());
    temp.apply_config(cfg);
    temp.colors
}

/// The three resolved colours a theme card previews. Small + `Copy` so it can
/// be collected and passed by value.
#[derive(Clone, Copy)]
struct Swatch {
    bg: Hsla,
    primary: Hsla,
    foreground: Hsla,
}

/// One theme card: a square swatch drawn in the theme's own colours over a
/// name row with its LIGHT / DARK tag. The active theme has a 1 px ink edge
/// and an inverted name row; the others take brackets on hover.
fn theme_card(
    name: SharedString,
    mode: ThemeMode,
    swatch: Swatch,
    selected: bool,
    pal: Palette,
) -> impl IntoElement {
    let stored = name.clone();
    let group = format!("theme-card:{name}");
    let tag = if mode.is_dark() {
        tr!("appearance.dark")
    } else {
        tr!("common.light")
    };
    let card = ChoiceCard::new((ElementId::from("theme"), name.clone()), name.clone())
        .selected(selected)
        .w(px(THEME_CARD_W))
        .border_1()
        .border_color(if selected { pal.ink } else { pal.border })
        .bg(pal.page)
        .cursor_pointer()
        .focus_visible(move |style| style.border_color(pal.ink))
        .child(
            v_flex()
                .h(px(THEME_SWATCH_H))
                .w_full()
                .p(px(8.))
                .gap(px(4.))
                .bg(swatch.bg)
                .child(div().w(px(40.)).h(px(4.)).bg(swatch.primary))
                .child(
                    div()
                        .w(px(66.))
                        .h(px(4.))
                        .bg(swatch.foreground)
                        .opacity(0.7),
                )
                .child(
                    div()
                        .w(px(34.))
                        .h(px(4.))
                        .bg(swatch.foreground)
                        .opacity(0.4),
                ),
        )
        .child(name_row(name, Some(tag), selected, pal))
        .on_click(move |_, _, cx| {
            let chosen = stored.to_string();
            AppState::apply(cx, move |s| {
                let events = s.commit_theme(mode, Some(chosen.clone()));
                // Picking a theme configures the light or dark *slot*. Only pin
                // the mode when the user has already chosen an explicit
                // Light/Dark mode — a "Follow System" preference must survive so
                // configuring (say) the dark slot doesn't force the whole app to
                // dark.
                if s.app_settings().appearance != Appearance::System {
                    return events.and(s.commit_appearance(match mode {
                        ThemeMode::Light => Appearance::Light,
                        ThemeMode::Dark => Appearance::Dark,
                    }));
                }
                events
            });
            theme::apply_from_settings(None, cx);
        });
    sheet::bracket_unless_selected(selected, group, pal, card)
}
