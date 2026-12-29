//! About settings page.

use gpui::{
    App, ClipboardItem, Entity, InteractiveElement as _, ParentElement as _, SharedString,
    Styled as _, div, px,
};
use gpui_component::h_flex;
use openlogi_core::brand::{
    APP_NAME, HELP_URL, RELEASES_URL, REPO_URL, UPSTREAM_NAME, UPSTREAM_URL, UPSTREAM_VERSION,
};

use super::SettingsView;
use super::sheet::{self, Sheet};
use crate::ui::dsm;
use crate::ui::theme::{self, Typography as _};
use crate::windows::SheetButton;

/// A width that holds both "Copy Diagnostics" and "Copied!", so the button
/// never resizes when its label swaps.
const COPY_DIAGNOSTICS_W: f32 = 150.;

/// The About page: the build identity and the config file as a facts table,
/// the outbound links, and the trademark disclaimer.
pub(super) fn sheet(view: &Entity<SettingsView>, copied: bool, cx: &App) -> Sheet {
    let pal = theme::palette(cx);
    let path = openlogi_core::paths::config_path()
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    let build = sheet::rows()
        .child(dsm::fact_row(
            tr!("about.fact_product"),
            div().text_body().child(APP_NAME),
            pal,
        ))
        .child(dsm::fact_row(
            tr!("about.fact_version"),
            dsm::readout(env!("CARGO_PKG_VERSION"), px(0.), pal),
            pal,
        ))
        .child(dsm::fact_row(
            tr!("about.fact_built_on"),
            link_button(
                "about-upstream",
                format!("{UPSTREAM_NAME} {UPSTREAM_VERSION}").into(),
                UPSTREAM_URL,
            ),
            pal,
        ))
        .child(dsm::fact_row(
            tr!("about.fact_license"),
            dsm::mono_value("MIT OR Apache-2.0", pal),
            pal,
        ))
        // The absolute path can be arbitrarily long (deep home dirs, Windows
        // profiles): as the row's help it wraps under the file name instead
        // of shoving the reveal button past the window edge.
        .child(dsm::sheet_row(
            openlogi_core::paths::CONFIG_FILE,
            Some(path.into()),
            SheetButton::new("about-reveal-config", tr!("about.show_in_file_manager")).on_click(
                |_, _, cx| {
                    if let Ok(dir) = openlogi_core::paths::config_dir()
                        && let Ok(url) = url::Url::from_file_path(&dir)
                    {
                        cx.open_url(url.as_str());
                    }
                },
            ),
            pal,
        ));

    let links = sheet::rows().child(
        h_flex()
            .w_full()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .py(px(14.))
            .child(link_button("about-repo", tr!("about.github"), REPO_URL))
            .child(link_button(
                "about-changelog",
                tr!("about.changelog"),
                RELEASES_URL,
            ))
            .child(link_button(
                "about-docs",
                tr!("about.documentation"),
                HELP_URL,
            ))
            .child(link_button(
                "about-issue",
                tr!("about.report_an_issue"),
                format!("{REPO_URL}/issues"),
            ))
            .child(copy_diagnostics_button(view, copied)),
    );

    Sheet::new(tr!("about.about_tagline"))
        .zone(tr!("about.zone_build"), build, pal)
        .zone(tr!("about.zone_links"), links, pal)
        .child(
            v_rule_caption(tr!("about.trademark_notice"), cx)
                .debug_selector(|| "about-trademark".into()),
        )
}

/// The closing caption under a rule: the trademark disclaimer.
fn v_rule_caption(text: SharedString, cx: &App) -> gpui::Div {
    let pal = theme::palette(cx);
    gpui_component::v_flex()
        .w_full()
        .gap(px(12.))
        .child(dsm::rule(pal))
        .child(sheet::caption(text, pal))
}

/// Copy the diagnostics report to the clipboard and confirm in place for 2s.
fn copy_diagnostics_button(view: &Entity<SettingsView>, copied: bool) -> SheetButton {
    let label = if copied {
        tr!("common.copied")
    } else {
        tr!("about.copy_diagnostics")
    };
    let view = view.clone();
    SheetButton::new("about-copy-diagnostics", label)
        .min_w(px(COPY_DIAGNOSTICS_W))
        .on_click(move |_, _, cx| {
            let report = crate::services::diagnostics::collect(cx).to_markdown();
            cx.write_to_clipboard(ClipboardItem::new_string(report));
            view.update(cx, |this, cx| {
                this.copied = true;
                this.copied_gen = this.copied_gen.wrapping_add(1);
                let generation = this.copied_gen;
                cx.notify();
                cx.spawn(async move |handle, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(2))
                        .await;
                    handle
                        .update(cx, |this, cx| {
                            if this.copied_gen == generation {
                                this.copied = false;
                                cx.notify();
                            }
                        })
                        .ok();
                })
                .detach();
            });
        })
}

/// An edged link out of the app (`GITHUB ↗`) that opens `href`.
fn link_button(
    id: &'static str,
    label: SharedString,
    href: impl Into<SharedString>,
) -> SheetButton {
    let href = href.into();
    SheetButton::new(id, label)
        .external()
        .on_click(move |_, _, cx| cx.open_url(&href))
}
