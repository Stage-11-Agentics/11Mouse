//! The "Add device" window — drives a wireless pairing session.
//!
//! Pairing runs in the **agent** (it owns device I/O, so it opens the receiver,
//! not the GUI). This window is a thin state machine that talks to the agent
//! over IPC:
//!
//! - The buttons send [`StartPairing`] / [`PairDevice`] / [`CancelPairing`]
//!   through the agent IPC client.
//! - [`PairingUi`] — the latest session state, taken from the agent's observed
//!   state by the runtime via [`apply_state`], or a refusal the agent never
//!   turned into a session via [`apply_undeliverable`]. The view observes it
//!   and repaints on change.
//!
//! Bolt is interactive (discover → pick → enter a passkey on the device);
//! Unifying just opens a lock and waits for the next device to link, so it
//! jumps straight from *searching* to *paired*.

use gpui::{
    App, Context, FocusHandle, FontWeight, Global, InteractiveElement, IntoElement,
    ParentElement as _, Render, RenderOnce, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _, px, svg,
};
use gpui_base::Button as BaseButton;
use gpui_component::{h_flex, v_flex};
use openlogi_core::hid::{Click, PasskeyMethod, ReceiverSelector};
use openlogi_ipc::{FoundDevice, PairingFailure, PairingPhase};

use crate::app::menu::{CloseWindow, Minimize, Zoom};
use crate::services::ipc::{CancelPairing, Command, PairDevice, StartPairing};
use crate::state::AppState;
use crate::ui::dsm;
use crate::ui::theme::{self, Palette, StatusMark, Typography as _};
use crate::windows::{self, AuxWindow, SheetButton};

/// Side padding of the sheet and its footer.
const PAD_X: f32 = 40.;
/// Height of one discovered-device row.
const DEVICE_ROW_H: f32 = 40.;
/// Edge of one step cell in the click-passkey sequence.
const STEP_CELL: f32 = 48.;

/// The pairing flow as the window renders it: the agent's [`PairingPhase`]
/// plus [`Self::Idle`] for no session.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum PairingUi {
    /// No session in flight (initial, or after Done / dismissing a failure).
    #[default]
    Idle,
    /// Discovery (Bolt) or the pairing lock (Unifying) is open.
    Searching,
    /// Bolt: devices discovered so far, awaiting the user's pick.
    Found(Vec<FoundDevice>),
    /// A device was picked; waiting for the receiver's next step.
    Pairing,
    /// Bolt: the device asks the user to enter a passkey.
    Passkey(PasskeyMethod),
    /// A device paired into `slot`.
    Paired { slot: u8 },
    /// The session ended without pairing.
    Failed(PairingFailure),
}

impl Global for PairingUi {}

/// Open the Add Device window, starting a fresh search unless one is already
/// in flight (re-opening just focuses the existing window).
pub fn open(cx: &mut App) {
    let active = matches!(
        cx.try_global::<PairingUi>(),
        Some(
            PairingUi::Searching | PairingUi::Found(_) | PairingUi::Pairing | PairingUi::Passkey(_)
        )
    );
    if !active {
        start_search(cx);
    }
    windows::open_or_focus(
        |reg| &mut reg.add_device,
        window_title(),
        Size::new(px(520.), px(460.)),
        AddDeviceView::new,
        cx,
    );
}

/// The window's native title — one definition for open and the live-language
/// retitle ([`windows::retitle_open`]), so the two cannot drift.
pub(crate) fn window_title() -> SharedString {
    tr!("pairing.add_device")
}

/// Show the agent's pairing session. `None` is no session — including after a
/// cancel, and after an agent restart, which is why a window left mid-flow no
/// longer needs a terminal event synthesized on its behalf.
///
/// The accumulation this used to do (collecting discovered devices out of an
/// event stream) belongs to the agent, which is the side that knows what it has
/// discovered; nothing is folded here any more.
pub fn apply_state(cx: &mut App, phase: Option<PairingPhase>) {
    let next = match phase {
        None => PairingUi::Idle,
        Some(PairingPhase::Searching) => PairingUi::Searching,
        Some(PairingPhase::Found(devices)) => PairingUi::Found(devices),
        Some(PairingPhase::Pairing) => PairingUi::Pairing,
        Some(PairingPhase::Passkey(method)) => PairingUi::Passkey(method),
        Some(PairingPhase::Paired { slot }) => PairingUi::Paired { slot },
        Some(PairingPhase::Failed(failure)) => PairingUi::Failed(failure),
    };
    if cx.try_global::<PairingUi>() == Some(&next) {
        return;
    }
    cx.set_global(next);
}

/// Report a pairing command the client could not deliver. No session will ever
/// appear to explain the silence, so the window has to be told directly.
pub fn apply_undeliverable(cx: &mut App, failure: PairingFailure) {
    cx.set_global(PairingUi::Failed(failure));
}

fn pairing_failure_text(failure: &PairingFailure) -> String {
    match failure {
        PairingFailure::Hid { message } => {
            tr!("pairing.hid_transport_error", message => message.clone()).to_string()
        }
        PairingFailure::ReceiverNotFound => tr!("pairing.pairing_receiver_not_found").to_string(),
        PairingFailure::Register { message } => {
            tr!("pairing.receiver_register_error", message => message.clone()).to_string()
        }
        PairingFailure::Timeout => tr!("pairing.pairing_timed_out").to_string(),
        PairingFailure::Device { code } => tr!(
            "pairing.receiver_pairing_error",
            code => format!("0x{code:02x}"),
        )
        .to_string(),
        PairingFailure::Cancelled => tr!("pairing.pairing_was_cancelled").to_string(),
        PairingFailure::ReceiverBusy => {
            tr!("pairing.the_receiver_is_busy_try_pairing_again").to_string()
        }
        PairingFailure::WatcherUnavailable => tr!("pairing.pairing_agent_not_ready").to_string(),
        PairingFailure::AgentRestarted => tr!("agent.agent_restarted_during_pairing").to_string(),
        PairingFailure::ReceiverAccessUnavailable => {
            tr!("pairing.pairing_receiver_access_unrecorded").to_string()
        }
        PairingFailure::AlreadyActive => {
            tr!("pairing.a_pairing_session_is_already_active").to_string()
        }
        PairingFailure::UnknownDevice => {
            tr!("pairing.pairing_device_no_longer_available").to_string()
        }
        PairingFailure::NoActiveSession => tr!("pairing.no_pairing_session_is_active").to_string(),
    }
}

fn send(cx: &App, command: impl Into<Command>) {
    if let Some(state) = AppState::try_global(cx) {
        let _ = state.read(cx).ipc_sender().send(command.into());
    }
}

fn start_search(cx: &mut App) {
    send(
        cx,
        StartPairing {
            selector: ReceiverSelector::First,
        },
    );
}

/// Standalone Add Device window root view.
pub struct AddDeviceView {
    focus_handle: FocusHandle,
    appearance_obs: Option<Subscription>,
    #[expect(dead_code, reason = "held to keep the PairingUi observer alive")]
    state_obs: Subscription,
}

impl AddDeviceView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let state_obs = cx.observe_global::<PairingUi>(|_, cx| cx.notify());
        Self {
            focus_handle,
            appearance_obs: None,
            state_obs,
        }
    }
}

impl AuxWindow for AddDeviceView {
    fn set_appearance_obs(&mut self, sub: Subscription) {
        self.appearance_obs = Some(sub);
    }
}

impl Render for AddDeviceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply_ui_scale(window, cx);
        let pal = theme::palette(cx);
        let state = cx.try_global::<PairingUi>().cloned().unwrap_or_default();

        v_flex()
            .size_full()
            .bg(pal.page)
            .text_color(pal.text_primary)
            .track_focus(&self.focus_handle)
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .on_action(|_: &Minimize, window, _| window.minimize_window())
            .on_action(|_: &Zoom, window, _| window.zoom_window())
            // Linux only: a client-side titlebar at the top of the window; the
            // sheet sits in the flex-column below it. macOS / Windows keep
            // their native titlebar.
            .when(cfg!(target_os = "linux"), |this| {
                this.child(windows::aux_title_bar(tr!("pairing.add_device"), cx))
            })
            .child(AddDeviceBody { state })
    }
}

/// The state-dependent sheet owns theme resolution for the complete pairing flow.
#[derive(IntoElement)]
struct AddDeviceBody {
    state: PairingUi,
}

impl RenderOnce for AddDeviceBody {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        let (mark, word) = phase_status(&self.state);
        let (back, forward) = actions(&self.state);
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(px(PAD_X))
                    .pt(px(28.))
                    .gap(px(20.))
                    .child(dsm::title_block(
                        tr!("pairing.placard"),
                        tr!("pairing.add_device"),
                        None,
                        pal,
                    ))
                    .child(
                        v_flex()
                            .w_full()
                            .child(dsm::fact_row(
                                tr!("pairing.fact_state"),
                                dsm::status(mark, word, pal)
                                    .debug_selector(|| "pairing-state".into()),
                                pal,
                            ))
                            .child(pairing_body(self.state, pal)),
                    ),
            )
            // The actions sit in a fixed footer, so the primary move is in the
            // same place in every phase.
            .child(
                v_flex()
                    .flex_shrink_0()
                    .w_full()
                    .px(px(PAD_X))
                    .child(dsm::rule(pal))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap(px(12.))
                            .pt(px(16.))
                            .pb(px(24.))
                            .children(back.map(|button| {
                                button.debug_selector(|| "add-device-action".into())
                            }))
                            .children(forward.map(|button| {
                                button.debug_selector(|| "add-device-action".into())
                            })),
                    ),
            )
    }
}

/// The session's state as a square and a word. Searching, pairing and a
/// pending passkey are live; a failure needs the user; idle is an outline.
fn phase_status(state: &PairingUi) -> (StatusMark, SharedString) {
    match state {
        PairingUi::Idle => (StatusMark::Off, tr!("pairing.state_idle")),
        PairingUi::Searching | PairingUi::Found(_) => {
            (StatusMark::Live, tr!("pairing.state_searching"))
        }
        PairingUi::Pairing => (StatusMark::Live, tr!("pairing.state_pairing")),
        PairingUi::Passkey(_) => (StatusMark::Live, tr!("pairing.state_passkey")),
        PairingUi::Paired { .. } => (StatusMark::On, tr!("pairing.state_paired")),
        PairingUi::Failed(_) => (StatusMark::Live, tr!("pairing.state_failed")),
    }
}

/// The footer's buttons for a phase: an edged secondary and an inverted
/// primary, either of which may be absent.
fn actions(state: &PairingUi) -> (Option<SheetButton>, Option<SheetButton>) {
    match state {
        PairingUi::Idle => (
            None,
            Some(
                SheetButton::new("ad-search", tr!("pairing.search_for_devices"))
                    .primary()
                    .on_click(|_, _, cx| start_search(cx)),
            ),
        ),
        PairingUi::Searching | PairingUi::Found(_) | PairingUi::Pairing | PairingUi::Passkey(_) => {
            (Some(cancel_button()), None)
        }
        PairingUi::Paired { .. } => (
            Some(
                SheetButton::new("ad-done", tr!("common.done"))
                    .on_click(|_, _, cx| send(cx, CancelPairing)),
            ),
            None,
        ),
        PairingUi::Failed(_) => (
            None,
            Some(
                SheetButton::new("ad-retry", tr!("common.try_again"))
                    .primary()
                    .on_click(|_, _, cx| start_search(cx)),
            ),
        ),
    }
}

fn pairing_body(state: PairingUi, pal: Palette) -> impl IntoElement {
    let mut col = v_flex().w_full().gap(px(10.)).pt(px(14.));
    match state {
        PairingUi::Idle => {
            col = col.child(hint(tr!("pairing.pairing_mode_description"), pal));
        }
        PairingUi::Searching => {
            col = col
                .child(status_line(tr!("pairing.searching_for_devices")))
                .child(hint(tr!("pairing.pairing_search_hint"), pal));
        }
        PairingUi::Found(devices) => {
            if devices.is_empty() {
                col = col.child(hint(tr!("pairing.no_devices_found_yet"), pal));
            } else {
                col = col
                    .child(hint(tr!("pairing.select_a_device_to_pair"), pal))
                    .child(
                        v_flex()
                            .w_full()
                            .border_t_1()
                            .border_color(pal.border)
                            .children(devices.iter().map(|device| device_row(device, pal))),
                    );
            }
        }
        PairingUi::Pairing => {
            col = col.child(status_line(tr!("pairing.pairing"))).child(hint(
                tr!("pairing.follow_the_instructions_on_your_device"),
                pal,
            ));
        }
        PairingUi::Passkey(method) => {
            col = col.child(passkey_panel(&method, pal));
        }
        PairingUi::Paired { slot } => {
            col = col
                .child(status_line(tr!("pairing.device_paired")))
                .child(hint(
                    tr!("pairing.paired_receiver_slot", slot => slot.to_string()),
                    pal,
                ));
        }
        PairingUi::Failed(failure) => {
            col = col
                .child(status_line(tr!("pairing.pairing_failed")))
                .child(hint(pairing_failure_text(&failure), pal))
                .when(
                    matches!(failure, PairingFailure::ReceiverNotFound),
                    |this| this.child(hint(tr!("device.device_connection_help"), pal)),
                );
        }
    }
    col
}

/// A discovered-device row in a ruled list: the name, and the address in
/// mono at the right. Clicking it pairs with that device; hover brackets it.
fn device_row(device: &FoundDevice, pal: Palette) -> impl IntoElement {
    let address = device.address;
    let address_id = u64::from_be_bytes([
        0, 0, address[0], address[1], address[2], address[3], address[4], address[5],
    ]);
    let name = SharedString::from(device.name.clone());
    let printed = address
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":");
    let row = BaseButton::new(("found-device", address_id))
        .accessibility_label(name.clone())
        .debug_selector(|| "found-device-row".into())
        .w_full()
        .h(px(DEVICE_ROW_H))
        .justify_between()
        .gap(px(12.))
        .px(px(12.))
        .border_1()
        .border_color(gpui::transparent_black())
        .cursor_pointer()
        .active(|style| style.opacity(0.55))
        .focus_visible(move |style| style.border_color(pal.ink))
        .child(div().text_body().child(name))
        .child(dsm::mono_label(printed, pal))
        .on_click(move |_, _, cx| send(cx, PairDevice { address }));
    v_flex()
        .w_full()
        .child(dsm::bracketed(format!("found-device:{address_id}"), pal, row).w_full())
        .child(dsm::rule_soft(pal))
}

/// The passkey-entry instructions: a keyboard passkey as a mono readout, or
/// the mouse's click order as a row of numbered step cells.
fn passkey_panel(method: &PasskeyMethod, pal: Palette) -> impl IntoElement {
    let mut col = v_flex().w_full().gap(px(12.));
    match method {
        PasskeyMethod::Keyboard(digits) => {
            col = col
                .child(status_line(tr!(
                    "pairing.keyboard_pairing_passkey_instructions"
                )))
                .child(
                    dsm::edged(
                        div()
                            .px(px(16.))
                            .py(px(8.))
                            .font_family(theme::MONO)
                            .text_title()
                            .child(SharedString::from(digits.clone())),
                        pal,
                    )
                    .flex_none()
                    .self_start(),
                );
        }
        PasskeyMethod::Pointer { clicks, .. } => {
            col = col
                .child(status_line(tr!(
                    "pairing.mouse_pairing_passkey_instructions"
                )))
                .child(
                    h_flex()
                        .id("passkey-sequence")
                        // The icons carry no text of their own, so the order is
                        // spelled out once here rather than left to assistive
                        // tech as a row of unlabelled images.
                        .aria_label(spoken_click_sequence(clicks))
                        .flex_wrap()
                        .gap(px(8.))
                        .children(clicks.iter().enumerate().map(|(step, click)| {
                            v_flex()
                                .size(px(STEP_CELL))
                                .items_center()
                                .justify_center()
                                .gap(px(2.))
                                .border_1()
                                .border_color(pal.border)
                                .child(
                                    svg()
                                        .path(click_icon(*click))
                                        .size(px(22.))
                                        .flex_none()
                                        .text_color(pal.text_primary),
                                )
                                .child(dsm::mono_label(format!("{:02}", step + 1), pal))
                        })),
                );
        }
    }
    col
}

/// The mouse body with the button this step wants filled in.
fn click_icon(click: Click) -> &'static str {
    match click {
        Click::Left => "action-icons/mouse-left.svg",
        Click::Right => "action-icons/mouse-right.svg",
    }
}

/// The click sequence as an ordered sentence, for the accessibility tree.
fn spoken_click_sequence(clicks: &[Click]) -> String {
    clicks
        .iter()
        .enumerate()
        .map(|(step, click)| {
            let label = match click {
                Click::Left => tr!("actions.left_click"),
                Click::Right => tr!("actions.right_click"),
            };
            format!("{}. {label}", step + 1)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn status_line(text: impl Into<SharedString>) -> impl IntoElement {
    div()
        .text_body()
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

fn hint(text: impl Into<SharedString>, pal: Palette) -> impl IntoElement {
    div()
        .text_caption()
        .text_color(pal.text_muted)
        .child(text.into())
}

fn cancel_button() -> SheetButton {
    SheetButton::new("ad-cancel", tr!("common.cancel")).on_click(|_, _, cx| send(cx, CancelPairing))
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, Bounds, TestAppContext, VisualTestContext, point, size};
    use openlogi_core::config::Config;

    use super::*;
    use crate::services::{assets::AssetResolver, i18n::LOCALE_LOCK};
    use crate::state::Sources;
    use crate::windows::WindowRegistry;

    fn phase_now(visual: &mut VisualTestContext) -> PairingUi {
        visual.update(|_, cx| cx.global::<PairingUi>().clone())
    }

    /// Every phase shows exactly one action, and it sits in the same place in
    /// the footer whatever the phase, so the move never jumps under the
    /// pointer as the session advances.
    #[gpui::test]
    fn the_phase_action_holds_its_place_in_the_footer(cx: &mut TestAppContext) {
        let _locale = LOCALE_LOCK.lock().unwrap();
        rust_i18n::set_locale("en");
        cx.update(|cx| {
            gpui_component::init(cx);
            theme::register_builtin_themes(cx);
            let (commands, _) = tokio::sync::mpsc::unbounded_channel();
            let state = cx.new(|_| {
                AppState::new(Sources::in_memory(
                    Config::ephemeral(),
                    &AssetResolver::new(),
                    commands,
                ))
            });
            AppState::set_global(state, cx);
            cx.set_global(PairingUi::Idle);
        });
        let handle = cx.update(|cx| {
            open(cx);
            cx.global::<WindowRegistry>().add_device.unwrap()
        });
        let mut visual = VisualTestContext::from_window(handle.into(), cx);
        visual.simulate_resize(size(px(520.), px(460.)));
        let viewport = Bounds::new(point(px(0.), px(0.)), size(px(520.), px(460.)));

        let found = vec![
            FoundDevice {
                address: [1, 2, 3, 4, 5, 6],
                name: "MX Master 3S".into(),
            },
            FoundDevice {
                address: [6, 5, 4, 3, 2, 1],
                name: "MX Keys".into(),
            },
        ];
        let mut anchor = None;
        for phase in [
            PairingUi::Idle,
            PairingUi::Searching,
            PairingUi::Found(found),
            PairingUi::Pairing,
            PairingUi::Paired { slot: 2 },
            PairingUi::Failed(PairingFailure::Timeout),
        ] {
            cx.update(|cx| cx.set_global(phase));
            visual.update(|window, cx| window.draw(cx).clear(cx));
            let action = visual.debug_bounds("add-device-action").unwrap();
            let state = visual.debug_bounds("pairing-state").unwrap();
            assert!(
                viewport.contains(&action.origin) && viewport.contains(&action.bottom_right()),
                "the action fits the window: {action:?}"
            );
            assert!(state.bottom() <= action.top());
            assert_eq!(
                visual.debug_bounds("found-device-row").is_some(),
                matches!(phase_now(&mut visual), PairingUi::Found(_)),
                "found devices are listed exactly while they are the phase"
            );
            let corner = (action.right(), action.bottom());
            assert_eq!(*anchor.get_or_insert(corner), corner, "the action moved");
        }
    }
}
