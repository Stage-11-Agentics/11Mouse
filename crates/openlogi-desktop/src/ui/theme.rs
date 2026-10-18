//! OpenLogi UI theme and shared sizes — Datasheet Mono.
//!
//! The app is drawn as an instrument's datasheet: square solid surfaces, 1 px
//! rules, mono numerals and uppercase labels, one orange that only ever marks
//! something live. The spec is `aesthetics/datasheet-mono/AESTHETIC.md`; the
//! overlay's ring is the in-repo reference. Three layers:
//!
//! - **The accent** is fixed: international orange, shared with the overlay
//!   through `openlogi-ui`. Selection is drawn by inversion and hover by
//!   brackets ([`crate::ui::dsm`]), never by the accent.
//! - **Surface / text** colours flip with the appearance and live in
//!   [`Palette`], chosen by [`palette`] from the active gpui-component theme.
//!   The bundled "Datasheet Mono" themes (`themes/openlogi.json`) carry the
//!   spec's tokens; any other theme the user picks re-skins the same drawing.
//! - **Type** is two faces: the grotesk (SF Pro) for prose and the mono
//!   (JetBrains Mono) for every label and number, through [`Typography`].

#[cfg(test)]
use gpui::rgb;
use gpui::{
    App, FontFeatures, FontWeight, Hsla, Pixels, Rems, Rgba, Styled, Window, px, rems,
};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode, ThemeRegistry};
use openlogi_core::config::{Appearance, UiScale};
use std::sync::Arc;

use crate::state::AppState;

use super::spacing::DynamicSpacing;

// The accent lives in `openlogi-ui` so the overlay paints the same orange this
// app does — it cannot depend on this crate. Re-exported so screens keep
// reading it off `theme::`, beside the appearance-derived [`Palette`].
pub use openlogi_ui::color::{ACCENT, accent};

/// The mono face every label and number is set in. SF Mono is not a
/// registered family on macOS, so GPUI cannot name it; JetBrains Mono is what
/// the overlay's ring readout uses too.
pub const MONO: &str = "JetBrains Mono";

/// Sizes that several components need to agree on.
pub const HEADER_H: f32 = 64.;
pub const FOOTER_H: f32 = 40.;
pub const DETAIL_RAIL_W: f32 = 168.;
/// Height of standalone form controls: buttons, text inputs, tabs.
/// gpui-component's `.small()` maps to a 24 px `h_6`, which reads undersized
/// against this 30 px control rhythm — small controls pin the height
/// explicitly (single-line `Input`s via `min_h`; their inherent `h` is
/// multi-line-only and would be ignored).
pub const CONTROL_H: f32 = 30.;

const BASE_REM_SIZE: f32 = 16.;

/// Maximum-width scale for detail-tab content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentWidth {
    /// Compact explanatory copy and empty-state text (440 px at 100%).
    Narrow,
    /// A single compact settings card (560 px at 100%).
    Small,
    /// A wider single panel (680 px at 100%).
    Medium,
    /// A two-column settings layout (920 px at 100%).
    Large,
    /// A device visual beside its controls (980 px at 100%).
    ExtraLarge,
    /// The widest workspace layout (1040 px at 100%).
    DoubleExtraLarge,
}

impl ContentWidth {
    /// Resolve this semantic width in scalable rem units.
    #[must_use]
    pub const fn rems(self) -> Rems {
        match self {
            Self::Narrow => rems(27.5),
            Self::Small => rems(35.),
            Self::Medium => rems(42.5),
            Self::Large => rems(57.5),
            Self::ExtraLarge => rems(61.25),
            Self::DoubleExtraLarge => rems(65.),
        }
    }
}

/// Semantic spacing tokens, so surfaces that must agree share one value
/// instead of each call site hand-picking a `p_*` / `gap_*` step.
///
/// - `SCREEN_PAD` — the inset around a detail-tab body. Uniform across tabs so
///   the content's start doesn't shift when switching tabs (the pointer tab's
///   two-column grid is sized against this exact value; see its card min-width).
/// - `CARD_PAD` / `CARD_GAP` — a zone block's inner inset and its label-to-content
///   gap, so every [`PanelCard`](crate::ui::components::PanelCard) reads the same.
pub const SCREEN_PAD: DynamicSpacing = DynamicSpacing::Base20;
pub const CARD_PAD: DynamicSpacing = DynamicSpacing::Base16;
pub const CARD_GAP: DynamicSpacing = DynamicSpacing::Base12;

/// Apple HIG / WCAG minimum contrast for normal text up to 17pt.
const MIN_TEXT_CONTRAST: f32 = 4.5;

/// Responsive bounds for a device card in the Home grid. At standard scale,
/// two cards fit the 720 px minimum window after the screen inset and gap; at
/// the normal wide window, three grow to [`GALLERY_CARD_MAX_W`].
/// `GALLERY_PHOTO_H` is the fixed product-image stage above the scalable
/// identity and status rows.
pub const GALLERY_CARD_MIN_W: Rems = rems(19.375);
pub const GALLERY_CARD_MAX_W: Rems = rems(25.3125);
pub const GALLERY_PHOTO_H: f32 = 196.;

/// What a status square says. Datasheet Mono carries state with a square and
/// a word, never with red, green or amber: filled ink is done or on, filled
/// orange is live or needs you now, an outline is absent, unavailable or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusMark {
    /// Done, on, connected, granted.
    On,
    /// Live right now, or needs the user's action.
    Live,
    /// Absent, unavailable, off, unknown.
    Off,
}

/// Appearance-dependent surface + text colours for the bespoke (non
/// gpui-component) surfaces. Resolved once per render via [`palette`] and
/// passed down to the free helper builders.
///
/// Derived from the active gpui-component theme's semantic tokens (see
/// [`palette`]), so the hand-painted surfaces re-skin with whatever theme the
/// user selects in Settings → Appearance — the same `cx.theme()` the framework
/// widgets read. The bundled "Datasheet Mono" themes (`themes/openlogi.json`)
/// provide the spec values for those roles.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The light (print on paper) variant is active.
    pub light: bool,
    /// Window and page background: the sheet.
    pub page: Hsla,
    /// A card or panel surface. Under Datasheet Mono it is the sheet itself;
    /// cards are ruled, not filled.
    pub panel: Hsla,
    /// One step below the sheet: the margin (the settings sidebar).
    pub sidebar: Hsla,
    /// Small control fill, no edge at rest (a chip).
    pub control: Hsla,
    /// Hover fill for bespoke controls. Hover never fills under Datasheet
    /// Mono, so this equals [`Self::control`]; kept as a named role so a theme
    /// that does fill on hover still can.
    pub control_hover: Hsla,
    /// Muted, non-interactive fill for tracks and disabled illustrations.
    pub muted: Hsla,
    /// 1 px edges, section and table rules.
    pub border: Hsla,
    /// Hairlines between table rows, quieter than [`Self::border`].
    pub rule_soft: Hsla,
    /// Prose and headings.
    pub text_primary: Hsla,
    /// Labels and meta. In light, size, case and face carry the hierarchy.
    pub text_muted: Hsla,
    /// Frozen or inactive text.
    pub text_dim: Hsla,
    /// Bars, marks and inverted fills: white on the dark sheet, near-black on
    /// the light one.
    pub ink: Hsla,
    /// Fill of a selected, pressed or latched thing (never hover).
    pub inv_bg: Hsla,
    /// Text and glyphs on [`Self::inv_bg`].
    pub inv_fg: Hsla,
    /// Hover brackets: ink at about 0.78.
    pub bracket_ink: Hsla,
    /// Corner radius for the bespoke card / panel surfaces, derived from the
    /// active gpui-component theme radius so the hand-painted cards follow the
    /// Appearance → radius setting. Zero under Datasheet Mono.
    pub card_radius: Pixels,
    /// Corner radius for the small controls nested inside cards. The base
    /// `cx.theme().radius`, i.e. the same radius the framework's own controls
    /// use. Zero under Datasheet Mono.
    pub control_radius: Pixels,
}

impl Palette {
    /// The fill of a status square for `mark`: ink, orange, or none (the
    /// outline is drawn by the square itself).
    #[must_use]
    pub fn status_fill(&self, mark: StatusMark) -> Option<Hsla> {
        match mark {
            StatusMark::On => Some(self.ink),
            StatusMark::Live => Some(accent()),
            StatusMark::Off => None,
        }
    }
}

fn contrast_ratio(foreground: Hsla, background: Hsla) -> f32 {
    fn luminance(color: Rgba) -> f32 {
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    }

    let background = background.to_rgb();
    let foreground = background.blend(foreground.to_rgb());
    let (lighter, darker) = {
        let foreground = luminance(foreground);
        let background = luminance(background);
        if foreground > background {
            (foreground, background)
        } else {
            (background, foreground)
        }
    };
    (lighter + 0.05) / (darker + 0.05)
}

fn minimum_text_contrast(color: Hsla, background: Hsla, surface: Hsla) -> f32 {
    contrast_ratio(color, background).min(contrast_ratio(color, surface))
}

fn accessible_muted_text(muted: Hsla, foreground: Hsla, background: Hsla, surface: Hsla) -> Hsla {
    if minimum_text_contrast(muted, background, surface) >= MIN_TEXT_CONTRAST {
        return muted;
    }

    let softened = foreground.opacity(0.6);
    if minimum_text_contrast(softened, background, surface) >= MIN_TEXT_CONTRAST {
        return softened;
    }

    [foreground, Hsla::black(), Hsla::white()]
        .into_iter()
        .max_by(|a, b| {
            minimum_text_contrast(*a, background, surface)
                .total_cmp(&minimum_text_contrast(*b, background, surface))
        })
        .unwrap_or(foreground)
}

fn normalize_theme_text_contrast(theme: &mut Theme) {
    theme.muted_foreground = accessible_muted_text(
        theme.muted_foreground,
        theme.foreground,
        theme.background,
        theme.group_box,
    );
}

/// Derive the app palette from the active gpui-component theme's semantic
/// tokens, so the hand-painted surfaces (window, cards, mouse model) re-skin
/// with the selected theme exactly as the framework widgets do.
///
/// - `page` ← `background`, `panel` ← `group_box`, `sidebar` ← `sidebar`
/// - `control` / `control_hover` ← `secondary` / `secondary_hover`
/// - `muted` ← `muted`, `border` ← `border`, `rule_soft` ← `table.row.border`
/// - `text_primary` ← `foreground`, `text_muted` ← `muted_foreground`
/// - `ink` / `inv_bg` ← `foreground`, `inv_fg` ← `background`: inversion is
///   the theme's own text colour swapped with its sheet, so it is right for
///   any theme, not only the two bundled ones.
#[must_use]
pub fn palette(cx: &App) -> Palette {
    let t = cx.theme();
    let ink = t.foreground;
    Palette {
        light: !t.mode.is_dark(),
        page: t.background,
        panel: t.group_box,
        sidebar: t.sidebar,
        control: t.secondary,
        control_hover: t.secondary_hover,
        muted: t.muted,
        border: t.border,
        rule_soft: t.table_row_border,
        text_primary: t.foreground,
        text_muted: t.muted_foreground,
        text_dim: t.foreground.opacity(if t.mode.is_dark() { 0.46 } else { 0.5 }),
        ink,
        inv_bg: ink,
        inv_fg: t.background,
        bracket_ink: ink.opacity(0.78),
        card_radius: t.radius,
        control_radius: t.radius,
    }
}

/// Our brand theme (light + dark), encoding the Datasheet Mono tokens. Kept as
/// a readable, committed JSON. The upstream gpui-component themes are *not*
/// vendored into this repo — `build.rs` copies them from the pinned dependency
/// checkout into `OUT_DIR` and generates the `UPSTREAM_THEME_JSON` list included
/// just below (gpui-component doesn't ship them inside its compiled crate, so
/// they must be embedded to be selectable).
const OPENLOGI_THEME_JSON: &str = include_str!("../../themes/openlogi.json");

// Defines `static UPSTREAM_THEME_JSON: &[&str]` from build-time-embedded copies.
include!(concat!(env!("OUT_DIR"), "/builtin_themes.rs"));

/// The default brand theme names — slots [`apply_from_settings`] falls back to.
pub const OPENLOGI_LIGHT: &str = "Datasheet Mono Light";
pub const OPENLOGI_DARK: &str = "Datasheet Mono Dark";

/// Register every bundled theme into the [`ThemeRegistry`]. Call once at
/// startup, after `gpui_component::init` (which seeds the registry global). Our
/// brand theme loads first; the upstream themes follow.
pub fn register_builtin_themes(cx: &mut App) {
    let registry = ThemeRegistry::global_mut(cx);
    for json in std::iter::once(OPENLOGI_THEME_JSON).chain(UPSTREAM_THEME_JSON.iter().copied()) {
        if let Err(error) = registry.load_themes_from_str(json) {
            tracing::warn!(%error, "failed to load a bundled theme");
        }
    }
}

fn rem_size(scale: UiScale) -> Pixels {
    px(BASE_REM_SIZE * f32::from(scale.percent()) / 100.)
}

/// Apply one semantic interface scale to a window.
pub(crate) fn apply_scale(window: &mut Window, scale: UiScale) {
    window.set_rem_size(rem_size(scale));
}

/// Apply the stored interface scale to one desktop window.
///
/// Root views call this before building their elements so text and every
/// rem-based layout token change together. The Actions Ring is a separate
/// process and deliberately keeps its cursor-centred pixel geometry.
pub fn apply_ui_scale(window: &mut Window, cx: &App) {
    let scale =
        AppState::try_read(cx).map_or_else(UiScale::default, |state| state.app_settings().ui_scale);
    apply_scale(window, scale);
}

/// Resolve the user's stored appearance preference and apply it to the global
/// [`Theme`]. Reads [`AppState`] live, so it is the single entry point for first
/// paint, OS-appearance changes, and live edits on the Appearance page:
///
/// - the chosen named themes fill the light / dark slots (falling back to the
///   Datasheet Mono brand theme);
/// - `System` follows the OS appearance, `Light` / `Dark` force it;
/// - a chosen corner radius is applied last (after `Theme::change`, which would
///   otherwise reset it to the theme's own radius).
///
/// Pass the window being built (first paint / appearance observer) so its OS
/// appearance is read directly and it repaints; pass `None` from a settings
/// edit (no window in hand) — every open window is refreshed instead.
pub fn apply_from_settings(window: Option<&mut Window>, cx: &mut App) {
    let (appearance, light_name, dark_name, radius) = AppState::try_read(cx).map_or_else(
        || (Appearance::default(), None, None, None),
        |state| {
            let s = state.app_settings();
            (
                s.appearance,
                s.theme_light.clone(),
                s.theme_dark.clone(),
                s.ui_radius,
            )
        },
    );

    // Sync the native window chrome (titlebar) to the pref first, so the
    // `System` branch below reads the *real* OS appearance rather than a stale
    // forced override.
    crate::platform::os::set_app_appearance(appearance);
    // Read the OS appearance from the window in hand (a borrow-free field read)
    // rather than `cx.window_appearance()`. On Linux the latter routes through
    // the platform client's `RefCell` (`with_common`), and this is called from
    // the window-appearance observer, which gpui fires from inside its
    // xdg-desktop-portal handler while that same `RefCell` is already borrowed —
    // querying it there panics with "RefCell already borrowed". With no window
    // (a settings edit), the platform query is safe and gives every window's
    // shared appearance.
    let os_appearance = window
        .as_ref()
        .map_or_else(|| cx.window_appearance(), |w| w.appearance());

    // Pull the chosen configs out of the registry before borrowing the Theme
    // mutably (both live as globals).
    let (light, dark) = {
        let registry = ThemeRegistry::global(cx);
        let pick = |name: Option<&str>, fallback: &str| {
            name.and_then(|n| registry.themes().get(n).cloned())
                .or_else(|| registry.themes().get(fallback).cloned())
        };
        (
            pick(light_name.as_deref(), OPENLOGI_LIGHT),
            pick(dark_name.as_deref(), OPENLOGI_DARK),
        )
    };
    {
        let theme = Theme::global_mut(cx);
        if let Some(light) = light {
            theme.light_theme = light;
        }
        if let Some(dark) = dark {
            theme.dark_theme = dark;
        }
    }

    let mode = match appearance {
        Appearance::System => ThemeMode::from(os_appearance),
        Appearance::Light => ThemeMode::Light,
        Appearance::Dark => ThemeMode::Dark,
    };
    Theme::change(mode, window, cx);

    let theme = Theme::global_mut(cx);
    normalize_theme_text_contrast(theme);
    if let Some(radius) = radius {
        theme.radius = px(f32::from(radius));
        theme.radius_lg = px(f32::from(radius));
        // The framework's scrollbar and resize handles hold their own copy of
        // the radius; without this they keep the theme's own.
        Theme::sync_base(cx);
    }
    // Theme tokens are app-global and consumed by every open window.
    cx.refresh_windows();
}

/// Chaining helpers expressing the single "selected" decision — inversion —
/// instead of every pill / chip / row hand-rolling it. Blanket-implemented for
/// every [`Styled`] element, the way gpui-component extends styling.
///
/// Datasheet Mono: inversion is for state (selected, pressed, latched), never
/// hover. Hover shows brackets outside the box ([`crate::ui::dsm::bracketed`])
/// and nothing else; a thing that inverts and brackets at once says two things.
pub trait SelectableStyle: Styled + Sized {
    /// A 1 px ink edge when `selected`, the neutral rule otherwise.
    #[must_use]
    fn selected_border(self, selected: bool, pal: Palette) -> Self {
        self.border_1()
            .border_color(if selected { pal.ink } else { pal.border })
    }

    /// Inverted when `selected` — ink fill, sheet-coloured text; leaves the
    /// element untouched otherwise so the caller's resting fill shows through.
    #[must_use]
    fn selected_fill(self, selected: bool, pal: Palette) -> Self {
        if selected {
            self.bg(pal.inv_bg).text_color(pal.inv_fg)
        } else {
            self
        }
    }
}

impl<E: Styled> SelectableStyle for E {}

/// OpenType `tnum`: tabular numerals for the grotesk, so a changing value never
/// shifts the text beside it. The mono face is tabular by construction.
fn tabular_features() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]))
}

/// The app's type ramp as semantic roles, so a heading is `.text_heading()`
/// everywhere instead of each call site re-picking a `text_*` size and a
/// `font_weight`. Sizes, weights, faces and line heights live here once — the
/// Datasheet Mono ramp — and every screen re-skins by editing this trait.
///
/// Two faces: the grotesk (the system UI font) for anything read as prose, and
/// the mono for every label and number. Blanket-implemented for every
/// [`Styled`] element, the same way [`SelectableStyle`] extends styling. Colour
/// stays a separate axis (the caller still picks `pal.text_primary` /
/// `text_muted`); this trait only fixes face, size, weight, and leading.
pub trait Typography: Styled + Sized {
    /// Sheet title: grotesk semibold 28 / 32. The one place the largest step
    /// is used (empty states, connection notices, the settings sheet title).
    #[must_use]
    fn text_title(self) -> Self {
        self.text_size(rems(1.75))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(rems(2.))
            .font_features(tabular_features())
    }

    /// Screen heading: grotesk semibold 20 / 24 — the Home title, a device
    /// name, a window's primary heading.
    #[must_use]
    fn text_heading(self) -> Self {
        self.text_size(rems(1.25))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(rems(1.5))
            .font_features(tabular_features())
    }

    /// Item name: grotesk semibold 15 / 20 — a device name on a card, a
    /// heading one rung under a screen heading.
    #[must_use]
    fn text_subheading(self) -> Self {
        self.text_size(rems(0.9375))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(rems(1.25))
            .font_features(tabular_features())
    }

    /// Row label and lede: grotesk 14 / 20. A row label adds
    /// `FontWeight::MEDIUM`.
    #[must_use]
    fn text_body(self) -> Self {
        self.text_size(rems(0.875))
            .line_height(rems(1.25))
            .font_features(tabular_features())
    }

    /// Help text under a row label, and body copy: grotesk 13 / 18. Pair with
    /// `pal.text_muted`.
    #[must_use]
    fn text_caption(self) -> Self {
        self.text_size(rems(0.8125))
            .line_height(rems(1.125))
            .font_features(tabular_features())
    }

    /// Placard, zone label, table header, meta, counts: mono medium 10.5,
    /// uppercase. The caller uppercases the text (there is no text-transform
    /// in GPUI; [`crate::ui::dsm::mono_label`] does it for a label).
    #[must_use]
    fn text_placard(self) -> Self {
        self.font_family(MONO)
            .text_size(px(10.5))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(14.))
    }

    /// A readout (a timer, a value): mono semibold 14 / 18, in a box reserved
    /// for the widest value so it changes in place.
    #[must_use]
    fn text_readout(self) -> Self {
        self.font_family(MONO)
            .text_size(px(14.))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(px(18.))
    }

    /// A small mono value beside prose (a battery percentage, a count): mono
    /// medium 12 / 16.
    #[must_use]
    fn text_mono(self) -> Self {
        self.font_family(MONO)
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(16.))
    }
}

impl<E: Styled> Typography for E {}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn bundled_theme_picker_keeps_upstream_and_openlogi_themes(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            register_builtin_themes(cx);
            let themes = ThemeRegistry::global(cx).themes();
            for name in [
                OPENLOGI_LIGHT,
                OPENLOGI_DARK,
                "Catppuccin Latte",
                "Catppuccin Mocha",
            ] {
                assert!(themes.contains_key(name), "missing bundled theme: {name}");
            }
        });
    }

    /// The brand themes are the Datasheet Mono spec: square, flat, mono-labelled.
    #[gpui::test]
    fn datasheet_mono_themes_are_square_and_flat(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            register_builtin_themes(cx);
            let themes = ThemeRegistry::global(cx).themes();
            for name in [OPENLOGI_LIGHT, OPENLOGI_DARK] {
                let theme = themes.get(name).expect("bundled");
                assert_eq!(theme.radius, Some(0), "{name} radius");
                assert_eq!(theme.radius_lg, Some(0), "{name} radius.lg");
                assert_eq!(theme.shadow, Some(false), "{name} shadow");
                assert_eq!(
                    theme.mono_font_family.as_deref(),
                    Some(MONO),
                    "{name} mono face"
                );
            }
        });
    }

    #[test]
    fn content_width_scale_preserves_the_standard_layout() {
        assert_eq!(
            [
                ContentWidth::Narrow,
                ContentWidth::Small,
                ContentWidth::Medium,
                ContentWidth::Large,
                ContentWidth::ExtraLarge,
                ContentWidth::DoubleExtraLarge,
            ]
            .map(|width| width.rems().to_pixels(px(BASE_REM_SIZE))),
            [px(440.), px(560.), px(680.), px(920.), px(980.), px(1040.),]
        );
    }

    #[test]
    fn ui_scale_presets_map_to_expected_rem_sizes() {
        assert_eq!(
            UiScale::ALL.map(rem_size),
            [px(14.4), px(16.), px(17.6), px(20.)]
        );
    }

    #[test]
    fn openlogi_theme_text_pairs_meet_normal_text_contrast() {
        let Ok(theme_set) = serde_json::from_str::<serde_json::Value>(OPENLOGI_THEME_JSON) else {
            panic!("OpenLogi theme JSON should parse");
        };
        let Some(themes) = theme_set["themes"].as_array() else {
            panic!("OpenLogi theme JSON should contain themes");
        };

        for theme in themes {
            let name = theme["name"].as_str().unwrap_or("unnamed theme");
            let colors = &theme["colors"];
            for (foreground, background) in [
                ("primary.foreground", "primary.background"),
                ("danger.foreground", "danger.background"),
                ("info.foreground", "info.background"),
                ("success.foreground", "success.background"),
                ("warning.foreground", "warning.background"),
                ("foreground", "background"),
                ("sidebar.accent.foreground", "sidebar.accent.background"),
            ] {
                let foreground = theme_color(colors, foreground);
                let background = theme_color(colors, background);
                assert!(
                    contrast_ratio(foreground, background) >= MIN_TEXT_CONTRAST,
                    "{name}: {foreground:?} on {background:?} is below {MIN_TEXT_CONTRAST}:1"
                );
            }
        }
    }

    #[test]
    fn muted_text_is_adjusted_for_page_and_content_surfaces() {
        let background: Hsla = rgb(0xff_ffff).into();
        let surface: Hsla = rgb(0xf5_f5f5).into();
        let muted: Hsla = rgb(0x73_7373).into();
        let foreground: Hsla = rgb(0x0a_0a0a).into();

        let adjusted = accessible_muted_text(muted, foreground, background, surface);

        assert!(contrast_ratio(adjusted, background) >= MIN_TEXT_CONTRAST);
        assert!(contrast_ratio(adjusted, surface) >= MIN_TEXT_CONTRAST);
        assert_ne!(
            adjusted, foreground,
            "muted hierarchy should remain visible"
        );
    }

    #[test]
    fn compliant_muted_text_is_preserved() {
        let background: Hsla = rgb(0xf4_f4f6).into();
        let surface: Hsla = rgb(0xff_ffff).into();
        let muted: Hsla = rgb(0x6b_6b73).into();
        let foreground: Hsla = rgb(0x1a_1a1d).into();

        assert_eq!(
            accessible_muted_text(muted, foreground, background, surface),
            muted
        );
    }

    fn theme_color(colors: &serde_json::Value, key: &str) -> Hsla {
        let Some(value) = colors[key].as_str() else {
            panic!("{key} should be a color string");
        };
        let Ok(color) = Rgba::try_from(value) else {
            panic!("{key} should be a hex color");
        };
        color.into()
    }

    /// Inversion swaps the theme's own ink and sheet, so a selected thing is
    /// legible under every bundled theme, not only the brand pair.
    #[gpui::test]
    fn inversion_is_the_theme_ink_on_its_sheet(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            register_builtin_themes(cx);
            for (name, mode) in [
                (OPENLOGI_LIGHT, ThemeMode::Light),
                (OPENLOGI_DARK, ThemeMode::Dark),
                ("Catppuccin Mocha", ThemeMode::Dark),
            ] {
                let config = ThemeRegistry::global(cx).themes().get(name).cloned().unwrap();
                {
                    let theme = Theme::global_mut(cx);
                    if mode.is_dark() {
                        theme.dark_theme = config;
                    } else {
                        theme.light_theme = config;
                    }
                }
                Theme::change(mode, None, cx);
                let pal = palette(cx);
                assert_eq!(pal.inv_bg, pal.text_primary, "{name}");
                assert_eq!(pal.inv_fg, pal.page, "{name}");
                assert!(
                    contrast_ratio(pal.inv_fg, pal.inv_bg) >= MIN_TEXT_CONTRAST,
                    "{name}: inverted text must stay legible"
                );
            }
        });
    }
}
