//! GPUI placement on macOS and Linux.

use gpui::{Bounds, DisplayId, Pixels, Point, Size, WindowBounds, WindowOptions, point, px};
use openlogi_core::binding::ActionRingLook;
use openlogi_ipc::ActionRingInvocation;

use crate::ring::{RoseFrame, WINDOW_SIZE, clamp_window_origin, ring_window_options};
use crate::rose::{Pt, Rect, Rose, window_on_display};

/// Captured placement for one invocation, before its window is opened.
pub(crate) struct RingPlacement {
    display_id: Option<DisplayId>,
    bounds: Bounds<Pixels>,
    /// Global top-left of the window in the cursor's coordinate space, when the
    /// native display lookup succeeded.
    global_origin: Option<(f64, f64)>,
    /// The cursor's display and the cursor on it, when the native lookup
    /// succeeded: what a rose needs to cover the display and draw its line.
    native: Option<NativeDisplay>,
    /// Set when this ring is drawn as a rose.
    rose: Option<RoseFrame>,
}

#[derive(Clone, Copy)]
struct NativeDisplay {
    /// Global top-left of the display.
    origin: (f64, f64),
    size: Pt,
    /// The cursor, display-local.
    cursor: Pt,
}

impl RingPlacement {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "native cursor coordinates are screen-sized and exactly usable as GPUI f32 pixels"
    )]
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the Windows placement capture is fallible"
    )]
    pub(crate) fn capture(cx: &mut gpui::App) -> anyhow::Result<Self> {
        let cursor = openlogi_hook::cursor_position();
        let size = Size::new(px(WINDOW_SIZE), px(WINDOW_SIZE));
        // macOS GPUI bounds are display-relative; translate the global cursor
        // into the native display's space before clamping.
        let native_display = cursor
            .as_ref()
            .and_then(|cursor| super::display_containing(cursor.x, cursor.y));
        let display_origin = native_display.as_ref().map(|display| display.origin);
        let native = cursor
            .as_ref()
            .zip(native_display.as_ref())
            .map(|(cursor, display)| NativeDisplay {
                origin: display.origin,
                size: (display.size.0 as f32, display.size.1 as f32),
                cursor: (
                    (cursor.x - display.origin.0) as f32,
                    (cursor.y - display.origin.1) as f32,
                ),
            });
        let (display_id, center, display_bounds) =
            if let (Some(cursor), Some(display)) = (&cursor, native_display) {
                (
                    Some(gpui::DisplayId::from(display.id)),
                    point(
                        px((cursor.x - display.origin.0) as f32),
                        px((cursor.y - display.origin.1) as f32),
                    ),
                    Some(Bounds::new(
                        Point::default(),
                        Size::new(px(display.size.0 as f32), px(display.size.1 as f32)),
                    )),
                )
            } else {
                // Linux, or a failed macOS lookup: preserve the GPUI fallback.
                let cursor_point = cursor
                    .as_ref()
                    .map(|cursor| point(px(cursor.x as f32), px(cursor.y as f32)));
                let display = cursor_point
                    .and_then(|cursor| {
                        cx.displays()
                            .into_iter()
                            .find(|display| display.bounds().contains(&cursor))
                    })
                    .or_else(|| cx.primary_display());
                let center = cursor_point
                    .or_else(|| display.as_ref().map(|display| display.bounds().center()))
                    .unwrap_or_default();
                let bounds = display.as_ref().map(|display| display.bounds());
                (display.map(|display| display.id()), center, bounds)
            };
        let desired_origin = point(center.x - size.width / 2.0, center.y - size.height / 2.0);
        let origin = display_bounds.map_or(desired_origin, |display_bounds| {
            clamp_window_origin(desired_origin, size, display_bounds)
        });
        let global_origin = display_origin.filter(|_| cursor.is_some()).map(|(x, y)| {
            (
                x + f64::from(origin.x / px(1.0)),
                y + f64::from(origin.y / px(1.0)),
            )
        });
        Ok(Self {
            bounds: Bounds::new(origin, size),
            display_id,
            global_origin,
            native,
            rose: None,
        })
    }

    /// Re-shape the placement for the look `invocation` asks for. A rose
    /// whose trigger is still down covers the cursor's whole display; one
    /// already released covers just the rose, and its far row when it has
    /// far slots. Without a native display the ring stays the keypad, because
    /// a rose needs to know the display it draws its line on.
    #[must_use]
    pub(crate) fn for_ring(self, invocation: &ActionRingInvocation) -> Self {
        match invocation.look {
            ActionRingLook::Rose {
                lean,
                break_at,
                far_at,
            } => {
                let rose = Rose::new(lean, break_at);
                let rose = if invocation.far.is_empty() {
                    rose
                } else {
                    rose.with_far_row(far_at)
                };
                self.for_rose(rose, !invocation.trigger_released)
            }
            ActionRingLook::Keypad => self,
        }
    }

    /// Where a tracing rose's click window goes once its trigger comes up
    /// with nothing armed: the window a tap would have opened, on the same
    /// display and around the same press point. `None` for anything else.
    #[must_use]
    pub(crate) fn for_click(&self) -> Option<Self> {
        let rose = self.rose.filter(|rose| rose.tracing)?;
        let keypad = Self {
            display_id: self.display_id,
            bounds: self.bounds,
            global_origin: self.global_origin,
            native: self.native,
            rose: None,
        };
        Some(keypad.for_rose(rose.rose, false))
    }

    fn for_rose(mut self, rose: Rose, tracing: bool) -> Self {
        let Some(native) = self.native else {
            return self;
        };
        let window = if tracing {
            Rect::new(0.0, 0.0, native.size.0, native.size.1)
        } else {
            window_on_display(
                rose.click_window(),
                rose.centre_on(native.cursor, native.size),
                native.size,
            )
        };
        self.bounds = Bounds::new(
            point(px(window.left), px(window.top)),
            Size::new(px(window.width), px(window.height)),
        );
        self.global_origin = Some((
            native.origin.0 + f64::from(window.left),
            native.origin.1 + f64::from(window.top),
        ));
        self.rose = Some(RoseFrame {
            rose,
            display_origin: native.origin,
            display_size: native.size,
            press: native.cursor,
            window_at: (window.left, window.top),
            tracing,
        });
        self
    }

    /// What a rose needs to draw itself, when this ring is one.
    pub(crate) const fn rose_frame(&self) -> Option<RoseFrame> {
        self.rose
    }

    /// Global top-left of the ring window, in the coordinate space of
    /// [`openlogi_hook::cursor_position`], or `None` when it is unknown.
    pub(crate) const fn global_origin(&self) -> Option<(f64, f64)> {
        self.global_origin
    }

    pub(crate) fn window_options(&self) -> WindowOptions {
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(self.bounds)),
            display_id: self.display_id,
            ..ring_window_options()
        }
    }

    pub(crate) fn show(self, window: &mut gpui::Window) -> anyhow::Result<()> {
        super::configure_windows();
        // A display-wide window that took clicks would swallow the first one
        // anywhere on the display: refuse to show it instead.
        if self.rose.is_some_and(|rose| rose.tracing) && !super::let_clicks_through(window) {
            anyhow::bail!("could not let clicks through the rose's display-wide window");
        }
        Ok(())
    }
}
