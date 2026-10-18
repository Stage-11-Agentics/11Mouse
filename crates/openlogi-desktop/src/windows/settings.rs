//! The Settings window — a standalone OS window (⌘, / menu bar / the right
//! panel's Configuration card) exposing the app-wide preferences in
//! [`openlogi_core::config::AppSettings`].
//!
//! Drawn as a Datasheet Mono sheet set: a margin column of numbered pages
//! (`01 GENERAL` …) with a ruled stamp of build, agent and device count at its
//! foot, and the selected page as a sheet — a title block, then lettered
//! zones of ruled rows ([`sheet::Sheet`]). The shell is our own rather than
//! gpui-component's `Settings` widget, whose sidebar fills on hover and rounds
//! its active row.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use gpui_base::Button as BaseButton;
use gpui_component::{
    h_flex,
    input::{InputEvent, InputState},
    scroll::ScrollableElement as _,
    select::{SelectEvent, SelectState},
    v_flex,
};
use gpui_updater::Updater;
use openlogi_core::config::{
    AssetSourcePreference, ThumbwheelSensitivity, VerticalScrollSensitivity,
};

use crate::app::menu::{CloseWindow, Minimize, Zoom};
use crate::services::assets::sync::AssetCommand;
use crate::state::{AgentLink, AppState, StateEvent};
use crate::ui::commit_slider::{CommitSlider, SliderRange};
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, StatusMark, Typography as _};
use crate::windows::{self, AuxWindow};

mod about;
mod appearance;
mod assets;
// Event-tap enumeration is a macOS (`CGEventTap`) concept; the Diagnostics page
// that surfaces it is macOS-only.
#[cfg(target_os = "macos")]
mod diagnostics;
mod general;
mod language;
// Windows needs no privacy grants — the WH_MOUSE_LL hook and raw HID access
// work without one — so there the page would render empty; it exists only
// where it has content (see [`SettingsPage::ALL`]).
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod permissions;
mod sheet;
mod updates;

/// Width of the margin column that lists the pages.
const MARGIN_W: f32 = 210.;
/// Height of one page row in the margin.
const MARGIN_ROW_H: f32 = 32.;
/// Inset of a resting page row from the margin edges, so its hover brackets
/// fit outside it. The active row ignores it and inverts edge to edge.
const MARGIN_ROW_INSET: f32 = 8.;
/// Left inset of a page row's text from the margin edge (inset + padding).
const MARGIN_TEXT_X: f32 = 20.;
/// Side padding of the sheet, and the widest its content runs.
const SHEET_PAD_X: f32 = 40.;
const SHEET_MAX_W: f32 = 880.;
/// Vertical rhythm between the title block and the zones.
const SHEET_GAP: f32 = 32.;

/// A page of the Settings window. Menu items and deeplinks open the window at
/// one (About / Updates); [`SettingsPage::ALL`] is the margin's order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPage {
    #[default]
    General,
    Updates,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    Permissions,
    Appearance,
    Assets,
    About,
    #[cfg(target_os = "macos")]
    Diagnostics,
}

impl SettingsPage {
    /// Every page this platform shows, in margin order. A page's position
    /// here (from 1) is its sheet number: `03 / SETTINGS`.
    #[cfg(target_os = "macos")]
    const ALL: &'static [Self] = &[
        Self::General,
        Self::Updates,
        Self::Permissions,
        Self::Appearance,
        Self::Assets,
        Self::About,
        Self::Diagnostics,
    ];
    #[cfg(target_os = "linux")]
    const ALL: &'static [Self] = &[
        Self::General,
        Self::Updates,
        Self::Permissions,
        Self::Appearance,
        Self::Assets,
        Self::About,
    ];
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    const ALL: &'static [Self] = &[
        Self::General,
        Self::Updates,
        Self::Appearance,
        Self::Assets,
        Self::About,
    ];

    /// The page's sheet number, counted from 1 in margin order.
    fn number(self) -> usize {
        Self::ALL
            .iter()
            .position(|page| *page == self)
            .map_or(1, |index| index + 1)
    }

    /// The page's name in a preview spec (`settings:<slug>`) and its debug
    /// selector.
    fn slug(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Updates => "updates",
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            Self::Permissions => "permissions",
            Self::Appearance => "appearance",
            Self::Assets => "assets",
            Self::About => "about",
            #[cfg(target_os = "macos")]
            Self::Diagnostics => "diagnostics",
        }
    }

    /// The page title: the sheet's title and, uppercased, its margin entry.
    fn title(self) -> SharedString {
        match self {
            Self::General => tr!("app.general"),
            Self::Updates => tr!("updates.updates"),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            Self::Permissions => tr!("permissions.permissions"),
            Self::Appearance => tr!("appearance.appearance"),
            Self::Assets => tr!("assets.assets"),
            Self::About => tr!("about.about"),
            #[cfg(target_os = "macos")]
            Self::Diagnostics => tr!("diagnostics.diagnostics"),
        }
    }
}

/// The page a preview spec asks for: `settings:<general|updates|permissions|
/// appearance|assets|about|diagnostics>`. Anything else — another screen's
/// spec, a page this platform does not have, a typo — is `None`.
pub(crate) fn preview_page(spec: &str) -> Option<SettingsPage> {
    let slug = spec.strip_prefix("settings:")?;
    SettingsPage::ALL
        .iter()
        .copied()
        .find(|page| page.slug() == slug)
}

/// Appearance-page theme-grid filter. View-local (not persisted) UI state.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum ThemeFilter {
    #[default]
    All,
    Light,
    Dark,
}

/// Standalone Settings window root view.
pub struct SettingsView {
    focus_handle: FocusHandle,
    appearance_obs: Option<Subscription>,
    /// Refreshes host-owned snapshots when Settings becomes active again.
    _activation_obs: Subscription,
    _state_obs: Subscription,
    /// Refreshes installation metadata when the startup probe completes.
    _installation_obs: Subscription,
    /// The page on the sheet. Set from the opening request, then by the
    /// margin; re-opening an already-open window only focuses it.
    page: SettingsPage,
    /// Which themes the Appearance grid shows (All / Light / Dark).
    theme_filter: ThemeFilter,
    /// Free-text filter for the Appearance theme grid (search 50+ themes by name).
    theme_search: Entity<InputState>,
    language_select: Entity<SelectState<Vec<language::LanguageOption>>>,
    asset_source_select: Entity<SelectState<Vec<assets::AssetSourceOption>>>,
    thumbwheel_sensitivity: CommitSlider<ThumbwheelSensitivity>,
    vertical_scroll_sensitivity: CommitSlider<VerticalScrollSensitivity>,
    /// Shared app-wide updater, surfaced on the Updates page. A launch-time
    /// check result is already visible when the window opens.
    updater: Entity<Updater>,
    #[expect(
        dead_code,
        reason = "held to re-render the Updates page on status change"
    )]
    updater_obs: Subscription,
    /// Whether this build can install updates at all, read once from the
    /// build ([`crate::platform::updater::is_fork_build`]); the Updates page
    /// words itself by it.
    update_build: updates::UpdateBuild,
    /// `true` for ~2s after a diagnostics copy, so the About button can flip its
    /// label to a confirmation.
    copied: bool,
    /// Bumped on each copy so a stale reset timer can't clear a newer confirmation.
    copied_gen: u64,
    /// Asset-cache size blurb, computed once when the window opens rather than
    /// re-walking the cache on every render. A snapshot — reopen to refresh
    /// after a Clear.
    asset_cache_desc: SharedString,
    /// Snapshot of the agent service's registration status, taken when the
    /// window opens, regains focus, and after every settings change (the status
    /// read is an XPC round-trip, so it must not run per frame). Drives the
    /// General page's "switched off in System Settings" notice while keeping
    /// the render path on this intentional cache.
    registration_status: crate::platform::registration::ServiceStatus,
    /// Drives the debug live event monitor: polls the agent on a timer while the
    /// Settings window is open. Dropping it with the view stops polling, which
    /// lets the agent's idle janitor turn monitoring back off.
    #[cfg(all(target_os = "macos", debug_assertions))]
    _monitor_task: gpui::Task<()>,
}

impl SettingsView {
    fn new(page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        // Reuse the app-wide shared updater installed at launch, so a launch-time
        // check result is already visible. Fall back to a fresh one if it somehow
        // wasn't installed.
        let updater = crate::platform::updater::shared(cx)
            .unwrap_or_else(|| crate::platform::updater::new_entity(cx));
        let updater_obs = cx.observe(&updater, |_, _, cx| cx.notify());
        let installation_obs =
            cx.observe_global::<crate::platform::installation::Installation>(|_, cx| cx.notify());
        let state_obs = cx.subscribe(&AppState::global(cx), |this, _, event: &StateEvent, cx| {
            if matches!(event, StateEvent::LanguageChanged) {
                // The cache-size line is localized text cached in view state
                // (it interpolates an IO-derived size); rebuild it in the new
                // locale.
                this.asset_cache_desc = assets::cache_size_description();
            }
            if matches!(
                event,
                StateEvent::AgentChanged
                    | StateEvent::DiagnosticsChanged
                    | StateEvent::InventoryChanged
                    | StateEvent::CameraPermissionChanged
                    | StateEvent::SettingsChanged
                    | StateEvent::LanguageChanged
            ) {
                // A settings change may have run the opportunistic
                // registration ensure, so re-read the status snapshot.
                if matches!(event, StateEvent::SettingsChanged) {
                    this.refresh_registration_status(cx);
                }
                cx.notify();
            }
        });
        let activation_obs = Self::observe_registration_status(window, cx);

        let theme_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("appearance.filter_themes")));
        cx.subscribe(&theme_search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        let current = AppState::try_read(cx).and_then(|s| s.app_settings().language.clone());
        let options = language::language_options();
        let selected = language::selected_language_index(current.as_deref(), &options);
        let language_select = cx.new(|cx| SelectState::new(options, Some(selected), window, cx));
        cx.subscribe_in(&language_select, window, Self::on_language_select)
            .detach();

        let current_source = AppState::try_read(cx).map_or(AssetSourcePreference::Automatic, |s| {
            s.app_settings().asset_source
        });
        let source_options = assets::asset_source_options();
        let selected_source = assets::selected_source_index(current_source, &source_options);
        let asset_source_select =
            cx.new(|cx| SelectState::new(source_options, Some(selected_source), window, cx));
        cx.subscribe_in(&asset_source_select, window, Self::on_asset_source_select)
            .detach();

        let thumbwheel_sensitivity = Self::thumbwheel_sensitivity_slider(cx);
        let vertical_scroll_sensitivity = Self::vertical_scroll_sensitivity_slider(cx);

        // Poll the agent's live event monitor while this window is open. The task
        // is held in the view, so closing Settings drops it, polling stops, and
        // the agent disables monitoring on its own.
        #[cfg(all(target_os = "macos", debug_assertions))]
        let monitor_task = cx.spawn(async move |_view, cx| {
            loop {
                // Refresh the event-tap snapshot the Diagnostics page reads, so
                // its per-frame render works off this cache instead of issuing
                // CGGetEventTapList syscalls on every repaint.
                let taps = openlogi_hook::Hook::list_event_taps();
                let sender = cx.update(|cx| AppState::global(cx).read(cx).ipc_sender());
                let (tx, rx) = tokio::sync::oneshot::channel();
                let events = if sender
                    .send(crate::services::ipc::PollEventMonitor { reply: tx }.into())
                    .is_ok()
                {
                    rx.await.unwrap_or_default()
                } else {
                    Vec::new()
                };
                cx.update(|cx| {
                    AppState::apply(cx, |state| state.record_monitor_poll(taps, events));
                });
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(300))
                    .await;
            }
        });

        Self {
            focus_handle,
            appearance_obs: None,
            _activation_obs: activation_obs,
            _state_obs: state_obs,
            _installation_obs: installation_obs,
            page,
            theme_filter: ThemeFilter::All,
            theme_search,
            language_select,
            asset_source_select,
            thumbwheel_sensitivity,
            vertical_scroll_sensitivity,
            updater,
            updater_obs,
            update_build: updates::UpdateBuild::current(),
            copied: false,
            copied_gen: 0,
            asset_cache_desc: assets::cache_size_description(),
            registration_status: crate::platform::registration::status(),
            #[cfg(all(target_os = "macos", debug_assertions))]
            _monitor_task: monitor_task,
        }
    }

    fn refresh_registration_status(&mut self, cx: &mut Context<Self>) {
        let status = crate::platform::registration::status();
        if self.registration_status != status {
            self.registration_status = status;
            cx.notify();
        }
    }

    fn observe_registration_status(window: &mut Window, cx: &mut Context<Self>) -> Subscription {
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.refresh_registration_status(cx);
            }
        })
    }

    /// Put `page` on the sheet.
    fn select_page(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        if self.page != page {
            self.page = page;
            cx.notify();
        }
    }

    /// The thumb-wheel sensitivity slider. The label tracks the live slider
    /// value while it is dragged; persistence happens once on release.
    fn thumbwheel_sensitivity_slider(
        cx: &mut Context<Self>,
    ) -> CommitSlider<ThumbwheelSensitivity> {
        let current = AppState::try_read(cx).map_or(ThumbwheelSensitivity::DEFAULT, |state| {
            state.app_settings().thumbwheel_sensitivity
        });
        CommitSlider::new(
            SliderRange::new(ThumbwheelSensitivity::MIN, ThumbwheelSensitivity::MAX),
            current,
            cx,
            |_, sensitivity, cx| {
                AppState::apply(cx, |state| state.commit_thumbwheel_sensitivity(sensitivity));
            },
        )
    }

    /// The vertical scroll sensitivity slider, committed once it is released.
    fn vertical_scroll_sensitivity_slider(
        cx: &mut Context<Self>,
    ) -> CommitSlider<VerticalScrollSensitivity> {
        let current = AppState::try_read(cx).map_or(VerticalScrollSensitivity::DEFAULT, |state| {
            state.app_settings().vertical_scroll_sensitivity
        });
        CommitSlider::new(
            SliderRange::new(
                VerticalScrollSensitivity::MIN,
                VerticalScrollSensitivity::MAX,
            ),
            current,
            cx,
            |_, sensitivity, cx| {
                AppState::apply(cx, |state| {
                    state.commit_vertical_scroll_sensitivity(sensitivity)
                });
            },
        )
    }

    fn on_language_select(
        &mut self,
        _: &Entity<SelectState<Vec<language::LanguageOption>>>,
        event: &SelectEvent<Vec<language::LanguageOption>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(_) = event;
        let language = self
            .language_select
            .read(cx)
            .selected_value()
            .copied()
            .filter(|code| !code.is_empty())
            .map(ToOwned::to_owned);

        AppState::apply(cx, |state| state.commit_language(language));
    }

    fn on_asset_source_select(
        &mut self,
        _: &Entity<SelectState<Vec<assets::AssetSourceOption>>>,
        event: &SelectEvent<Vec<assets::AssetSourceOption>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let SelectEvent::Confirm(_) = event;
        let source = self
            .asset_source_select
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default();
        let refresh = AppState::try_read(cx).is_some_and(|state| {
            state.app_settings().asset_source != source && state.app_settings().auto_download_assets
        });

        AppState::apply(cx, |state| state.commit_asset_source(source));
        if refresh {
            assets::send_asset_command(cx, AssetCommand::Refresh);
        }
    }

    /// The selected page's sheet: its lede and zones.
    fn page_sheet(&self, view: &Entity<Self>, cx: &mut App) -> sheet::Sheet {
        match self.page {
            SettingsPage::General => general::sheet(
                general::SensitivitySliders {
                    vertical_scroll: self.vertical_scroll_sensitivity.slider().clone(),
                    thumbwheel: self.thumbwheel_sensitivity.slider().clone(),
                },
                self.registration_status,
                cx,
            ),
            SettingsPage::Updates => updates::sheet(&self.updater, self.update_build, cx),
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            SettingsPage::Permissions => {
                // Only surface the Camera permission when a webcam is
                // actually present, so people without a Logitech camera are
                // never asked for camera access.
                let has_camera = AppState::try_read(cx).is_some_and(AppState::has_camera);
                permissions::sheet(has_camera, cx)
            }
            SettingsPage::Appearance => appearance::sheet(
                view,
                self.theme_filter,
                &self.theme_search,
                &self.language_select,
                cx,
            ),
            SettingsPage::Assets => assets::sheet(
                view,
                &self.asset_source_select,
                self.asset_cache_desc.clone(),
                cx,
            ),
            SettingsPage::About => about::sheet(view, self.copied, cx),
            #[cfg(target_os = "macos")]
            SettingsPage::Diagnostics => diagnostics::sheet(cx),
        }
    }
}

impl AuxWindow for SettingsView {
    fn set_appearance_obs(&mut self, sub: Subscription) {
        self.appearance_obs = Some(sub);
    }
}

/// Open the Settings window on its default (General) page, or focus it if it's
/// already open.
pub fn open(cx: &mut App) {
    open_at(SettingsPage::General, cx);
}

/// The window's native title — one definition for open and the live-language
/// retitle ([`windows::retitle_open`]), so the two cannot drift.
pub(crate) fn window_title() -> SharedString {
    tr!("app.settings")
}

/// Open the Settings window on a specific page, or focus it if it's already
/// open. The page only steers a *fresh* open — an already-open window is just
/// focused on whatever page it last showed.
pub fn open_at(page: SettingsPage, cx: &mut App) {
    windows::open_or_focus(
        |reg| &mut reg.settings,
        window_title(),
        // Wide enough that the pages' custom rows keep slack under fonts wider
        // than the macOS system font (Segoe UI tipped the old 840 into
        // clipping the hero rows' trailing buttons on Windows).
        Size::new(px(920.), px(640.)),
        move |window, cx| SettingsView::new(page, window, cx),
        cx,
    );
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply_ui_scale(window, cx);
        crate::ui::components::localize_placeholder(
            &self.theme_search,
            tr!("appearance.filter_themes"),
            window,
            cx,
        );
        // A failed write restores AppState's persisted configuration. Re-seat
        // these independently owned sliders so neither can keep presenting the
        // rejected value after that rollback.
        if let Some(settings) = AppState::try_read(cx).map(AppState::app_settings) {
            let (vertical_scroll, thumbwheel) = (
                settings.vertical_scroll_sensitivity,
                settings.thumbwheel_sensitivity,
            );
            self.vertical_scroll_sensitivity
                .sync(vertical_scroll, window, cx);
            self.thumbwheel_sensitivity.sync(thumbwheel, window, cx);
        }
        let pal = theme::palette(cx);
        let view = cx.entity();
        let page = self.page;
        let sheet = self.page_sheet(&view, cx);

        v_flex()
            .size_full()
            .bg(pal.page)
            .text_color(pal.text_primary)
            .track_focus(&self.focus_handle)
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &Zoom, window, _| window.zoom_window())
            // Linux only: a client-side titlebar at the top of the window.
            // macOS / Windows keep their native titlebar.
            .when(cfg!(target_os = "linux"), |this| {
                this.child(windows::aux_title_bar(tr!("app.settings"), cx))
            })
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_stretch()
                    .child(margin(page, &view, pal, cx))
                    .child(sheet_column(page, sheet, pal)),
            )
    }
}

/// The margin column: one numbered row per page, the active one inverted edge
/// to edge, and the ruled stamp at the foot.
fn margin(active: SettingsPage, view: &Entity<SettingsView>, pal: Palette, cx: &App) -> AnyElement {
    v_flex()
        .flex_none()
        .w(px(MARGIN_W))
        .h_full()
        .bg(pal.sidebar)
        .border_r_1()
        .border_color(pal.border)
        .justify_between()
        .child(
            v_flex()
                .w_full()
                .pt(px(20.))
                .gap(px(2.))
                .child(
                    div()
                        .px(px(MARGIN_TEXT_X))
                        .pb(px(10.))
                        .child(dsm::mono_label(tr!("app.settings"), pal)),
                )
                .children(
                    SettingsPage::ALL
                        .iter()
                        .map(|page| margin_row(*page, *page == active, view, pal)),
                ),
        )
        .child(stamp(pal, cx))
        .into_any_element()
}

/// One page row in the margin: the sheet number and the page name in mono
/// uppercase. The active row inverts edge to edge; the others sit inset so
/// their hover brackets fit inside the margin.
fn margin_row(
    page: SettingsPage,
    active: bool,
    view: &Entity<SettingsView>,
    pal: Palette,
) -> AnyElement {
    let title = page.title();
    let (number_ink, label_ink, focus_edge) = if active {
        (pal.inv_fg, pal.inv_fg, pal.inv_fg)
    } else {
        (pal.text_muted, pal.text_primary, pal.ink)
    };
    let view = view.clone();
    let row = BaseButton::new(("settings-page", page.number()))
        .role(Role::Tab)
        .selected(active)
        .aria_selected(active)
        .accessibility_label(title.clone())
        .debug_selector(move || format!("settings-page-{}", page.slug()))
        .w_full()
        .h(px(MARGIN_ROW_H))
        .justify_start()
        .gap(px(10.))
        .px(px(MARGIN_TEXT_X - MARGIN_ROW_INSET))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .focus_visible(move |style| style.border_color(focus_edge))
        .child(
            div()
                .text_placard()
                .text_color(number_ink)
                .child(format!("{:02}", page.number())),
        )
        .child(
            div()
                .text_mono()
                .text_color(label_ink)
                .whitespace_nowrap()
                .child(title.to_uppercase()),
        )
        .on_click(move |_, _, cx| view.update(cx, |this, cx| this.select_page(page, cx)));
    if active {
        div()
            .w_full()
            .bg(pal.inv_bg)
            .px(px(MARGIN_ROW_INSET))
            .child(row)
            .into_any_element()
    } else {
        div()
            .w_full()
            .px(px(MARGIN_ROW_INSET))
            .child(dsm::bracketed(format!("settings-page:{}", page.slug()), pal, row).w_full())
            .into_any_element()
    }
}

/// The margin's foot: a small ruled table stamping the build, the agent link
/// and the device count, like a drawing's title box.
fn stamp(pal: Palette, cx: &App) -> AnyElement {
    let (agent_mark, agent_word, devices) = AppState::try_read(cx).map_or_else(
        || (StatusMark::Off, tr!("app.agent_connecting"), 0),
        |state| {
            let (mark, word) = agent_status(state.agent_link());
            (mark, word, state.devices().len())
        },
    );
    let line = |key: SharedString, value: AnyElement| {
        h_flex()
            .w_full()
            .h(px(28.))
            .px(px(MARGIN_TEXT_X))
            .items_center()
            .justify_between()
            .gap_2()
            .child(dsm::mono_label(key, pal))
            .child(value)
    };
    v_flex()
        .w_full()
        .flex_none()
        .border_t_1()
        .border_color(pal.border)
        .debug_selector(|| "settings-stamp".into())
        .child(line(
            tr!("app.stamp_build"),
            dsm::mono_value(env!("CARGO_PKG_VERSION"), pal).into_any_element(),
        ))
        .child(dsm::rule_soft(pal))
        .child(line(
            tr!("app.stamp_agent"),
            dsm::status(agent_mark, agent_word, pal).into_any_element(),
        ))
        .child(dsm::rule_soft(pal))
        .child(line(
            tr!("app.stamp_devices"),
            dsm::mono_value(devices.to_string(), pal).into_any_element(),
        ))
        .into_any_element()
}

/// The stamp's word for the agent link. Unreachable is an outline: nothing is
/// live, and the main window already explains it. An outdated GUI is the one
/// state here that needs the user (a relaunch), so it is orange.
fn agent_status(link: &AgentLink) -> (StatusMark, SharedString) {
    match link {
        AgentLink::Ready(_) => (StatusMark::On, tr!("app.agent_connected")),
        AgentLink::Connecting => (StatusMark::Off, tr!("app.agent_connecting")),
        AgentLink::Unreachable => (StatusMark::Off, tr!("app.agent_unreachable")),
        AgentLink::OutdatedGui => (StatusMark::Live, tr!("app.agent_outdated")),
    }
}

/// The sheet column: the page's title block and zones in a scroller with the
/// window's side padding and a capped content width. Each page keeps its own
/// scroll position.
fn sheet_column(page: SettingsPage, sheet: sheet::Sheet, pal: Palette) -> AnyElement {
    let sheet::Sheet { lede, zones } = sheet;
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .debug_selector(move || format!("settings-sheet-{}", page.slug()))
        .overflow_y_scrollbar()
        .id(("settings-sheet", page.number()))
        .child(
            v_flex()
                .w_full()
                .max_w(px(SHEET_MAX_W + 2. * SHEET_PAD_X))
                .px(px(SHEET_PAD_X))
                .pt(px(SHEET_GAP))
                .pb(px(SHEET_GAP + 16.))
                .gap(px(SHEET_GAP))
                .child(dsm::title_block(
                    format!("{:02} / {}", page.number(), tr!("app.settings")),
                    page.title(),
                    Some(lede),
                    pal,
                ))
                .children(zones),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};
    use openlogi_core::config::Config;

    use super::*;
    use crate::services::{assets::AssetResolver, i18n::LOCALE_LOCK};
    use crate::state::Sources;
    use crate::windows::WindowRegistry;

    #[test]
    fn preview_specs_name_a_page_or_nothing() {
        assert_eq!(preview_page("settings:about"), Some(SettingsPage::About));
        assert_eq!(
            preview_page("settings:updates"),
            Some(SettingsPage::Updates)
        );
        assert_eq!(
            preview_page("settings:general"),
            Some(SettingsPage::General)
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            preview_page("settings:diagnostics"),
            Some(SettingsPage::Diagnostics)
        );
        for spec in [
            "settings:",
            "settings:About",
            "about",
            "device:0:buttons",
            "",
        ] {
            assert_eq!(preview_page(spec), None, "{spec:?}");
        }
    }

    #[test]
    fn every_page_has_a_unique_number_and_slug() {
        for (index, page) in SettingsPage::ALL.iter().enumerate() {
            assert_eq!(page.number(), index + 1);
            assert_eq!(
                preview_page(&format!("settings:{}", page.slug())),
                Some(*page)
            );
        }
    }

    /// `debug_bounds` wants a `'static` selector; leaking a few test strings
    /// is the simplest way to name one per page.
    fn selector(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    fn open_settings(page: SettingsPage, cx: &mut TestAppContext) -> VisualTestContext {
        cx.update(|cx| {
            gpui_component::init(cx);
            theme::register_builtin_themes(cx);
            let (commands, _) = tokio::sync::mpsc::unbounded_channel();
            let state = cx.new(|_| {
                AppState::new(Sources::in_memory(
                    Config::ephemeral(),
                    &AssetResolver::new(),
                    commands,
                ))
            });
            AppState::set_global(state, cx);
            cx.set_global(crate::platform::installation::Installation::Detecting);
        });
        let handle = cx.update(|cx| {
            open_at(page, cx);
            cx.global::<WindowRegistry>().settings.unwrap()
        });
        let mut visual = VisualTestContext::from_window(handle.into(), cx);
        visual.simulate_resize(gpui::size(px(920.), px(640.)));
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual
    }

    /// The margin lists every page, opens on the requested one, and a click
    /// on another row puts that page on the sheet.
    #[gpui::test]
    fn margin_rows_switch_the_sheet(cx: &mut TestAppContext) {
        let _locale = LOCALE_LOCK.lock().unwrap();
        rust_i18n::set_locale("en");
        let mut visual = open_settings(SettingsPage::About, cx);

        assert!(visual.debug_bounds("settings-sheet-about").is_some());
        let mut previous_bottom = None;
        for page in SettingsPage::ALL {
            let row = visual
                .debug_bounds(selector(format!("settings-page-{}", page.slug())))
                .unwrap_or_else(|| panic!("missing margin row for {page:?}"));
            assert!(
                row.right() <= px(MARGIN_W),
                "{page:?} row stays in the margin"
            );
            assert_eq!(row.size.height, px(MARGIN_ROW_H));
            if let Some(bottom) = previous_bottom {
                assert!(row.top() >= bottom, "{page:?} row follows the previous one");
            }
            previous_bottom = Some(row.bottom());
        }
        let stamp = visual.debug_bounds("settings-stamp").unwrap();
        assert!(stamp.top() >= previous_bottom.unwrap());
        assert!(stamp.bottom() <= px(640.));

        let updates = visual.debug_bounds("settings-page-updates").unwrap();
        visual.simulate_click(updates.center(), Modifiers::default());
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert!(visual.debug_bounds("settings-sheet-updates").is_some());
        assert!(visual.debug_bounds("settings-sheet-about").is_none());
    }

    /// Datasheet Mono draws no radius anywhere on a sheet, framework controls
    /// included, and at rest — nothing checking, nothing failed, nothing
    /// pressed — no orange either: the accent marks only what is live.
    #[gpui::test]
    fn every_page_is_square_and_orange_only_when_live(cx: &mut TestAppContext) {
        let _locale = LOCALE_LOCK.lock().unwrap();
        rust_i18n::set_locale("en");
        let mut visual = open_settings(SettingsPage::General, cx);
        for page in SettingsPage::ALL {
            let row = visual
                .debug_bounds(selector(format!("settings-page-{}", page.slug())))
                .unwrap();
            visual.simulate_click(row.center(), Modifiers::default());
            visual.update(|window, cx| window.draw(cx).clear(cx));
            assert!(
                visual
                    .debug_bounds(selector(format!("settings-sheet-{}", page.slug())))
                    .is_some(),
                "{page:?} is on the sheet"
            );
            visual.update(|window, _| {
                let quads = window.painted_quads();
                let rounded: Vec<_> = quads
                    .iter()
                    .filter(|quad| quad.corner_radii != gpui::Corners::default())
                    .map(|quad| quad.bounds)
                    .collect();
                assert!(
                    rounded.is_empty(),
                    "{page:?} paints rounded quads: {rounded:?}"
                );
                // Permissions reads the host's real TCC grants, which may
                // honestly be missing (orange) on a test machine.
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                if *page == SettingsPage::Permissions {
                    return;
                }
                let accent: gpui::Background = theme::accent().into();
                assert!(
                    !quads.iter().any(|quad| quad.background == accent),
                    "{page:?} paints orange with nothing live"
                );
            });
        }
    }
}
