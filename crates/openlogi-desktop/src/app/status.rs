//! Whole-window and contextual chrome for the agent-connection lifecycle: the
//! pre-connection / unreachable / outdated-build frames rendered in place of
//! the real UI, and an attention bar shown only when action is required.
//!
//! Datasheet Mono draws these as empty-state sheets: a faint grid with one
//! ruled card on top, the state named by a square and a word. Nothing here
//! animates. A busy state is a static orange square beside its word, so a
//! frame that stays up for minutes never pins the render loop.

use gpui::{
    AnyElement, App, Bounds, Div, IntoElement, ParentElement, SharedString, Styled, canvas, div,
    fill, point, prelude::FluentBuilder as _, px, size,
};
use gpui_component::{h_flex, v_flex};

use super::permission_gate::PermissionGate;
use super::widgets::{outline_button, primary_button};
use crate::app::menu::OpenConfigFolder;
use crate::ui::dsm;
use crate::ui::theme::{self, ContentWidth, FOOTER_H, Palette, StatusMark, Typography as _};

/// Pitch of the faint grid behind an empty-state card.
const GRID_STEP: f32 = 24.;
/// Inset of an empty-state card's content from its 1 px edge.
const CARD_PAD: f32 = 24.;

/// The faint grid an empty state sits on: 1 px hairlines every
/// [`GRID_STEP`], snapped to whole points, painted behind the content. Pure
/// paint, so it never takes the pointer.
pub(super) fn faint_grid(pal: Palette) -> impl IntoElement {
    let line = pal.rule_soft;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let left = f32::from(bounds.origin.x).round();
            let top = f32::from(bounds.origin.y).round();
            let width = f32::from(bounds.size.width);
            let height = f32::from(bounds.size.height);
            let mut x = GRID_STEP;
            while x < width {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(px(left + x), px(top)),
                        size: size(px(1.), px(height)),
                    },
                    line,
                ));
                x += GRID_STEP;
            }
            let mut y = GRID_STEP;
            while y < height {
                window.paint_quad(fill(
                    Bounds {
                        origin: point(px(left), px(top + y)),
                        size: size(px(width), px(1.)),
                    },
                    line,
                ));
                y += GRID_STEP;
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// An empty-state sheet: the faint grid with a ruled card centred on it. The
/// card opens with the state as a square and a word, then the headline, then
/// `body` (captions, actions). Callers size the frame (`size_full` for a
/// whole window, `flex_1` inside a screen).
pub(super) fn notice_frame(
    mark: StatusMark,
    word: SharedString,
    headline: SharedString,
    body: impl IntoElement,
    pal: Palette,
) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .p_8()
        .bg(pal.page)
        .child(faint_grid(pal))
        .child(
            v_flex()
                .relative()
                .w_full()
                .max_w(ContentWidth::Small.rems())
                .border_1()
                .border_color(pal.border)
                .bg(pal.page)
                .p(px(CARD_PAD))
                .gap(px(12.))
                .child(dsm::status(mark, word, pal))
                .child(
                    div()
                        .text_title()
                        .text_color(pal.text_primary)
                        .child(headline),
                )
                .child(body),
        )
}

/// The quiet "still working" body shared by the pre-connection frame and the
/// scanning state, so the two loading phases render as one continuous frame
/// with only the word changing: a static orange square beside the caption in
/// mono. Both loading states are bounded — the connecting frame downgrades to
/// [`unreachable_body`] when no snapshot arrives, and scanning ends with the
/// agent reporting `Ready` or `Unavailable`.
pub(super) fn loading_body(caption: SharedString, cx: &App) -> Div {
    let pal = theme::palette(cx);
    v_flex()
        .items_center()
        .justify_center()
        .bg(pal.page)
        .child(dsm::status(StatusMark::Live, caption, pal))
}

/// A connection-problem frame: the state word, a headline, a muted caption
/// and an optional row of actions. Static: these frames can stay up
/// indefinitely.
pub(super) fn notice_body(
    word: SharedString,
    headline: SharedString,
    caption: SharedString,
    actions: Option<AnyElement>,
    cx: &App,
) -> Div {
    let pal = theme::palette(cx);
    notice_frame(
        StatusMark::Live,
        word,
        headline,
        v_flex()
            .gap(px(16.))
            .child(
                div()
                    .max_w(ContentWidth::Narrow.rems())
                    .text_body()
                    .text_color(pal.text_muted)
                    .child(caption),
            )
            .when_some(actions, |body, actions| {
                body.child(h_flex().gap(px(12.)).child(actions))
            }),
        pal,
    )
}

/// Whole-window placeholder shown from window-open until the agent's first
/// IPC snapshot lands — normally a fraction of a second. Deliberately
/// neutral: no chrome, no claims about permissions or devices. If the agent
/// stays unreachable, the IPC client downgrades the link and
/// [`unreachable_body`] replaces this frame.
pub(super) fn connecting_body(cx: &App) -> Div {
    loading_body(tr!("agent.connecting_to_the_background_service"), cx).size_full()
}

/// Whole-window frame once the agent has been unreachable well past startup:
/// a busy mark would be a lie at this point. Polling (and the spawn retry)
/// keeps running underneath, and the first snapshot swaps the real UI back in.
pub(super) fn unreachable_body(cx: &App) -> Div {
    notice_body(
        tr!("agent.unreachable"),
        tr!("agent.cant_reach_the_background_service"),
        tr!("agent.agent_connection_retry"),
        None,
        cx,
    )
    .size_full()
}

/// Whole-window frame when the *agent* answered with a newer IPC protocol
/// than this process speaks: the app bundle was updated while this window
/// stayed open, and only a relaunch loads the new GUI. Without this frame the
/// window would keep showing live-looking but frozen state.
pub(super) fn outdated_gui_body(cx: &App) -> Div {
    let pal = theme::palette(cx);
    notice_body(
        tr!("common.action_required"),
        tr!("agent.openlogi_was_updated"),
        tr!("agent.updated_window_requires_relaunch"),
        Some(
            primary_button(
                "relaunch-gui",
                tr!("agent.relaunch_openlogi"),
                pal,
                |_, _, cx| {
                    cx.restart();
                },
            )
            .into_any_element(),
        ),
        cx,
    )
    .size_full()
}

/// Fail-closed frame for config load/save/conflict/reload failures.
pub(super) fn config_issue_body(message: SharedString, cx: &App) -> Div {
    let pal = theme::palette(cx);
    notice_body(
        tr!("common.action_required"),
        tr!("device.configuration"),
        message,
        Some(
            h_flex()
                .gap(px(12.))
                .child(outline_button(
                    "open-config-folder",
                    tr!("app.open_configuration_folder"),
                    pal,
                    |_, _, cx| cx.dispatch_action(&OpenConfigFolder),
                ))
                .child(primary_button(
                    "restart-after-config-error",
                    tr!("agent.relaunch_openlogi"),
                    pal,
                    |_, _, cx| cx.restart(),
                ))
                .into_any_element(),
        ),
        cx,
    )
    .size_full()
}

/// Contextual attention bar. Normal operation has no footer; this row appears
/// only after the user dismissed the permission gate while `gate`'s permission
/// is still missing.
pub(super) fn attention_footer(gate: PermissionGate, cx: &App) -> impl IntoElement {
    let pal = theme::palette(cx);
    h_flex()
        .h(px(FOOTER_H))
        .flex_shrink_0()
        .w_full()
        .px_5()
        .items_center()
        .border_t_1()
        .border_color(pal.border)
        .child(permission_status(gate, pal))
}

/// Permission affordance that requests the grant on click (see
/// [`PermissionGate::request`]). The one thing on screen that needs the user,
/// so its square is orange.
#[cfg(target_os = "macos")]
fn permission_status(gate: PermissionGate, pal: Palette) -> impl IntoElement {
    // Scoped here rather than at module level: these traits' only user is this
    // macOS-gated affordance (`.focus_visible()` + `.on_click()`), so an
    // ungated import would be unused — and a hard error under `-D warnings` —
    // on Linux/Windows.
    use gpui::InteractiveElement as _;
    use gpui_base::Button as BaseButton;

    let label = match gate {
        PermissionGate::Accessibility => {
            tr!("permissions.accessibility_not_granted_click_to_grant")
        }
        PermissionGate::InputMonitoring => gate.headline(),
    };
    dsm::bracketed(
        "footer-permission",
        pal,
        BaseButton::new("footer-permission")
            .accessibility_label(label.clone())
            .h(px(24.))
            .px_1()
            .border_1()
            .border_color(gpui::transparent_black())
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(pal.ink))
            .child(dsm::status(StatusMark::Live, label, pal))
            .on_click(move |_, _, cx| gate.request(cx)),
    )
}

#[cfg(not(target_os = "macos"))]
fn permission_status(_gate: PermissionGate, _pal: Palette) -> impl IntoElement {
    div()
}
