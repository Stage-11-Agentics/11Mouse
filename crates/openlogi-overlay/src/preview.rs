//! Development-only static ring for screenshots (`--features ring-preview`).
//!
//! `OPENLOGI_RING_PREVIEW=default|c11` opens one sample ring (`default` holds
//! everyday browser actions) at a fixed spot on
//! the primary display, with no agent and no IPC. `OPENLOGI_RING_PREVIEW_HOVER`
//! names a slot (or `Center`) to draw as hovered, `OPENLOGI_RING_PREVIEW_EMPTY`
//! a slot to leave empty, `OPENLOGI_RING_PREVIEW_HELD=1` draws the trigger as
//! held (a hovered slot then draws pressed), `OPENLOGI_RING_PREVIEW_APPEARANCE`
//! `light` or `dark` overrides the system appearance, and
//! `OPENLOGI_RING_PREVIEW_AT=x,y` moves the window.
//!
//! `OPENLOGI_RING_PREVIEW_ROSE=1` draws the rose instead, in a
//! window of `OPENLOGI_RING_PREVIEW_SIZE=w,h` that stands in for the display,
//! pressed at `OPENLOGI_RING_PREVIEW_PRESS=x,y` within it, with the pointer at
//! `OPENLOGI_RING_PREVIEW_POINTER=dx,dy` from the press point (the line and
//! the slot it arms), having passed `OPENLOGI_RING_PREVIEW_VIA=dx,dy` on the
//! way when set (a hold that left the hub). `OPENLOGI_RING_PREVIEW_CLICK=1` draws the rose left
//! open for a click instead, with the hovered wedge lit; a hover name ending
//! in `+` (`BottomRight+`) names that slot's far slot.
//! `OPENLOGI_RING_PREVIEW_FAR=1` gives the rose the sample's far row. The
//! default sample's: New window beyond New Tab (TopRight), Close window beyond
//! Close Tab (BottomLeft), History beyond Browser Back (TopLeft).
//!
//! `OPENLOGI_RING_PREVIEW_PNG=<path>` never shows the window: it draws one
//! frame offscreen, writes it to `<path>` with its alpha (just the ring's own
//! pixels, nothing behind it), and quits. No screen-recording access needed.

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{AppContext as _, Bounds, Size, WindowBounds, WindowOptions, point, px};
use openlogi_core::binding::{
    Action, ActionRingIcon, ActionRingLook, ActionRingSlot, DEFAULT_ROSE_BREAK_AT,
    DEFAULT_ROSE_FAR_AT, DEFAULT_ROSE_LEAN,
};
use openlogi_ipc::{ActionRingInvocation, ActionRingPresentation, RingPick};
use tokio::sync::mpsc;

use crate::ring::{RingView, RoseFrame, WINDOW_SIZE, ring_window_options};
use crate::rose::Rose;
use crate::session::ClickAwaySession;

fn slot_named(name: &str) -> Option<ActionRingSlot> {
    ActionRingSlot::ALL
        .into_iter()
        .find(|slot| format!("{slot:?}").eq_ignore_ascii_case(name))
}

/// A slot by name, or its far slot when the name ends in `+`.
fn pick_named(name: &str) -> Option<RingPick> {
    match name.strip_suffix('+') {
        Some(slot) => slot_named(slot).map(RingPick::far),
        None => slot_named(name).map(RingPick::near),
    }
}

/// The sample's far row: each far slot is a bigger form of the slot before it.
fn far_row(which: &str) -> BTreeMap<ActionRingSlot, ActionRingPresentation> {
    use ActionRingSlot as S;
    if which != "c11" {
        return BTreeMap::from([
            (S::TopRight, custom("New window", ActionRingIcon::Layers)),
            (S::BottomLeft, custom("Close window", ActionRingIcon::Ban)),
            (S::TopLeft, custom("History", ActionRingIcon::Book)),
        ]);
    }
    BTreeMap::from([
        (S::TopLeft, custom("Workspace ↑", ActionRingIcon::ArrowUp)),
        (
            S::BottomLeft,
            custom("Workspace ↓", ActionRingIcon::ArrowDown),
        ),
        (S::BottomRight, custom("Return", ActionRingIcon::SelectAll)),
    ])
}

/// The rose at the stock distances, with room for a far row when `far`.
fn stock_rose(far: bool) -> Rose {
    let rose = Rose::new(DEFAULT_ROSE_LEAN, Some(DEFAULT_ROSE_BREAK_AT));
    if far {
        rose.with_far_row(DEFAULT_ROSE_FAR_AT)
    } else {
        rose
    }
}

fn pair(name: &str) -> Option<(f32, f32)> {
    let value = std::env::var(name).ok()?;
    let (x, y) = value.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

fn stock(action: &Action) -> ActionRingPresentation {
    ActionRingPresentation {
        label: action.label(),
        literal: false,
        icon: ActionRingIcon::for_action(action),
    }
}

fn custom(label: &str, icon: ActionRingIcon) -> ActionRingPresentation {
    ActionRingPresentation {
        label: label.to_string(),
        literal: true,
        icon,
    }
}

fn sample(which: &str) -> BTreeMap<ActionRingSlot, ActionRingPresentation> {
    use ActionRingSlot as S;
    let mut slots = BTreeMap::new();
    if which == "c11" {
        slots.insert(S::Top, custom("Workspace up", ActionRingIcon::ArrowUp));
        slots.insert(S::TopRight, custom("MouthKeys", ActionRingIcon::Keyboard));
        slots.insert(S::Right, custom("Tab right", ActionRingIcon::NextTab));
        slots.insert(S::BottomRight, custom("Return", ActionRingIcon::ArrowDown));
        slots.insert(
            S::Bottom,
            custom("Workspace down", ActionRingIcon::ArrowDown),
        );
        slots.insert(
            S::BottomLeft,
            custom("Go to waiting", ActionRingIcon::Search),
        );
        slots.insert(S::Left, custom("Tab left", ActionRingIcon::PreviousTab));
        slots.insert(S::TopLeft, custom("New agent", ActionRingIcon::Terminal));
    } else {
        // Each pair sits on opposite sides of the ring.
        slots.insert(S::TopRight, stock(&Action::NewTab));
        slots.insert(S::BottomLeft, stock(&Action::CloseTab));
        slots.insert(S::Left, stock(&Action::PrevTab));
        slots.insert(S::Right, stock(&Action::NextTab));
        slots.insert(S::TopLeft, stock(&Action::BrowserBack));
        slots.insert(S::BottomRight, stock(&Action::BrowserForward));
        slots.insert(S::Top, stock(&Action::ReloadPage));
        slots.insert(S::Bottom, stock(&Action::ReopenTab));
    }
    slots
}

/// Draw `window` once, offscreen, write the frame to `path`, and quit. Waits a
/// moment first so slot images (loaded off the main thread) are in the frame.
fn write_png(window: gpui::AnyWindowHandle, path: String, cx: &mut gpui::App) {
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(400))
            .await;
        for _ in 0..2 {
            let _ = window.update(cx, |_, window, cx| window.draw(cx).clear(cx));
            cx.background_executor()
                .timer(std::time::Duration::from_millis(150))
                .await;
        }
        let written = window.update(cx, |_, window, cx| {
            let frame = window.draw(cx);
            let image = window.render_to_image();
            frame.clear(cx);
            image
        });
        match written {
            Ok(Ok(image)) => match image.save(&path) {
                Ok(()) => eprintln!("wrote {path}"),
                Err(error) => eprintln!("could not write {path}: {error}"),
            },
            Ok(Err(error)) => eprintln!("could not render the preview: {error}"),
            Err(error) => eprintln!("the preview window is gone: {error}"),
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

pub(crate) fn run(which: &str) {
    let hover = std::env::var("OPENLOGI_RING_PREVIEW_HOVER").unwrap_or_default();
    let empty = std::env::var("OPENLOGI_RING_PREVIEW_EMPTY").unwrap_or_default();
    let at = std::env::var("OPENLOGI_RING_PREVIEW_AT").unwrap_or_default();
    let held = std::env::var("OPENLOGI_RING_PREVIEW_HELD").is_ok_and(|value| value == "1");
    let appearance = match std::env::var("OPENLOGI_RING_PREVIEW_APPEARANCE").as_deref() {
        Ok("light") => Some(gpui::WindowAppearance::Light),
        Ok("dark") => Some(gpui::WindowAppearance::Dark),
        _ => None,
    };
    let (x, y) = at
        .split_once(',')
        .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)))
        .unwrap_or((40.0_f32, 80.0_f32));

    let mut slots = sample(which);
    if let Some(slot) = slot_named(&empty) {
        slots.remove(&slot);
    }
    let rose = std::env::var("OPENLOGI_RING_PREVIEW_ROSE").is_ok_and(|value| value == "1");
    let click = std::env::var("OPENLOGI_RING_PREVIEW_CLICK").is_ok_and(|value| value == "1");
    let far = rose && std::env::var("OPENLOGI_RING_PREVIEW_FAR").is_ok_and(|value| value == "1");
    let (width, height) = if rose {
        pair("OPENLOGI_RING_PREVIEW_SIZE").unwrap_or((560.0, 380.0))
    } else {
        (WINDOW_SIZE, WINDOW_SIZE)
    };
    let rose = rose.then(|| RoseFrame {
        rose: stock_rose(far),
        display_origin: (f64::from(x), f64::from(y)),
        display_size: (width, height),
        press: pair("OPENLOGI_RING_PREVIEW_PRESS").unwrap_or((150.0, 150.0)),
        window_at: (0.0, 0.0),
        tracing: true,
    });
    let pointer = pair("OPENLOGI_RING_PREVIEW_POINTER");
    let via = pair("OPENLOGI_RING_PREVIEW_VIA");
    let png = std::env::var("OPENLOGI_RING_PREVIEW_PNG")
        .ok()
        .filter(|path| !path.is_empty());
    let invocation = ActionRingInvocation {
        session_id: 1,
        slots,
        language: None,
        trigger_released: false,
        release_selects: false,
        look: rose.map_or(ActionRingLook::Keypad, |_| ActionRingLook::Rose {
            lean: DEFAULT_ROSE_LEAN,
            break_at: Some(DEFAULT_ROSE_BREAK_AT),
            far_at: DEFAULT_ROSE_FAR_AT,
        }),
        far: if far { far_row(which) } else { BTreeMap::new() },
    };

    let app = gpui_platform::application().with_assets(openlogi_ui::action_icons::ActionIcons);
    app.run(move |cx| {
        crate::platform::configure_application();
        let (commands, receiver) = mpsc::unbounded_channel();
        std::mem::forget(receiver);
        let live = Arc::new(ClickAwaySession::new());
        let bounds = Bounds::new(point(px(x), px(y)), Size::new(px(width), px(height)));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id: cx.primary_display().map(|display| display.id()),
            show: png.is_none(),
            ..ring_window_options()
        };
        let opened = cx.open_window(options, |_, cx| {
            cx.new(|_| {
                let mut view = RingView::new(invocation, commands, &live);
                if let Some(frame) = rose {
                    view = view.rose(Some(frame));
                    if let Some(offset) = pointer {
                        view = view.preview_pointer(via, offset);
                    }
                    if click {
                        view = view.preview_rose_click(
                            pick_named(&hover),
                            hover.eq_ignore_ascii_case("center"),
                        );
                    }
                }
                if held {
                    view = view.preview_held();
                }
                if let Some(appearance) = appearance {
                    view = view.preview_appearance(appearance);
                }
                if hover.eq_ignore_ascii_case("center") {
                    view.preview_cancel_hovered()
                } else {
                    view.preview_hovered(slot_named(&hover))
                }
            })
        });
        match (opened, png) {
            (Ok(handle), Some(path)) => write_png(handle.into(), path, cx),
            (Ok(_), None) => crate::platform::configure_windows(),
            (Err(error), _) => eprintln!("could not open the preview window: {error}"),
        }
    });
}
