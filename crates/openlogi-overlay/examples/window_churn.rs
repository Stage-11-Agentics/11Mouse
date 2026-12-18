//! Leak check for ring windows: opens and removes `ROUNDS` small transparent
//! pop-up windows with the ring's window options, then prints this process's
//! pid and waits so an outside `heap <pid>` can count what survived. Every
//! closed window should leave no `GPUIView` or `CAMetalLayer` behind.
//!
//! `cargo build --release -p openlogi-overlay --example window_churn`, then
//! `fork/preview/window-churn.sh` (prints `GPUIView=<n> CAMetalLayer=<n>`).
//! Exits by itself after 30 s.

use std::time::Duration;

use gpui::{
    AppContext as _, Bounds, Context, IntoElement, Render, Window, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, div, point, px, size,
};

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(0.0), px(0.0)),
            size: size(px(8.0), px(8.0)),
        })),
        titlebar: None,
        focus: false,
        show: true,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..WindowOptions::default()
    }
}

fn main() {
    let rounds: usize = std::env::args()
        .nth(1)
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(20);
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(30));
        std::process::exit(2);
    });
    gpui_platform::application().run(move |cx| {
        cx.spawn(async move |cx| {
            for _ in 0..rounds {
                let handle = cx.update(|cx| cx.open_window(options(), |_, cx| cx.new(|_| Blank)));
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                if let Ok(handle) = handle {
                    cx.update(|cx| {
                        let _ = handle.update(cx, |_, window, _| window.remove_window());
                    });
                }
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
            }
            println!("READY {}", std::process::id());
        })
        .detach();
    });
}
