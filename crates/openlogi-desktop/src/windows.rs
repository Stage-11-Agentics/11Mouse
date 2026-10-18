//! Application windows — the main window plus the auxiliary ones (Settings,
//! Add Device, …) — and a registry that keeps each one a singleton. About and
//! Updates are pages inside Settings, not their own windows.
//!
//! macOS apps open exactly one Settings window: re-triggering the menu item, ⌘,
//! or a footer link focuses the existing window rather than stacking a second
//! copy. [`WindowRegistry`] holds the live [`WindowHandle`] per slot;
//! [`open_or_focus`] activates it when still open, otherwise opens a fresh one
//! wired for per-window light/dark tracking via
//! [`crate::ui::theme::apply_from_settings`].

pub mod add_device;
pub mod main_window;
pub mod settings;
pub mod update_consent;

use std::rc::Rc;

use crate::ui::dsm;
use crate::ui::theme::{self, Typography as _};
use gpui::{
    App, AppContext as _, Bounds, ClickEvent, Context, ElementId, FontWeight, Global,
    InteractiveElement, Interactivity, IntoElement, ParentElement as _, Pixels, Render, RenderOnce,
    SharedString, Size, StatefulInteractiveElement as _, Styled as _, Subscription,
    TitlebarOptions, Window, WindowBounds, WindowHandle, WindowOptions, div,
    prelude::FluentBuilder as _, px,
};
use gpui_base::Button as BaseButton;
use gpui_component::{ActiveTheme as _, Root, TitleBar};
use openlogi_core::brand::APP_ID;
use tracing::warn;

/// The environment variable a screenshot run sets to open one screen once the
/// app is up: `settings:<page>` opens the Settings window at that page
/// ([`settings::preview_page`]); `device:` specs belong to the main window.
/// Any other value is ignored.
pub(crate) const PREVIEW_OPEN_ENV: &str = "OPENLOGI_PREVIEW_OPEN";

/// One live handle per auxiliary window, stored as a GPUI global so the menu
/// actions and footer links can find an already-open window and focus it.
#[derive(Default)]
pub struct WindowRegistry {
    /// The primary app window. Held so the dock-icon reopen handler can bring
    /// it back after the user closes it while the app keeps running in the
    /// background (mouse hook + watchers).
    pub main: Option<WindowHandle<Root>>,
    pub settings: Option<WindowHandle<Root>>,
    pub add_device: Option<WindowHandle<Root>>,
    pub update_consent: Option<WindowHandle<Root>>,
}

impl Global for WindowRegistry {}

/// Titlebar options for an app window.
///
/// On Linux this returns transparent options so the view can draw a client-side
/// [`TitleBar`] (see [`aux_title_bar`]); the compositor declines server-side
/// decorations there and gpui's client-side fallback is otherwise unpainted,
/// leaving the window with no titlebar or controls. On macOS / Windows it keeps
/// the native titlebar carrying `title`, unchanged.
pub fn titlebar_options(title: impl Into<SharedString>) -> TitlebarOptions {
    if cfg!(target_os = "linux") {
        TitleBar::title_bar_options()
    } else {
        TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: false,
            traffic_light_position: None,
        }
    }
}

/// Client-side window titlebar for auxiliary windows: window controls
/// (minimize / maximize / close on Linux + Windows), the drag region, and the
/// window `title` centred. Each auxiliary view renders this as the top of its
/// layout so the window has a titlebar and controls on Linux, where the
/// compositor declines server-side decorations and gpui's client-side fallback
/// is otherwise unpainted. On macOS the widget reserves the traffic-light space.
pub fn aux_title_bar(title: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    let title = title.into();
    TitleBar::new().child(
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .text_placard()
            .text_color(cx.theme().muted_foreground)
            .child(title.to_uppercase()),
    )
}

/// Restamp the native titles of the open auxiliary windows after a live
/// language switch. The Linux client-side titlebar re-renders with the window
/// refresh, but the macOS / Windows native titlebar keeps the string stamped
/// at open. The main and update-consent windows are titled with the product
/// name, which never changes.
pub fn retitle_open(cx: &mut App) {
    let registry = cx.default_global::<WindowRegistry>();
    let retitles = [
        (registry.settings, settings::window_title()),
        (registry.add_device, add_device::window_title()),
    ];
    for (handle, title) in retitles {
        if let Some(handle) = handle {
            let _ = handle.update(cx, |_, window, _| window.set_window_title(&title));
        }
    }
}

/// Implemented by every auxiliary root view so [`open_or_focus`] can hand it
/// the appearance observer to hold onto — dropping the [`Subscription`] would
/// detach the OS light/dark tracking and leave the window stuck on one theme.
pub trait AuxWindow: Render + Sized {
    fn set_appearance_obs(&mut self, sub: Subscription);
}

/// Focus the window stored in `slot` if it's still open, otherwise open a new
/// one and record its handle.
///
/// `build_view` constructs the root view inside the freshly opened window; the
/// helper wraps it in [`Root`], installs the same OS-appearance observer the
/// main window uses, and stores the handle so the next call focuses instead of
/// duplicating.
pub fn open_or_focus<V: AuxWindow + 'static>(
    slot: impl Fn(&mut WindowRegistry) -> &mut Option<WindowHandle<Root>>,
    title: impl Into<SharedString>,
    size: Size<Pixels>,
    build_view: impl FnOnce(&mut gpui::Window, &mut Context<V>) -> V + 'static,
    cx: &mut App,
) {
    let title = title.into();

    // Already open? Focus it and bail. A closed window leaves a stale handle
    // whose `update` errors, falling through to a fresh open.
    let existing = *slot(cx.default_global::<WindowRegistry>());
    if let Some(handle) = existing
        && handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    {
        return;
    }

    let bounds = Bounds::centered(None, size, cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        // Aux windows are fixed-content dialogs authored for `size`; that
        // makes it the floor too, the way the main window sets one in
        // `main_window_options` — below it rows clip their trailing controls.
        window_min_size: Some(size),
        // Same identity as the main window (see `main_window`): a Wayland
        // app_id that doesn't match the desktop file's `StartupWMClass` leaves
        // the window ungrouped under the launcher icon and unrecognized by our
        // own `gnome_shell` frontmost backend.
        app_id: Some(APP_ID.into()),
        titlebar: Some(titlebar_options(title.clone())),
        ..WindowOptions::default()
    };

    let opened = cx.open_window(options, |window, cx| {
        crate::ui::theme::apply_from_settings(Some(window), cx);
        let view = cx.new(|cx| build_view(window, cx));
        let appearance_obs = window.observe_window_appearance(|window, cx| {
            crate::ui::theme::apply_from_settings(Some(window), cx);
        });
        view.update(cx, |v, _| v.set_appearance_obs(appearance_obs));
        cx.new(|cx| Root::new(view, window, cx).bg(cx.theme().background))
    });

    match opened {
        Ok(handle) => {
            let _ = handle.update(cx, |_, window, _| {
                window.activate_window();
                window.set_window_title(&title);
            });
            *slot(cx.default_global::<WindowRegistry>()) = Some(handle);
        }
        Err(e) => warn!(error = %e, title = %title, "could not open auxiliary window"),
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A Datasheet Mono button for the Settings sheets and the auxiliary windows:
/// square, a 1 px edge, the label in the grotesk. [`Self::primary`] inverts it
/// (the screen's one move); [`Self::external`] sets the label as a mono
/// placard with a `↗`, for links that leave the app.
///
/// Hover draws brackets outside the corners and nothing else; mouse-down dims
/// the label; keyboard focus is a 1 px ink edge. A disabled button cannot be
/// clicked, so it takes no brackets.
#[derive(IntoElement)]
pub(crate) struct SheetButton {
    id: ElementId,
    base: BaseButton,
    label: SharedString,
    primary: bool,
    external: bool,
    disabled: bool,
    min_width: Option<Pixels>,
    on_click: Option<ClickHandler>,
}

impl SheetButton {
    pub(crate) fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let id = id.into();
        Self {
            base: BaseButton::new(id.clone()),
            id,
            label: label.into(),
            primary: false,
            external: false,
            disabled: false,
            min_width: None,
            on_click: None,
        }
    }

    /// The screen's primary action: inverted, ink fill and sheet-coloured text.
    #[must_use]
    pub(crate) fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    /// A link out of the app: mono uppercase label with a trailing `↗`.
    #[must_use]
    pub(crate) fn external(mut self) -> Self {
        self.external = true;
        self
    }

    #[must_use]
    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reserve a width for labels that swap ("Copy" / "Copied!"), so the
    /// button never resizes when its text changes.
    #[must_use]
    pub(crate) fn min_w(mut self, width: Pixels) -> Self {
        self.min_width = Some(width);
        self
    }

    #[must_use]
    pub(crate) fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl InteractiveElement for SheetButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.base.interactivity()
    }
}

impl RenderOnce for SheetButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        let (fill, ink, edge, focus_edge) = if self.primary {
            (pal.inv_bg, pal.inv_fg, pal.inv_bg, pal.inv_fg)
        } else {
            (pal.page, pal.text_primary, pal.border, pal.ink)
        };
        let label: SharedString = if self.external {
            format!("{} \u{2197}", self.label.to_uppercase()).into()
        } else {
            self.label.clone()
        };
        let disabled = self.disabled;
        let external = self.external;
        let button = self
            .base
            .accessibility_label(self.label)
            .disabled(disabled)
            .flex_none()
            .h(px(theme::CONTROL_H))
            .px(px(14.))
            .when_some(self.min_width, |button, width| button.min_w(width))
            .border_1()
            .border_color(edge)
            .bg(fill)
            .text_color(ink)
            .map(|button| {
                if external {
                    button.text_placard()
                } else {
                    button.text_caption().font_weight(FontWeight::MEDIUM)
                }
            })
            .whitespace_nowrap()
            .when(disabled, |button| button.opacity(0.45))
            .when(!disabled, |button| {
                button.cursor_pointer().active(|style| style.opacity(0.55))
            })
            .focus_visible(move |style| style.border_color(focus_edge))
            .child(label)
            .when_some(self.on_click, |button, handler| {
                button.on_click(move |event, window, cx| handler(event, window, cx))
            });
        if disabled {
            div().flex().flex_none().child(button)
        } else {
            dsm::bracketed(format!("sheet-button:{:?}", self.id), pal, button).flex_none()
        }
    }
}
