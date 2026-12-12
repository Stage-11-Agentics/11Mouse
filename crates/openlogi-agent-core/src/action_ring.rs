//! Agent-owned Actions Ring invocation and selection state.
//!
//! The overlay receives an opaque session and a read-only presentation
//! snapshot. Executable actions remain in the agent, and IPC commands can
//! select only a slot from that authoritative snapshot.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use openlogi_core::action_ring::DISPLAY_LIFETIME;
use openlogi_core::binding::{
    Action, ActionRingEntry, ActionRingIcon, ActionRingLayout, ActionRingLook, ActionRingSlot,
};
use openlogi_hid::DeviceRoute;
use openlogi_ipc::{
    ActionRingCommandError, ActionRingInvocation, ActionRingPresentation, Generation, OBSERVE_HOLD,
    RingObservation, RingPick, RingRow,
};
use tokio::sync::watch;
use tracing::info;

/// Slack between the window closing and the session expiring.
///
/// The two clocks do not start together: a session is stamped in `begin`,
/// while the overlay's timer starts only once the long poll has delivered the
/// invocation and the window is up. Giving them equal durations expired the
/// session *before* the ring the user could still click disappeared, and a
/// click landing in that tail returned `SessionNotFound` — the window closed
/// and the action silently did not run. This covers that gap plus the click's
/// round-trip back.
const SESSION_GRACE: Duration = Duration::from_secs(3);

const SESSION_LIFETIME: Duration = DISPLAY_LIFETIME.saturating_add(SESSION_GRACE);

/// Immutable input used to open one ring session.
pub struct ActionRingSessionSpec {
    /// Config key of the device whose control opened the ring.
    pub device_key: String,
    /// HID++ route used for feedback when both config and capabilities allow it.
    pub haptic_route: Option<DeviceRoute>,
    /// Exact layout the agent will execute for this session.
    pub layout: ActionRingLayout,
    /// Configured UI locale, or `None` to follow the overlay host's system locale.
    pub language: Option<String>,
    /// How the overlay draws this ring.
    pub look: ActionRingLook,
    /// The foreground application the layout was chosen for, for the log.
    pub app: Option<String>,
}

/// What a control bound to Show Actions Ring did, sent from input dispatch to
/// the agent loop that owns ring sessions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RingTrigger {
    /// The control went down: open a ring, or close the one showing. Carries
    /// the config key of the device the control belongs to.
    Pressed(Option<String>),
    /// The press that opened the ring came back up. Carries the same device
    /// key, so a release from another device cannot commit this ring, and
    /// whether the release may select a slot.
    Released {
        device_key: Option<String>,
        selects: bool,
    },
}

/// A validated slot activation returned to the action dispatcher.
pub struct ActionRingActivation {
    /// Config key of the device whose control opened the ring.
    pub device_key: String,
    /// Action snapshotted when the ring opened.
    pub action: Action,
    /// Route of the triggering device when activation feedback is available.
    pub haptic_route: Option<DeviceRoute>,
}

/// A validated hover transition that may play feedback.
#[derive(Debug, PartialEq, Eq)]
pub struct ActionRingHover {
    /// Route of the triggering device when hover feedback is available.
    pub haptic_route: Option<DeviceRoute>,
}

struct Session {
    invocation: ActionRingInvocation,
    device_key: String,
    haptic_route: Option<DeviceRoute>,
    actions: BTreeMap<ActionRingSlot, Action>,
    /// A rose's far slots' actions, keyed by the slot they sit beyond.
    far_actions: BTreeMap<ActionRingSlot, Action>,
    app: Option<String>,
    hovered: Option<RingPick>,
    opened_at: Instant,
}

impl Session {
    fn holds(&self, pick: RingPick) -> bool {
        match pick.row {
            RingRow::Near => self.actions.contains_key(&pick.slot),
            RingRow::Far => self.far_actions.contains_key(&pick.slot),
        }
    }

    /// The foreground application, as the log names it.
    fn app(&self) -> &str {
        self.app.as_deref().unwrap_or("unknown")
    }
}

/// What the overlay shows for `entry`, and the action it runs.
fn present(entry: ActionRingEntry) -> (ActionRingPresentation, Action) {
    let (action, custom_icon, custom_label) = entry.into_parts();
    let literal = custom_label.is_some();
    let presentation = ActionRingPresentation {
        label: custom_label.unwrap_or_else(|| action.label()),
        literal,
        icon: custom_icon.unwrap_or_else(|| ActionRingIcon::for_action(&action)),
    };
    (presentation, action)
}

#[derive(Default)]
struct State {
    active: Option<Session>,
}

impl State {
    fn expire(&mut self) {
        if self
            .active
            .as_ref()
            .is_some_and(|session| session.opened_at.elapsed() > SESSION_LIFETIME)
        {
            self.active = None;
            info!("Actions Ring ended: expired with no choice");
        }
    }

    fn active_session(&mut self, session_id: u64) -> Result<&mut Session, ActionRingCommandError> {
        self.expire();
        match self.active.as_mut() {
            Some(session) if session.invocation.session_id == session_id => Ok(session),
            _ => Err(ActionRingCommandError::SessionNotFound),
        }
    }
}

/// Shared ring state used by input dispatch and IPC handlers.
pub struct ActionRingManager {
    next_session: AtomicU64,
    state: Mutex<State>,
    /// What the overlay observes. Derived from [`Self::state`] after every
    /// change, so "no ring" is simply the absence of one — there is no closed
    /// message to invent, and an overlay that restarts mid-ring reads the live
    /// one instead of having missed its invocation.
    published: watch::Sender<RingObservation>,
}

impl Default for ActionRingManager {
    fn default() -> Self {
        // Generation 1: 0 is the observer's "seen nothing" sentinel.
        let (published, _) = watch::channel(RingObservation {
            generation: 1,
            invocation: None,
        });
        Self {
            next_session: AtomicU64::new(1),
            state: Mutex::new(State::default()),
            published,
        }
    }
}

impl ActionRingManager {
    /// Open or replace the current session and wake the overlay long-poll.
    pub fn begin(&self, spec: ActionRingSessionSpec) -> ActionRingInvocation {
        let session_id = self.next_session.fetch_add(1, Ordering::Relaxed);
        let mut actions = BTreeMap::new();
        let mut slots = BTreeMap::new();
        let mut far_actions = BTreeMap::new();
        let mut far = BTreeMap::new();
        for (slot, entry) in spec.layout.slots {
            if let Some(beyond) = entry.far().cloned() {
                let (presentation, action) = present(beyond);
                far.insert(slot, presentation);
                far_actions.insert(slot, action);
            }
            let (presentation, action) = present(entry);
            slots.insert(slot, presentation);
            actions.insert(slot, action);
        }
        let invocation = ActionRingInvocation {
            session_id,
            slots,
            language: spec.language,
            trigger_released: false,
            release_selects: false,
            look: spec.look,
            far,
        };
        let mut state = self.state();
        state.active = Some(Session {
            invocation: invocation.clone(),
            device_key: spec.device_key,
            haptic_route: spec.haptic_route,
            actions,
            far_actions,
            app: spec.app,
            hovered: None,
            opened_at: Instant::now(),
        });
        self.publish(&state);
        invocation
    }

    /// Dismiss the showing session, if any, and return whether one was
    /// dismissed — which is what lets a second press of the ring trigger toggle
    /// the ring closed.
    ///
    /// Dismissing simply removes the session. The old wire format could only
    /// carry invocations, so a dismissal had to be encoded as an *empty*
    /// invocation for the overlay to acknowledge; observing state needs no such
    /// placeholder, and a trigger press racing the close now finds no session
    /// and opens a fresh ring.
    pub fn dismiss_active(&self) -> bool {
        let mut state = self.state();
        state.expire();
        let dismissed = matches!(&state.active, Some(session) if !session.actions.is_empty());
        if dismissed {
            state.active = None;
            info!("Actions Ring ended: closed by another trigger press");
        }
        self.publish(&state);
        dismissed
    }

    /// Record that the press which opened the showing ring came back up, and
    /// wake the overlay so it can stop showing the ring as held and, when
    /// `selects`, commit the slot under the pointer. Only the first release of
    /// a session counts; a release after a dismissing press finds no session,
    /// and a release from another device than the one that opened the ring is
    /// ignored.
    pub fn release_trigger(&self, device_key: Option<&str>, selects: bool) {
        let mut state = self.state();
        state.expire();
        if let Some(session) = state.active.as_mut()
            && !session.invocation.trigger_released
            && device_key.is_none_or(|key| key == session.device_key)
        {
            session.invocation.trigger_released = true;
            session.invocation.release_selects = selects;
            info!(selects, "Actions Ring trigger released");
        }
        self.publish(&state);
    }

    /// Serve one [`Agent::observe_action_ring`](openlogi_ipc::Agent::observe_action_ring).
    pub async fn observe(&self, since: Generation) -> RingObservation {
        let mut rx = self.published.subscribe();
        let changed = rx.wait_for(|observed| observed.generation != since);
        match tokio::time::timeout(OBSERVE_HOLD, changed).await {
            Ok(Ok(observed)) => observed.clone(),
            // Hold elapsed, or the manager is gone: answer with what we have.
            Ok(Err(_)) | Err(_) => self.published.borrow().clone(),
        }
    }

    /// Republish what the overlay should be showing. Called after every change
    /// to [`Self::state`], and a republish that says the same thing wakes
    /// nobody.
    fn publish(&self, state: &State) {
        let invocation = state
            .active
            .as_ref()
            .map(|session| session.invocation.clone());
        self.published.send_if_modified(|observed| {
            if observed.invocation == invocation {
                return false;
            }
            observed.invocation = invocation;
            observed.generation += 1;
            true
        });
    }

    /// Record a changed highlighted slot or row. Repeated hover reports are
    /// ignored so one stationary pointer cannot flood the HID++ haptic queue.
    pub fn hover(
        &self,
        session_id: u64,
        pick: RingPick,
    ) -> Result<Option<ActionRingHover>, ActionRingCommandError> {
        let mut state = self.state();
        // `active_session` expires a stale session, which the overlay must hear
        // about even though the hover itself then fails.
        let session = match state.active_session(session_id) {
            Ok(session) => session,
            Err(error) => {
                self.publish(&state);
                return Err(error);
            }
        };
        if !session.holds(pick) {
            return Err(ActionRingCommandError::SlotEmpty);
        }
        if session.hovered == Some(pick) {
            return Ok(None);
        }
        session.hovered = Some(pick);
        Ok(Some(ActionRingHover {
            haptic_route: session.haptic_route.clone(),
        }))
    }

    /// Consume a session and return the snapshotted action at `pick`.
    /// `line` is the rose line's length when a held release ran it, logged
    /// with the application, slot and row.
    pub fn activate(
        &self,
        session_id: u64,
        pick: RingPick,
        line: Option<u16>,
    ) -> Result<ActionRingActivation, ActionRingCommandError> {
        let mut state = self.state();
        if !state.active_session(session_id)?.holds(pick) {
            return Err(ActionRingCommandError::SlotEmpty);
        }
        let Some(mut session) = state.active.take() else {
            return Err(ActionRingCommandError::SessionNotFound);
        };
        self.publish(&state);
        let actions = match pick.row {
            RingRow::Near => &mut session.actions,
            RingRow::Far => &mut session.far_actions,
        };
        let Some(action) = actions.remove(&pick.slot) else {
            return Err(ActionRingCommandError::SlotEmpty);
        };
        info!(
            app = session.app(),
            slot = ?pick.slot,
            row = ?pick.row,
            line,
            "Actions Ring ended: ran a slot"
        );
        Ok(ActionRingActivation {
            device_key: session.device_key,
            action,
            haptic_route: session.haptic_route,
        })
    }

    /// Cancel `session_id` if it is still active. `line` is the rose line's
    /// length when a held release closed it, logged with the application.
    pub fn cancel(&self, session_id: u64, line: Option<u16>) {
        let mut state = self.state();
        if let Some(session) = state
            .active
            .take_if(|session| session.invocation.session_id == session_id)
        {
            info!(
                app = session.app(),
                line, "Actions Ring ended: closed without running anything"
            );
        }
        self.publish(&state);
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openlogi_core::binding::ActionRingConfig;

    fn spec() -> ActionRingSessionSpec {
        ActionRingSessionSpec {
            device_key: "mouse-a".to_string(),
            haptic_route: None,
            layout: ActionRingConfig::default().default,
            language: None,
            look: ActionRingLook::Keypad,
            app: None,
        }
    }

    #[tokio::test]
    async fn an_overlay_that_has_seen_nothing_gets_the_showing_ring() {
        let manager = ActionRingManager::default();
        let expected = manager.begin(spec());
        // Generation 0 is "seen nothing", so this answers at once — which is
        // also how an overlay restarted mid-ring picks up the live one.
        let observed = manager.observe(0).await;
        assert_eq!(observed.invocation, Some(expected));
    }

    #[test]
    fn a_far_slot_runs_its_own_action_and_ticks_apart_from_its_slot() {
        use openlogi_core::binding::RingAction;
        let manager = ActionRingManager::default();
        let mut spec = spec();
        let paste =
            ActionRingEntry::new(RingAction::new(Action::Paste).expect("valid ring action"));
        spec.layout.set_far(ActionRingSlot::Top, Some(paste));
        let invocation = manager.begin(spec);
        assert_eq!(
            invocation.far[&ActionRingSlot::Top].label,
            Action::Paste.label()
        );
        assert!(!invocation.far.contains_key(&ActionRingSlot::Right));
        let id = invocation.session_id;
        let top = ActionRingSlot::Top;
        assert!(
            manager
                .hover(id, RingPick::near(top))
                .expect("near")
                .is_some()
        );
        assert!(
            manager
                .hover(id, RingPick::far(top))
                .expect("far")
                .is_some(),
            "crossing into the far row ticks again"
        );
        assert_eq!(
            manager
                .hover(id, RingPick::far(ActionRingSlot::Right))
                .err(),
            Some(ActionRingCommandError::SlotEmpty),
            "no far slot beyond Right"
        );
        let activation = manager
            .activate(id, RingPick::far(top), Some(120))
            .expect("the far slot runs");
        assert_eq!(activation.action, Action::Paste);
    }

    #[test]
    fn invocation_contains_presentation_but_not_execution_payloads() {
        let manager = ActionRingManager::default();
        let mut spec = spec();
        spec.layout
            .set_icon(ActionRingSlot::Top, Some(ActionRingIcon::Keyboard));
        spec.language = Some("fr".to_string());
        spec.look = ActionRingLook::Rose {
            lean: 20,
            break_at: Some(400),
            far_at: 86,
        };
        let invocation = manager.begin(spec);
        assert_eq!(
            invocation.slots[&ActionRingSlot::Top],
            ActionRingPresentation {
                label: "Cut".to_string(),
                literal: false,
                icon: ActionRingIcon::Keyboard,
            }
        );
        assert_eq!(invocation.language.as_deref(), Some("fr"));
        assert_eq!(
            invocation.look,
            ActionRingLook::Rose {
                lean: 20,
                break_at: Some(400),
                far_at: 86,
            },
            "the overlay draws the ring the config asked for"
        );
    }

    #[tokio::test]
    async fn second_trigger_press_dismisses_and_third_reopens() {
        let manager = ActionRingManager::default();

        // Nothing showing yet: the first press must open, not dismiss.
        assert!(!manager.dismiss_active());
        let opened = manager.begin(spec());
        let showing = manager.observe(0).await;
        assert_eq!(showing.invocation, Some(opened.clone()));

        // Second press: dismissed, and the overlay observes "no ring" rather
        // than a placeholder invocation it has to acknowledge.
        assert!(manager.dismiss_active());
        let dismissed = manager.observe(showing.generation).await;
        assert_eq!(dismissed.invocation, None);

        // Nothing is showing, so a third press opens again.
        assert!(!manager.dismiss_active());
        let reopened = manager.begin(spec());
        assert!(!reopened.slots.is_empty());

        // A stale Cancel for the dismissed session must not kill the new one.
        manager.cancel(opened.session_id, None);
        assert!(manager.dismiss_active());
    }

    #[test]
    fn custom_slot_labels_override_the_action_label() {
        let manager = ActionRingManager::default();
        let mut spec = spec();
        spec.layout
            .set_label(ActionRingSlot::Top, Some("Copy Invoice".to_string()));
        let invocation = manager.begin(spec);
        assert_eq!(invocation.slots[&ActionRingSlot::Top].label, "Copy Invoice");
        // Custom labels are literal so the overlay renders them verbatim even
        // when they collide with a localization key.
        assert!(invocation.slots[&ActionRingSlot::Top].literal);
    }

    #[test]
    fn activation_consumes_the_session() {
        let manager = ActionRingManager::default();
        let invocation = manager.begin(spec());
        let activation = manager
            .activate(
                invocation.session_id,
                RingPick::near(ActionRingSlot::Top),
                None,
            )
            .expect("a live session must activate its top slot");
        assert_eq!(activation.device_key, "mouse-a");
        assert_eq!(activation.action, Action::Cut);
        assert!(matches!(
            manager.activate(
                invocation.session_id,
                RingPick::near(ActionRingSlot::Top),
                None
            ),
            Err(ActionRingCommandError::SessionNotFound)
        ));
    }

    #[tokio::test]
    async fn releasing_the_trigger_republishes_the_same_session() {
        let manager = ActionRingManager::default();
        let opened = manager.begin(spec());
        let before = manager.observe(0).await;
        assert!(!opened.trigger_released);
        // Another device's release leaves this ring alone.
        manager.release_trigger(Some("serial:someone-else"), true);
        assert_eq!(manager.observe(0).await.generation, before.generation);
        manager.release_trigger(Some(&spec().device_key), true);
        let after = manager.observe(before.generation).await;
        let released = after.invocation.expect("ring still showing after release");
        assert_eq!(released.session_id, opened.session_id);
        assert!(released.trigger_released);
        assert!(released.release_selects);
        // A second release changes nothing, so it wakes nobody.
        manager.release_trigger(None, false);
        assert_eq!(manager.observe(0).await.generation, after.generation);
    }

    #[tokio::test]
    async fn a_release_with_no_ring_showing_is_ignored() {
        let manager = ActionRingManager::default();
        let before = manager.observe(0).await.generation;
        manager.release_trigger(None, true);
        assert_eq!(manager.observe(0).await.generation, before);
        assert!(manager.observe(0).await.invocation.is_none());
    }

    #[tokio::test]
    async fn a_release_that_cannot_select_still_ends_the_hold() {
        let manager = ActionRingManager::default();
        manager.begin(spec());
        let before = manager.observe(0).await;
        manager.release_trigger(Some(&spec().device_key), false);
        let after = manager.observe(before.generation).await;
        let released = after.invocation.expect("ring still showing after release");
        assert!(released.trigger_released);
        assert!(!released.release_selects);
    }

    #[test]
    fn repeated_hover_is_deduplicated() {
        let manager = ActionRingManager::default();
        let invocation = manager.begin(spec());
        assert!(
            manager
                .hover(invocation.session_id, RingPick::near(ActionRingSlot::Top))
                .is_ok_and(|hover| hover.is_some())
        );
        assert_eq!(
            manager.hover(invocation.session_id, RingPick::near(ActionRingSlot::Top)),
            Ok(None)
        );
    }

    #[tokio::test]
    async fn cancellation_stops_the_ring_being_shown() {
        let manager = ActionRingManager::default();
        let invocation = manager.begin(spec());
        manager.cancel(invocation.session_id, None);
        assert_eq!(manager.observe(0).await.invocation, None);
    }

    #[test]
    fn replacement_invalidates_the_previous_session() {
        let manager = ActionRingManager::default();
        let first = manager.begin(spec());
        let second = manager.begin(spec());
        assert!(matches!(
            manager.activate(first.session_id, RingPick::near(ActionRingSlot::Top), None),
            Err(ActionRingCommandError::SessionNotFound)
        ));
        manager
            .activate(second.session_id, RingPick::near(ActionRingSlot::Top), None)
            .expect("the replacement session must still be activatable");
    }

    /// The two clocks start at different moments — the session when `begin`
    /// stamps it, the window once the long poll has delivered and the overlay
    /// is up — so equal durations expire the session while the ring is still
    /// on screen, and the click that lands there is silently dropped.
    #[test]
    fn a_session_outlives_the_window_it_serves() {
        assert!(
            SESSION_LIFETIME > DISPLAY_LIFETIME,
            "a click on a still-visible ring must still find its session"
        );
    }

    #[test]
    fn expired_session_rejects_interaction() {
        let manager = ActionRingManager::default();
        let invocation = manager.begin(spec());
        let mut state = manager.state();
        let session = state.active.as_mut().expect("begin creates a session");
        session.opened_at = Instant::now()
            .checked_sub(SESSION_LIFETIME + Duration::from_secs(1))
            .expect("test instant has sufficient history");
        drop(state);

        assert!(matches!(
            manager.activate(
                invocation.session_id,
                RingPick::near(ActionRingSlot::Top),
                None
            ),
            Err(ActionRingCommandError::SessionNotFound)
        ));
    }
}
