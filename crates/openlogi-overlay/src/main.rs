//! Lightweight GPUI host for the cursor-centred Actions Ring.
//!
//! This process is a pure IPC client. The agent owns HID++, session validation,
//! haptic output, and action execution; the overlay only renders the
//! agent-snapshotted actions and reports hover/activate/cancel interactions.

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

// `t!` resolves against a backend the invoking crate must generate itself, so
// both binaries expand `i18n!` over the one catalog in `openlogi-ui` — the same
// crate this one already depends on for locale negotiation.
rust_i18n::i18n!("../openlogi-ui/locales", fallback = "en");

mod ipc;
mod platform;
#[cfg(feature = "ring-preview")]
mod preview;
mod ring;
mod rose;
mod session;

use std::sync::Arc;

use anyhow::Result;
use gpui::AppContext as _;
use tracing::warn;

use openlogi_core::action_ring::DISPLAY_LIFETIME;

use crate::ipc::OverlayCommand;
use crate::platform::RingPlacement;
use crate::ring::RingView;
use crate::session::{ClickAwaySession, claim_the_role, spawn_click_away_dismissal};

fn main() -> Result<()> {
    openlogi_core::logging::init_stderr();

    openlogi_core::locale::activate(None);
    #[cfg(feature = "ring-preview")]
    if let Ok(which) = std::env::var("OPENLOGI_RING_PREVIEW") {
        preview::run(&which);
        return Ok(());
    }
    // Held for the whole run: dropping it hands the role to the replacement.
    let _tenancy = claim_the_role()?;
    let ipc::Handle {
        mut invocations,
        commands,
    } = ipc::spawn();

    let mut app = gpui_platform::application().with_assets(openlogi_ui::action_icons::ActionIcons);
    app = app.with_quit_mode(gpui::QuitMode::Explicit);
    app.run(move |cx| {
        platform::configure_application();
        let live_session = Arc::new(ClickAwaySession::new());
        spawn_click_away_dismissal(cx, Arc::clone(&live_session));
        cx.spawn(async move |cx| {
            let mut showing: Option<Showing> = None;
            while let Some(observed) = invocations.recv().await {
                // No ring is what a dismissal looks like: close whatever is
                // showing and open nothing. The agent has already forgotten the
                // session, so there is nothing to acknowledge either.
                let Some(invocation) = observed else {
                    showing = None;
                    cx.update(|cx| {
                        for handle in cx.windows() {
                            let _ = handle.update(cx, |_, window, _| window.remove_window());
                        }
                    });
                    continue;
                };
                if let Some(ring) = showing.as_mut()
                    && ring.session_id == invocation.session_id
                {
                    if invocation.trigger_released && !ring.released {
                        ring.released = true;
                        release(ring, invocation.release_selects, &commands, cx);
                    }
                    continue;
                }
                openlogi_core::locale::activate(invocation.language.as_deref());
                showing = cx.update(|cx| {
                    for handle in cx.windows() {
                        let _ = handle.update(cx, |_, window, _| window.remove_window());
                    }
                    let placement = match RingPlacement::capture(cx) {
                        // A rose whose trigger is still down covers the
                        // display; one already released covers the rose.
                        Ok(placement) => placement.for_ring(&invocation),
                        Err(error) => {
                            warn!(%error, "could not locate Actions Ring display");
                            let _ = commands.send(OverlayCommand::Cancel {
                                session_id: invocation.session_id,
                                line: None,
                            });
                            return None;
                        }
                    };
                    let commands = commands.clone();
                    let timeout_commands = commands.clone();
                    let session_id = invocation.session_id;
                    // Already released when first seen: a tap that finished
                    // before the window opened, with nothing left to commit.
                    let released = invocation.trigger_released;
                    let origin = placement.global_origin();
                    let rose = placement.rose_frame();
                    let click = placement.for_click();
                    if closes_unseen(&invocation, rose.is_some(), &commands) {
                        return None;
                    }
                    match cx.open_window(placement.window_options(), |_, cx| {
                        cx.new(|cx| {
                            RingView::new(invocation, commands, &live_session)
                                .anchored(origin)
                                .rose(rose)
                                .watch_hold(cx)
                        })
                    }) {
                        Ok(handle) => present(
                            handle,
                            placement,
                            &timeout_commands,
                            session_id,
                            DISPLAY_LIFETIME,
                            cx,
                        )
                        .map(|handle| Showing {
                            session_id,
                            handle,
                            released,
                            click,
                            opened_at: std::time::Instant::now(),
                        }),
                        Err(error) => {
                            warn!(%error, "could not open Actions Ring window");
                            None
                        }
                    }
                });
            }
        })
        .detach();
    });
    Ok(())
}

/// The ring on screen, so a later observation of the same session (its
/// trigger released) reaches that view instead of reopening it.
struct Showing {
    session_id: u64,
    handle: gpui::WindowHandle<RingView>,
    /// Whether its release has been handled: a reconnect re-delivers the
    /// released invocation, which must not commit a second time.
    released: bool,
    /// Where a rose whose trigger is still down moves if its release arms
    /// nothing: a click window of its own size, as a tap would have opened.
    click: Option<RingPlacement>,
    /// When the ring first opened: its display lifetime counts from here.
    opened_at: std::time::Instant,
}

/// Position a newly opened ring window and close it after `lifetime`. If it
/// cannot be positioned it is closed and its session cancelled.
fn present(
    handle: gpui::WindowHandle<RingView>,
    placement: RingPlacement,
    commands: &tokio::sync::mpsc::UnboundedSender<OverlayCommand>,
    session_id: u64,
    lifetime: std::time::Duration,
    cx: &mut gpui::App,
) -> Option<gpui::WindowHandle<RingView>> {
    if let Err(error) = handle
        .update(cx, |_, window, _| placement.show(window))
        .and_then(std::convert::identity)
    {
        warn!(%error, "could not position Actions Ring window");
        let _ = handle.update(cx, |_, window, _| window.remove_window());
        let _ = commands.send(OverlayCommand::Cancel {
            session_id,
            line: None,
        });
        return None;
    }
    close_when_expired(handle, commands.clone(), session_id, lifetime, cx);
    Some(handle)
}

/// Move a rose left open for a click out of its display-wide window, which
/// lets every click through, into a window of the rose's own size around the
/// press point: the window a tap would have opened. The view itself moves,
/// so its session, its click-away guard and its state carry over. Returns the
/// new window, which closes after `lifetime`, or `None` when the ring is gone
/// or could not be moved, in which case its session is cancelled.
fn move_to_click_window(
    tracing: gpui::WindowHandle<RingView>,
    placement: RingPlacement,
    commands: &tokio::sync::mpsc::UnboundedSender<OverlayCommand>,
    session_id: u64,
    lifetime: std::time::Duration,
    cx: &mut gpui::App,
) -> Option<gpui::WindowHandle<RingView>> {
    let (frame, origin) = (placement.rose_frame(), placement.global_origin());
    // Gone already: whatever closed it (a click away, the agent) has settled
    // the session.
    let view = tracing
        .update(cx, |view, window, cx| {
            view.moved_to_click_window(frame, origin, cx);
            window.remove_window();
            cx.entity()
        })
        .ok()?;
    match cx.open_window(placement.window_options(), |_, _| view) {
        Ok(handle) => present(handle, placement, commands, session_id, lifetime, cx),
        Err(error) => {
            warn!(%error, "could not open the rose's click window");
            let _ = commands.send(OverlayCommand::Cancel {
                session_id,
                line: None,
            });
            None
        }
    }
}

/// Close the ring after `lifetime`, and report it cancelled if it was still
/// showing.
fn close_when_expired(
    handle: gpui::WindowHandle<RingView>,
    commands: tokio::sync::mpsc::UnboundedSender<OverlayCommand>,
    session_id: u64,
    lifetime: std::time::Duration,
    cx: &mut gpui::App,
) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(lifetime).await;
        if handle
            .update(cx, |_, window, _| window.remove_window())
            .is_ok()
        {
            let _ = commands.send(OverlayCommand::Cancel {
                session_id,
                line: None,
            });
        }
    })
    .detach();
}

/// A rose's held press always ends it, and a tap arms nothing, so a rose
/// whose tap finished before its window opened closes unseen: report it
/// cancelled and open nothing.
fn closes_unseen(
    invocation: &openlogi_ipc::ActionRingInvocation,
    rose: bool,
    commands: &tokio::sync::mpsc::UnboundedSender<OverlayCommand>,
) -> bool {
    let closes = rose && invocation.trigger_released && invocation.release_selects;
    if closes {
        let _ = commands.send(OverlayCommand::Cancel {
            session_id: invocation.session_id,
            line: None,
        });
    }
    closes
}

/// Hand the showing ring's trigger release to its view. A rose left open for
/// a click then moves into its click window, with only what is left of the
/// ring's lifetime: the agent's session clock started at the press, not at
/// the release. If the move fails the record stays, released, so a
/// re-delivered release cannot reopen the ring.
fn release(
    ring: &mut Showing,
    selects: bool,
    commands: &tokio::sync::mpsc::UnboundedSender<OverlayCommand>,
    cx: &mut gpui::AsyncApp,
) {
    let handle = ring.handle;
    let open_for_click = cx
        .update(|cx| {
            handle.update(cx, |view, window, cx| {
                view.release_trigger(selects, window, cx)
            })
        })
        .unwrap_or(false);
    let Some(click) = ring.click.take().filter(|_| open_for_click) else {
        return;
    };
    let session_id = ring.session_id;
    let left = DISPLAY_LIFETIME.saturating_sub(ring.opened_at.elapsed());
    if let Some(moved) =
        cx.update(|cx| move_to_click_window(handle, click, commands, session_id, left, cx))
    {
        ring.handle = moved;
    }
}

#[cfg(test)]
mod tests;
