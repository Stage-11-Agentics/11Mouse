//! Updates settings page.
//!
//! Two wordings of one sheet, chosen by the build: an upstream release
//! carries the minisign key and updates itself; a fork build (no key baked
//! in, [`crate::platform::updater::is_fork_build`]) says plainly that it is
//! rebuilt from its branch and never installs anything.

use gpui::{
    App, Entity, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_base::Link;
use gpui_component::{Selectable as _, h_flex, v_flex};
use gpui_updater::{UpdateStatus, Updater};
use openlogi_core::brand::{APP_NAME, RELEASES_URL};

use super::sheet::{self, Sheet};
use crate::platform::installation::{HomebrewCask, Installation, InstallationSource, LinuxPackage};
use crate::state::AppState;
use crate::ui::components::Toggle;
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, StatusMark, Typography as _};
use crate::windows::SheetButton;

/// Which wording the page uses: decided once per build, never at runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UpdateBuild {
    /// A release build with the minisign key: checks, downloads, installs.
    Upstream,
    /// A build without the key: rebuilt from its branch, never installs.
    Fork,
}

impl UpdateBuild {
    pub(super) fn current() -> Self {
        if crate::platform::updater::is_fork_build() {
            Self::Fork
        } else {
            Self::Upstream
        }
    }
}

/// The Updates page: the running build as a ruled facts table with the one
/// contextual check / install / restart action under it; the opt-in
/// auto-check and auto-install switches; installation ownership and where
/// updates come from.
pub(super) fn sheet(updater: &Entity<Updater>, build: UpdateBuild, cx: &App) -> Sheet {
    let pal = theme::palette(cx);
    let status = updater.read(cx).status().clone();
    let lede = match build {
        UpdateBuild::Upstream => tr!("updates.update_network_privacy_description"),
        UpdateBuild::Fork => tr!("updates.fork_lede"),
    };
    let this_build = sheet::rows().child(build_facts(build, &status, pal)).child(
        h_flex()
            .w_full()
            .justify_end()
            .pt(px(14.))
            .child(action_button(updater, &status)),
    );
    Sheet::new(lede)
        .zone(tr!("updates.zone_this_build"), this_build, pal)
        .zone(tr!("updates.zone_checks"), checks(build, cx, pal), pal)
        .zone(tr!("updates.zone_source"), source(cx, pal), pal)
}

/// The facts table. Its rows are fixed per build, so nothing moves as the
/// check runs: only the LAST CHECK status word and its detail line change.
fn build_facts(build: UpdateBuild, status: &UpdateStatus, pal: Palette) -> gpui::Div {
    let version = env!("CARGO_PKG_VERSION");
    let facts = sheet::rows();
    let facts = match build {
        UpdateBuild::Upstream => facts
            .debug_selector(|| "update-upstream-facts".into())
            .child(dsm::fact_row(
                tr!("updates.fact_build"),
                div().text_body().child(format!("{APP_NAME} {version}")),
                pal,
            ))
            .child(dsm::fact_row(
                tr!("updates.fact_channel"),
                div().text_body().child(tr!("updates.stable_channel")),
                pal,
            )),
        UpdateBuild::Fork => facts
            .debug_selector(|| "update-fork-facts".into())
            .child(dsm::fact_row(
                tr!("updates.fact_build"),
                div()
                    .text_body()
                    .child(tr!("updates.fork_build_name", version => version)),
                pal,
            ))
            .child(dsm::fact_row(
                tr!("updates.fact_channel"),
                dsm::mono_value(tr!("updates.fork_channel_none"), pal),
                pal,
            ))
            .child(dsm::fact_row(
                tr!("updates.fact_signing_key"),
                dsm::status(
                    StatusMark::Off,
                    tr!("updates.signing_key_not_embedded"),
                    pal,
                )
                .debug_selector(|| "update-signing-key".into()),
                pal,
            ))
            .child(dsm::fact_row(
                tr!("updates.fact_updates"),
                div()
                    .text_body()
                    .debug_selector(|| "update-fork-policy".into())
                    .child(tr!("updates.fork_updates_policy")),
                pal,
            )),
    };
    let (mark, word, detail) = last_check(status);
    facts.child(dsm::fact_row(
        tr!("updates.fact_last_check"),
        v_flex()
            .items_end()
            .gap(px(2.))
            .debug_selector(|| "update-last-check".into())
            .child(dsm::status(mark, word, pal))
            // Reserved: every state has a detail line, `—` when there is
            // nothing to add, so the row never grows when a check reports.
            .child(
                div()
                    .text_caption()
                    .text_color(pal.text_muted)
                    .child(detail.unwrap_or_else(|| SharedString::new_static("\u{2014}"))),
            ),
        pal,
    ))
}

/// The LAST CHECK cell: a status square and word, plus the detail line.
/// Settled good states are ink; anything live or failed is orange.
fn last_check(status: &UpdateStatus) -> (StatusMark, SharedString, Option<SharedString>) {
    match status {
        UpdateStatus::Idle => (StatusMark::Off, tr!("updates.status_not_checked"), None),
        UpdateStatus::Checking => (
            StatusMark::Live,
            tr!("updates.status_checking"),
            Some(tr!("updates.checking_for_updates")),
        ),
        UpdateStatus::UpToDate => (StatusMark::On, tr!("updates.up_to_date"), None),
        UpdateStatus::Available(v) => (
            StatusMark::Live,
            tr!("updates.update_available"),
            Some(tr!("updates.update_version_available", version => v)),
        ),
        UpdateStatus::Downloading { downloaded, total } => (
            StatusMark::Live,
            tr!("updates.status_downloading"),
            Some(match total {
                Some(t) if *t > 0 => {
                    tr!("updates.update_downloading_percent", percent => (*downloaded * 100 / *t).to_string())
                }
                _ => {
                    tr!("updates.update_downloading_size", size => (*downloaded / 1_048_576).to_string())
                }
            }),
        ),
        UpdateStatus::Installing => (
            StatusMark::Live,
            tr!("updates.status_installing"),
            Some(tr!("updates.installing")),
        ),
        UpdateStatus::Staged(v) => (
            StatusMark::On,
            tr!("updates.update_ready"),
            Some(tr!("updates.update_version_ready", version => v)),
        ),
        UpdateStatus::Errored(e) => (
            StatusMark::Live,
            tr!("updates.update_failed"),
            Some(tr!("updates.update_failed_message", error => e.clone())),
        ),
    }
}

/// The one contextual action: install a found update, restart into a staged
/// one, or check. Disabled (and so unbracketed) while a step is running.
fn action_button(updater: &Entity<Updater>, status: &UpdateStatus) -> SheetButton {
    let busy = matches!(
        status,
        UpdateStatus::Checking | UpdateStatus::Downloading { .. } | UpdateStatus::Installing
    );
    let u = updater.clone();
    let button = match status {
        UpdateStatus::Available(_) => {
            SheetButton::new("update-install", tr!("updates.download_install")).on_click(
                move |_, _, cx| {
                    u.update(cx, Updater::download_and_install);
                },
            )
        }
        UpdateStatus::Staged(_) => {
            SheetButton::new("update-restart", tr!("updates.restart_to_update")).on_click(
                move |_, _, cx| {
                    u.update(cx, |u, cx| u.restart(cx));
                },
            )
        }
        _ => SheetButton::new("update-check", tr!("updates.check_for_updates_action")).on_click(
            move |_, _, cx| {
                u.update(cx, Updater::check);
            },
        ),
    };
    button
        .debug_selector(|| "update-action".into())
        .disabled(busy)
}

/// The two persisted switches. A fork build words their help by what they
/// actually do there.
fn checks(build: UpdateBuild, cx: &App, pal: Palette) -> gpui::Div {
    let (check_help, install_help) = match build {
        UpdateBuild::Upstream => (
            tr!("app.update_check_frequency_description"),
            tr!("updates.automatic_update_description"),
        ),
        UpdateBuild::Fork => (
            tr!("updates.fork_check_description"),
            tr!("updates.fork_auto_install_description"),
        ),
    };
    let read = |f: fn(&openlogi_core::config::AppSettings) -> bool| {
        AppState::try_read(cx).is_some_and(|s| f(s.app_settings()))
    };
    sheet::rows()
        .child(dsm::sheet_row(
            tr!("app.check_for_updates_setting"),
            Some(check_help),
            Toggle::new("check-for-updates")
                .selected(read(|s| s.check_for_updates))
                .on_change(|enabled, _, cx| {
                    AppState::apply(cx, |state| state.commit_check_for_updates(*enabled));
                }),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("updates.automatically_download_and_install"),
            Some(install_help),
            Toggle::new("auto-install-updates")
                .selected(read(|s| s.auto_install_updates))
                .on_change(|enabled, _, cx| {
                    AppState::apply(cx, |state| state.commit_auto_install_updates(*enabled));
                }),
            pal,
        ))
}

/// Where the installation came from and where updates are published, with
/// the connection policy under them.
fn source(cx: &App, pal: Palette) -> gpui::Div {
    sheet::rows()
        .child(dsm::sheet_row(
            tr!("updates.installation_source"),
            None,
            installation_value(cx),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("updates.update_source"),
            None,
            release_link(pal),
            pal,
        ))
        .child(
            sheet::caption(tr!("updates.update_connection_policy"), pal)
                .pt(px(12.))
                .debug_selector(|| "update-connection-policy".into()),
        )
}

/// Read the published snapshot only; rendering must never probe the filesystem.
fn installation_value(cx: &App) -> gpui::Stateful<gpui::Div> {
    let label = installation_label(*cx.global::<Installation>());
    div()
        .id("installation-source")
        .role(gpui::Role::Status)
        .aria_label(label.clone())
        .text_right()
        .text_body()
        .text_color(theme::palette(cx).text_primary)
        .debug_selector(|| "installation-source-value".into())
        .child(label)
}

fn installation_label(installation: Installation) -> gpui::SharedString {
    match installation {
        Installation::Detecting => tr!("updates.installation_detecting"),
        Installation::Detected(source) => match source {
            InstallationSource::Homebrew(HomebrewCask::Official) => "Homebrew (openlogi)".into(),
            InstallationSource::Homebrew(HomebrewCask::Latest) => {
                "Homebrew (openlogi@latest)".into()
            }
            InstallationSource::LinuxPackage(LinuxPackage::Deb) => "DEB (dpkg)".into(),
            InstallationSource::LinuxPackage(LinuxPackage::Rpm) => "RPM".into(),
            InstallationSource::LinuxPackage(LinuxPackage::Arch) => "Arch Linux (pacman)".into(),
            InstallationSource::Nix => "Nix".into(),
            InstallationSource::WindowsMsi => tr!("updates.installation_windows_msi"),
            InstallationSource::WindowsPortable => tr!("updates.installation_windows_portable"),
            InstallationSource::MacAppBundle => tr!("updates.installation_macos_bundle"),
            InstallationSource::Unknown => tr!("updates.installation_unknown"),
        },
    }
}

/// The external release-notes link: an edged mono button with a `↗`,
/// bracketed on hover, activated by pointer, Enter or Space.
fn release_link(pal: Palette) -> gpui::Div {
    let link = Link::new("update-changelog")
        .href(RELEASES_URL)
        .accessibility_label(tr!("updates.view_changelog"))
        .open_with(|href, _, _, cx| cx.open_url(href))
        .flex()
        .flex_none()
        .items_center()
        .h(px(theme::CONTROL_H))
        .px(px(14.))
        .border_1()
        .border_color(pal.border)
        .bg(pal.page)
        .text_placard()
        .text_color(pal.text_primary)
        .whitespace_nowrap()
        .cursor_pointer()
        .active(|style| style.opacity(0.55))
        .focus_visible(move |style| style.border_color(pal.ink))
        .debug_selector(|| "update-source-link".into())
        .child("GITHUB RELEASES \u{2197}");
    dsm::bracketed("update-source-link", pal, link).flex_none()
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{
        AppContext as _, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ScrollDelta,
        ScrollWheelEvent, TestAppContext, VisualTestContext, point,
    };
    use openlogi_core::config::{Config, UiScale};

    use super::*;
    use crate::services::{assets::AssetResolver, i18n::LOCALE_LOCK};
    use crate::state::Sources;
    use crate::windows::settings::{SettingsPage, SettingsView};

    #[test]
    fn installation_labels_distinguish_sources_and_pending_from_unknown() {
        let _locale = LOCALE_LOCK.lock().unwrap();
        rust_i18n::set_locale("en");
        assert_eq!(installation_label(Installation::Detecting), "Detecting…");
        for (source, expected) in [
            (
                InstallationSource::Homebrew(HomebrewCask::Official),
                "Homebrew (openlogi)",
            ),
            (
                InstallationSource::Homebrew(HomebrewCask::Latest),
                "Homebrew (openlogi@latest)",
            ),
            (
                InstallationSource::LinuxPackage(LinuxPackage::Deb),
                "DEB (dpkg)",
            ),
            (InstallationSource::LinuxPackage(LinuxPackage::Rpm), "RPM"),
            (
                InstallationSource::LinuxPackage(LinuxPackage::Arch),
                "Arch Linux (pacman)",
            ),
            (InstallationSource::Nix, "Nix"),
            (InstallationSource::WindowsMsi, "Windows installer (MSI)"),
            (InstallationSource::WindowsPortable, "Portable ZIP"),
            (InstallationSource::MacAppBundle, "macOS app bundle"),
            (InstallationSource::Unknown, "Not identified"),
        ] {
            assert_eq!(installation_label(Installation::Detected(source)), expected);
        }
        rust_i18n::set_locale("zh-CN");
        assert_eq!(installation_label(Installation::Detecting), "检测中…");
        assert_eq!(
            installation_label(Installation::Detected(InstallationSource::Unknown)),
            "无法识别"
        );
        assert_eq!(
            installation_label(Installation::Detected(InstallationSource::MacAppBundle)),
            "macOS 应用包"
        );
        rust_i18n::set_locale("en");
    }

    /// Every update state maps to one status mark, and only the settled good
    /// states are ink: anything running, found or failed is the orange one.
    #[test]
    fn last_check_marks_live_and_failed_states_orange() {
        let _locale = LOCALE_LOCK.lock().unwrap();
        rust_i18n::set_locale("en");
        let version = gpui_updater::Version::parse("9.9.9").unwrap();
        for (status, mark, has_detail) in [
            (UpdateStatus::Idle, StatusMark::Off, false),
            (UpdateStatus::Checking, StatusMark::Live, true),
            (UpdateStatus::UpToDate, StatusMark::On, false),
            (
                UpdateStatus::Available(version.clone()),
                StatusMark::Live,
                true,
            ),
            (
                UpdateStatus::Downloading {
                    downloaded: 50,
                    total: Some(100),
                },
                StatusMark::Live,
                true,
            ),
            (UpdateStatus::Installing, StatusMark::Live, true),
            (UpdateStatus::Staged(version), StatusMark::On, true),
            (UpdateStatus::Errored("boom".into()), StatusMark::Live, true),
        ] {
            let (actual, word, detail) = last_check(&status);
            assert_eq!(actual, mark, "{status:?}");
            assert!(!word.is_empty(), "{status:?} needs a status word");
            assert_eq!(detail.is_some(), has_detail, "{status:?}");
        }
        let (_, _, detail) = last_check(&UpdateStatus::Errored("boom".into()));
        assert!(
            detail.unwrap().contains("boom"),
            "the failure carries its message"
        );
    }

    fn install_state(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::ui::theme::register_builtin_themes(cx);
            let (commands, _) = tokio::sync::mpsc::unbounded_channel();
            let state = cx.new(|_| {
                AppState::new(Sources::in_memory(
                    Config::ephemeral(),
                    &AssetResolver::new(),
                    commands,
                ))
            });
            AppState::set_global(state, cx);
            cx.set_global(Installation::Detecting);
        });
    }

    fn open_updates(
        build: UpdateBuild,
        cx: &mut TestAppContext,
    ) -> (Entity<SettingsView>, VisualTestContext) {
        let mut view = None;
        let handle = cx.open_window(gpui::size(px(920.), px(640.)), |window, cx| {
            let settings = cx.new(|cx| {
                let mut settings = SettingsView::new(SettingsPage::Updates, window, cx);
                settings.update_build = build;
                settings
            });
            view = Some(settings.clone());
            gpui_component::Root::new(settings, window, cx)
        });
        let mut visual = VisualTestContext::from_window(handle.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        (view.unwrap(), visual)
    }

    /// Scroll the sheet to its end, where the Source zone sits.
    fn scroll_to_end(visual: &mut VisualTestContext) {
        visual.simulate_event(ScrollWheelEvent {
            position: point(px(700.), px(400.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-2000.))),
            ..Default::default()
        });
        visual.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[gpui::test]
    fn installation_completion_refreshes_open_settings(cx: &mut TestAppContext) {
        let _locale = LOCALE_LOCK.lock().unwrap();
        rust_i18n::set_locale("en");
        install_state(cx);
        let (view, mut visual) = open_updates(UpdateBuild::current(), cx);
        scroll_to_end(&mut visual);
        assert_source_geometry(&mut visual);
        assert_release_link_activation(&mut visual);
        let notified = Rc::new(Cell::new(false));
        let _observer = visual.update(|_, cx| {
            let notified = notified.clone();
            cx.observe(&view, move |_, _| notified.set(true))
        });
        cx.run_until_parked();

        for source in [
            InstallationSource::Homebrew(HomebrewCask::Latest),
            InstallationSource::Unknown,
        ] {
            notified.set(false);
            cx.update(|cx| cx.set_global(Installation::Detected(source)));
            cx.run_until_parked();
            assert!(
                notified.get(),
                "the open Settings view must observe detection completion"
            );
            visual.update(|window, cx| window.draw(cx).clear(cx));
            assert_source_geometry(&mut visual);
        }

        for (locale, scale) in [("zh-CN", UiScale::Normal), ("de", UiScale::ExtraLarge)] {
            cx.update(|cx| cx.set_global(Installation::Detected(InstallationSource::WindowsMsi)));
            cx.run_until_parked();
            notified.set(false);
            cx.update(|cx| {
                AppState::apply(cx, |state| state.commit_ui_scale(scale));
                AppState::apply(cx, |state| state.commit_language(Some(locale.into())));
            });
            cx.run_until_parked();
            assert!(
                notified.get(),
                "a live locale change must refresh installation metadata"
            );
            visual.update(|window, cx| window.draw(cx).clear(cx));
            scroll_to_end(&mut visual);
            assert_source_geometry(&mut visual);
        }
        rust_i18n::set_locale("en");
    }

    /// The Source zone is two ruled rows and a caption: both values are the
    /// rows' right-aligned controls, so they share the sheet's right edge with
    /// the full-width caption, and the zone reads top to bottom inside the
    /// window once scrolled to.
    fn assert_source_geometry(visual: &mut VisualTestContext) {
        let value = visual.debug_bounds("installation-source-value").unwrap();
        let link = visual.debug_bounds("update-source-link").unwrap();
        let policy = visual.debug_bounds("update-connection-policy").unwrap();
        assert_eq!(link.right(), value.right());
        assert_eq!(policy.right(), value.right());
        assert!(value.left() > policy.left());
        assert!(link.left() > policy.left());
        assert!(link.top() >= value.bottom());
        assert!(policy.top() >= link.bottom());
        assert!(value.top() >= px(0.));
        assert!(policy.right() <= px(920.));
        assert!(policy.bottom() <= px(640.));
        visual.update(|_, cx| {
            // Source values are primary row text, not captions.
            let expected_size = Some(gpui::rems(0.875).into());
            assert_eq!(installation_value(cx).style().text.font_size, expected_size);
        });
    }

    fn assert_release_link_activation(visual: &mut VisualTestContext) {
        let link = visual.debug_bounds("update-source-link").unwrap();
        assert_eq!(visual.opened_url(), None);
        visual.simulate_click(link.center(), Modifiers::default());
        assert_eq!(visual.opened_url().as_deref(), Some(RELEASES_URL));
        visual.update(|window, cx| window.draw(cx).clear(cx));

        for key in ["enter", "space"] {
            // Clear the preceding outcome so a missing keyboard handler fails.
            visual.update(|_, cx| cx.open_url("about:blank"));
            let keystroke = Keystroke::parse(key).unwrap();
            visual.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            visual.simulate_event(KeyUpEvent { keystroke });
            assert_eq!(visual.opened_url().as_deref(), Some(RELEASES_URL));
        }
    }

    /// A build without a baked minisign key says so: the fork facts table
    /// with its NOT EMBEDDED signing key and never-installs policy, and the
    /// Check button still there. An upstream build keeps its own wording.
    #[gpui::test]
    fn fork_build_says_it_never_installs(cx: &mut TestAppContext) {
        let _locale = LOCALE_LOCK.lock().unwrap();
        rust_i18n::set_locale("en");
        install_state(cx);
        // Test builds bake no key, so this is the wording they ship with.
        assert!(crate::platform::updater::is_fork_build());
        assert_eq!(UpdateBuild::current(), UpdateBuild::Fork);

        let (view, mut visual) = open_updates(UpdateBuild::Fork, cx);
        for selector in [
            "update-fork-facts",
            "update-signing-key",
            "update-fork-policy",
            "update-last-check",
            "update-action",
        ] {
            assert!(
                visual.debug_bounds(selector).is_some(),
                "fork build is missing {selector}"
            );
        }
        assert!(visual.debug_bounds("update-upstream-facts").is_none());
        let facts = visual.debug_bounds("update-fork-facts").unwrap();
        let action = visual.debug_bounds("update-action").unwrap();
        assert!(
            action.top() >= facts.bottom(),
            "the action sits under the facts"
        );
        assert_eq!(action.right(), facts.right(), "and aligns to their edge");
        assert!(action.bottom() <= px(640.), "visible without scrolling");

        visual.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.update_build = UpdateBuild::Upstream;
                cx.notify();
            });
        });
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert!(visual.debug_bounds("update-upstream-facts").is_some());
        for selector in [
            "update-fork-facts",
            "update-signing-key",
            "update-fork-policy",
        ] {
            assert!(
                visual.debug_bounds(selector).is_none(),
                "upstream build must not show {selector}"
            );
        }
        assert!(visual.debug_bounds("update-action").is_some());
    }
}
