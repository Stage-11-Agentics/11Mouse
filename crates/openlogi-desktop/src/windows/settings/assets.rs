//! Assets (device-image cache) settings page.

use std::time::Duration;

use gpui::{App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::{
    IndexPath, Selectable as _,
    select::{SelectItem, SelectState},
};
use openlogi_core::config::AssetSourcePreference;

use super::SettingsView;
use super::sheet::{self, Sheet};
use crate::services::assets::sync::{AssetCommand, AssetControl};
use crate::state::AppState;
use crate::ui::components::{Toggle, control_select};
use crate::ui::dsm;
use crate::ui::theme;
use crate::windows::SheetButton;

#[derive(Clone)]
pub(super) struct AssetSourceOption {
    source: AssetSourcePreference,
}

impl SelectItem for AssetSourceOption {
    type Value = AssetSourcePreference;

    fn title(&self) -> SharedString {
        match self.source {
            AssetSourcePreference::Automatic => tr!("assets.automatic_recommended"),
            AssetSourcePreference::OpenLogi => SharedString::from("OpenLogi"),
            AssetSourcePreference::Cloudflare => SharedString::from("Cloudflare"),
            AssetSourcePreference::Fastly => SharedString::from("Fastly"),
        }
    }

    fn value(&self) -> &Self::Value {
        &self.source
    }
}

pub(super) fn asset_source_options() -> Vec<AssetSourceOption> {
    [
        AssetSourcePreference::Automatic,
        AssetSourcePreference::OpenLogi,
        AssetSourcePreference::Cloudflare,
        AssetSourcePreference::Fastly,
    ]
    .into_iter()
    .map(|source| AssetSourceOption { source })
    .collect()
}

pub(super) fn selected_source_index(
    current: AssetSourcePreference,
    options: &[AssetSourceOption],
) -> IndexPath {
    let row = options
        .iter()
        .position(|option| option.source == current)
        .unwrap_or_default();
    IndexPath::default().row(row)
}

pub(super) fn sheet(
    view: &Entity<SettingsView>,
    asset_source_select: &Entity<SelectState<Vec<AssetSourceOption>>>,
    cache_desc: SharedString,
    cx: &App,
) -> Sheet {
    let pal = theme::palette(cx);
    let source = sheet::rows()
        .child(dsm::sheet_row(
            tr!("assets.asset_source"),
            Some(tr!("assets.asset_source_description")),
            asset_source_select_field(asset_source_select),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("assets.automatically_download_device_images"),
            Some(tr!("assets.automatic_device_images_description")),
            Toggle::new("auto-download-assets")
                .selected(
                    AppState::try_read(cx).is_none_or(|s| s.app_settings().auto_download_assets),
                )
                .on_change(|enabled, _, cx| {
                    let enabled = *enabled;
                    AppState::apply(cx, |state| state.commit_auto_download_assets(enabled));
                    // Re-enabling should fetch right away, not wait for the
                    // next device event.
                    if enabled {
                        send_asset_command(cx, AssetCommand::Refresh);
                    }
                }),
            pal,
        ));

    let refresh_view = view.clone();
    let clear_view = view.clone();
    let cache = sheet::rows()
        .child(dsm::sheet_row(
            tr!("assets.refresh_assets"),
            Some(tr!("assets.refresh_device_images_description")),
            SheetButton::new("assets-refresh", tr!("common.refresh")).on_click(move |_, _, cx| {
                send_asset_command(cx, AssetCommand::Refresh);
                // Give the spawned sync a moment to land small fetches,
                // then re-quote the size row so the click visibly did
                // something. Best-effort — a longer sync is caught by
                // the next action or window reopen.
                refresh_cache_desc_after(&refresh_view, Duration::from_secs(2), cx);
            }),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("assets.clear_cache"),
            Some(cache_desc),
            SheetButton::new("assets-clear", tr!("common.clear")).on_click(move |_, _, cx| {
                send_asset_command(cx, AssetCommand::ClearCache);
                // The wipe runs on the main loop's channel arm, not
                // synchronously here — without a recompute the row
                // keeps quoting the pre-Clear size until the window
                // reopens, which reads as the button doing nothing.
                refresh_cache_desc_after(&clear_view, Duration::from_millis(750), cx);
            }),
            pal,
        ))
        .child(dsm::sheet_row(
            tr!("assets.cache_location"),
            Some(tr!("assets.show_downloaded_images_description")),
            SheetButton::new("assets-open", tr!("common.open")).on_click(|_, _, _| {
                crate::services::assets::reveal_cache_in_file_manager();
            }),
            pal,
        ));

    Sheet::new(tr!("assets.assets_lede"))
        .zone(tr!("assets.zone_source"), source, pal)
        .zone(tr!("assets.zone_cache"), cache, pal)
}

fn asset_source_select_field(
    asset_source_select: &Entity<SelectState<Vec<AssetSourceOption>>>,
) -> impl IntoElement {
    // The Select's root is `size_full`, so pin it to a fixed-size box instead
    // of letting it consume the whole row.
    div()
        .flex_shrink_0()
        .w(px(220.))
        .h(px(theme::CONTROL_H))
        .child(
            control_select(asset_source_select)
                .w(px(220.))
                .menu_width(px(220.)),
        )
}

/// Re-walk the cache and swap the size blurb into the view after `delay`. The
/// manual actions run on the main loop's channel arm, not synchronously in the
/// click handler, so an immediate recompute would race the wipe/fetch.
fn refresh_cache_desc_after(view: &Entity<SettingsView>, delay: Duration, cx: &mut App) {
    // Weak: the window can close before the timer fires; a strong handle
    // would keep the dead view alive just to update it.
    let view = view.downgrade();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(delay).await;
        view.update(cx, |this, cx| {
            this.asset_cache_desc = cache_size_description();
            cx.notify();
        })
        .ok();
    })
    .detach();
}

/// Human-readable size of the on-disk asset cache, for the "Clear cache" row.
/// Computed once when the Settings window opens (`asset_cache_desc`), not per
/// render.
pub(super) fn cache_size_description() -> SharedString {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the cache is at most a few hundred MB; f64 is exact far past that, \
                  and this is a display-only size"
    )]
    let mb = crate::services::assets::cache_size_bytes() as f64 / 1024.0 / 1024.0;
    tr!("assets.downloaded_images_size", size => format!("{mb:.1} MB"))
}

/// Push a manual asset action to the main loop's [`AssetControl`] channel.
pub(super) fn send_asset_command(cx: &App, cmd: AssetCommand) {
    if let Some(ctrl) = cx.try_global::<AssetControl>() {
        let _ = ctrl.0.send(cmd);
    }
}
