//! Diagnostics settings page (macOS): flags other apps intercepting the mouse
//! event stream — a common pointer-lag cause — and, in debug builds, dumps the
//! full event-tap list plus a live event monitor.

#[cfg(not(debug_assertions))]
use openlogi_hook::Hook;

use gpui::{App, InteractiveElement as _, ParentElement as _, Styled as _, div, px};
use gpui_component::v_flex;

use super::sheet::{self, Sheet};
#[cfg(debug_assertions)]
use crate::state::AppState;
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, StatusMark, Typography as _};

/// The Diagnostics page: the curated input-conflict check, plus (debug) the raw
/// tap list and the live event monitor polled by
/// [`SettingsView`](super::SettingsView)'s task.
pub(super) fn sheet(cx: &App) -> Sheet {
    let pal = theme::palette(cx);
    let taps = current_taps(cx);
    let sheet = Sheet::new(tr!("diagnostics.diagnostics_lede")).zone(
        tr!("diagnostics.zone_input"),
        sheet::rows().child(dsm::sheet_row_stacked(
            tr!("diagnostics.input_interception"),
            Some(tr!("diagnostics.input_interception_description")),
            input_conflict_field(&taps, pal),
            pal,
        )),
        pal,
    );
    debug_zones(sheet, &taps, pal, cx)
}

/// Debug builds append the raw tap list and the live event monitor.
#[cfg(debug_assertions)]
fn debug_zones(
    sheet: Sheet,
    taps: &[openlogi_hook::EventTapInfo],
    pal: Palette,
    cx: &App,
) -> Sheet {
    sheet
        .zone("Event taps", debug_tap_list(taps, pal), pal)
        .zone("Live events", monitor_list(pal, cx), pal)
}

#[cfg(not(debug_assertions))]
fn debug_zones(sheet: Sheet, _: &[openlogi_hook::EventTapInfo], _: Palette, _: &App) -> Sheet {
    sheet
}

/// The curated known-conflict check over the current event taps (see
/// [`current_taps`]): a status word and the line that explains it.
fn input_conflict_field(taps: &[openlogi_hook::EventTapInfo], pal: Palette) -> gpui::Div {
    // Dedup the product names of input-gating taps owned by known conflicts.
    let mut conflicts: Vec<&'static str> = Vec::new();
    for tap in taps {
        if tap.gates_input()
            && let Some(name) = tap.known_input_conflict()
            && !conflicts.contains(&name)
        {
            conflicts.push(name);
        }
    }

    let field = v_flex()
        .w_full()
        .gap(px(6.))
        .debug_selector(|| "diagnostics-input-conflict".into());
    if conflicts.is_empty() {
        field
            .child(dsm::status(
                StatusMark::On,
                tr!("diagnostics.status_clear"),
                pal,
            ))
            .child(sheet::caption(
                tr!("diagnostics.no_other_app_is_intercepting_mouse_input"),
                pal,
            ))
    } else {
        // Another app in the stream is the one thing here that needs the user.
        field
            .child(dsm::status(
                StatusMark::Live,
                tr!("diagnostics.status_intercepted"),
                pal,
            ))
            .child(div().text_body().text_color(pal.text_primary).child(tr!(
                "diagnostics.input_interception_detected",
                apps => conflicts.join(", ")
            )))
    }
}

/// The event taps the conflict check inspects. Debug builds read the snapshot
/// [`SettingsView`](super::SettingsView)'s poll task refreshes every ~300ms, so
/// this per-frame render never issues `CGGetEventTapList` syscalls; release
/// builds (no such task) enumerate them live — the page renders only on
/// interaction there, not on a 300ms monitor cadence.
fn current_taps(cx: &App) -> Vec<openlogi_hook::EventTapInfo> {
    #[cfg(debug_assertions)]
    {
        AppState::try_global(cx)
            .map(|state| state.read(cx))
            .map(|s| s.event_taps().to_vec())
            .unwrap_or_default()
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = cx;
        Hook::list_event_taps()
    }
}

/// How many monitor lines the live list keeps. The list always draws this
/// many rows (`—` for the empty ones), so a new event never pushes the page.
#[cfg(debug_assertions)]
const MONITOR_ROWS: usize = 20;

/// Debug-only live event monitor: the events the agent's hook has observed,
/// newest first, in a fixed-height ruled table. Polled into [`AppState`] by
/// [`SettingsView`](super::SettingsView)'s task. English-only by design — a
/// developer aid, not a shipped string.
#[cfg(debug_assertions)]
fn monitor_list(pal: Palette, cx: &App) -> gpui::Div {
    let lines: Vec<String> = AppState::try_global(cx)
        .map(|state| state.read(cx))
        .map(|s| {
            s.monitor_events()
                .iter()
                .rev()
                .take(MONITOR_ROWS)
                .map(format_monitor_event)
                .collect()
        })
        .unwrap_or_default();
    let empty = lines.is_empty();
    let rows = (0..MONITOR_ROWS).map(|index| {
        let text = lines
            .get(index)
            .cloned()
            .unwrap_or_else(|| "\u{2014}".into());
        mono_line(format!("{:02}", index + 1), text, index < lines.len(), pal)
    });
    sheet::rows()
        .child(sheet::caption(
            if empty {
                "Click or scroll to see what the hook receives. Newest first."
            } else {
                "Newest first."
            },
            pal,
        ))
        .children(rows)
}

#[cfg(debug_assertions)]
fn format_monitor_event(event: &openlogi_ipc::MonitorEvent) -> String {
    use openlogi_ipc::MonitorEvent;
    match event {
        MonitorEvent::Button { button, pressed } => {
            format!("button {button} {}", if *pressed { "down" } else { "up" })
        }
        MonitorEvent::Scroll { delta_x, delta_y } => {
            format!("scroll dx={delta_x:.1} dy={delta_y:.1}")
        }
        MonitorEvent::CaptureInterrupted => "capture interrupted".to_string(),
    }
}

/// Debug-only raw dump of every event tap as a ruled table: owner, pid,
/// location, mode, enabled. Taps that gate the HID stream read in the primary
/// ink, since those are the lag-relevant ones. English-only by design.
#[cfg(debug_assertions)]
fn debug_tap_list(taps: &[openlogi_hook::EventTapInfo], pal: Palette) -> gpui::Div {
    let header = sheet::caption(format!("{} event tap(s)", taps.len()), pal);
    sheet::rows()
        .child(header)
        .children(taps.iter().enumerate().map(|(index, tap)| {
            let owner = tap.owner_name.as_deref().unwrap_or("(unknown)");
            let mode = if tap.active { "active" } else { "listen" };
            let line = format!(
                "{owner} \u{00b7} pid {} \u{00b7} {:?} \u{00b7} {mode} \u{00b7} enabled={}",
                tap.owner_pid, tap.location, tap.enabled
            );
            mono_line(format!("{:02}", index + 1), line, tap.gates_input(), pal)
        }))
}

/// One row of a debug table: a mono index column and a mono line, a hairline
/// under it. `strong` lines read in the primary ink, the rest in the meta
/// colour.
#[cfg(debug_assertions)]
fn mono_line(index: String, text: String, strong: bool, pal: Palette) -> gpui::Div {
    v_flex()
        .w_full()
        .child(
            gpui_component::h_flex()
                .w_full()
                .gap(px(12.))
                .py(px(5.))
                .child(
                    div()
                        .flex_none()
                        .w(px(20.))
                        .text_mono()
                        .text_color(pal.text_dim)
                        .child(index),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_mono()
                        .text_color(if strong {
                            pal.text_primary
                        } else {
                            pal.text_muted
                        })
                        .child(text),
                ),
        )
        .child(dsm::rule_soft(pal))
}
