//! The button runtime's worker thread: draining commands and inputs, settling long presses, and emitting the events the owner subscribed to.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Instant;

use super::{
    ActivePress, AwaitingSecond, ButtonCommand, ButtonInput, ButtonRuntimeEvent, ButtonSource,
    ButtonState, CancelReason, EVENT_QUEUE_CAPACITY, EndReason, PressBehavior, PressKey,
    PressToken, SHUTDOWN_POLL_PERIOD, ShutdownRequest,
};

pub(super) fn run_worker(
    events: &mpsc::Receiver<ButtonCommand>,
    shutdown: &mpsc::Receiver<ShutdownRequest>,
    shared_generation: &AtomicU64,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    let mut state = ButtonState::default();
    let mut generation = shared_generation.load(Ordering::Acquire);
    loop {
        if finish_shutdown_if_requested(shutdown, &mut state, emit) {
            return;
        }
        let command = match events.recv_timeout(SHUTDOWN_POLL_PERIOD) {
            Ok(command) => command,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                emit_due_double_presses(&mut state, Instant::now(), emit);
                if settle_due_long_presses(
                    events,
                    shutdown,
                    shared_generation,
                    &mut generation,
                    &mut state,
                    None,
                    emit,
                ) {
                    return;
                }
                continue;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                emit_canceled(state.cancel_all(), CancelReason::SourceEnded, emit);
                return;
            }
        };
        synchronize_generation(&mut state, shared_generation, &mut generation, emit);
        emit_due_double_presses(&mut state, Instant::now(), emit);
        if state.has_due_long_press(Instant::now()) {
            if settle_due_long_presses(
                events,
                shutdown,
                shared_generation,
                &mut generation,
                &mut state,
                Some(command),
                emit,
            ) {
                return;
            }
            continue;
        }
        process_command(&mut state, command, generation, emit);
        emit_due_double_presses(&mut state, Instant::now(), emit);
        if settle_due_long_presses(
            events,
            shutdown,
            shared_generation,
            &mut generation,
            &mut state,
            None,
            emit,
        ) {
            return;
        }
    }
}

pub(super) fn process_command(
    state: &mut ButtonState,
    command: ButtonCommand,
    generation: u64,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    match command {
        ButtonCommand::Input {
            generation: input_generation,
            input,
        } if input_generation == generation => process_input(state, input, emit),
        ButtonCommand::Input { .. } | ButtonCommand::Wake => {}
        ButtonCommand::CancelStalePress(token) => {
            if let Some(press) = state.cancel_press(&token) {
                emit(ButtonRuntimeEvent::Ended {
                    press,
                    reason: EndReason::Canceled(CancelReason::StaleHold),
                });
            }
        }
        ButtonCommand::CancelSource(source) => {
            flush_awaiting_where(state, |key| key.source == source, emit);
            emit_canceled(
                state.cancel_source(&source),
                CancelReason::SourceEnded,
                emit,
            );
        }
        ButtonCommand::CancelHooks => {
            flush_awaiting_where(
                state,
                |key| matches!(key.source, ButtonSource::OsHook(_)),
                emit,
            );
            emit_canceled(state.cancel_hooks(), CancelReason::SourceEnded, emit);
        }
        ButtonCommand::CancelPointerExcept(current) => {
            emit_canceled(
                state.cancel_pointer_except(current),
                CancelReason::Invalidated,
                emit,
            );
        }
    }
}

pub(super) fn settle_due_long_presses(
    events: &mpsc::Receiver<ButtonCommand>,
    shutdown: &mpsc::Receiver<ShutdownRequest>,
    shared_generation: &AtomicU64,
    generation: &mut u64,
    state: &mut ButtonState,
    first_command: Option<ButtonCommand>,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) -> bool {
    if finish_shutdown_if_requested(shutdown, state, emit) {
        return true;
    }
    // An event handler may have blocked while another thread invalidated
    // this generation. Observe that transition before any overdue timer.
    synchronize_generation(state, shared_generation, generation, emit);
    let due_presses = state.due_long_presses(Instant::now());
    if due_presses.is_empty() {
        if let Some(command) = first_command {
            process_command(state, command, *generation, emit);
        }
        return false;
    }

    // Before firing an overdue timer, settle one channel-capacity snapshot.
    // FIFO ordering guarantees that this includes every command that was
    // already queued at the checkpoint. State transitions are separated from
    // synchronous handlers so unrelated actions cannot delay the deadline.
    let mut deferred = Vec::new();
    let queued_limit = if let Some(command) = first_command {
        process_command(state, command, *generation, &mut |event| {
            deferred.push(event);
        });
        if finish_deferred_shutdown_if_requested(shutdown, state, &due_presses, &mut deferred, emit)
        {
            return true;
        }
        synchronize_generation(state, shared_generation, generation, &mut |event| {
            deferred.push(event);
        });
        EVENT_QUEUE_CAPACITY - 1
    } else {
        EVENT_QUEUE_CAPACITY
    };
    for _ in 0..queued_limit {
        if finish_deferred_shutdown_if_requested(shutdown, state, &due_presses, &mut deferred, emit)
        {
            return true;
        }
        synchronize_generation(state, shared_generation, generation, &mut |event| {
            deferred.push(event);
        });
        let command = match events.try_recv() {
            Ok(command) => command,
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                emit_canceled(
                    state.cancel_all(),
                    CancelReason::SourceEnded,
                    &mut |event| deferred.push(event),
                );
                emit_settled_events(deferred, &due_presses, emit);
                return true;
            }
        };
        process_command(state, command, *generation, &mut |event| {
            deferred.push(event);
        });
        if finish_deferred_shutdown_if_requested(shutdown, state, &due_presses, &mut deferred, emit)
        {
            return true;
        }
        synchronize_generation(state, shared_generation, generation, &mut |event| {
            deferred.push(event);
        });
    }

    emit_selected_long_presses(state, &due_presses, Instant::now(), &mut |event| {
        deferred.push(event);
    });
    emit_settled_events(deferred, &due_presses, emit);
    false
}

fn finish_deferred_shutdown_if_requested(
    shutdown: &mpsc::Receiver<ShutdownRequest>,
    state: &mut ButtonState,
    due_presses: &[PressToken],
    deferred: &mut Vec<ButtonRuntimeEvent>,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) -> bool {
    let Ok(request) = shutdown.try_recv() else {
        return false;
    };
    emit_canceled(state.cancel_all(), CancelReason::Shutdown, &mut |event| {
        deferred.push(event);
    });
    emit_settled_events(std::mem::take(deferred), due_presses, emit);
    let _ = request.done.send(());
    true
}

fn emit_settled_events(
    events: Vec<ButtonRuntimeEvent>,
    due_presses: &[PressToken],
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    let (deadline_events, ordered_events): (Vec<_>, Vec<_>) =
        events.into_iter().partition(|event| match event {
            ButtonRuntimeEvent::Triggered { press, .. }
            | ButtonRuntimeEvent::Ended { press, .. } => {
                matches!(press.behavior, PressBehavior::LongPressFired)
                    && due_presses.contains(press.token())
            }
            ButtonRuntimeEvent::Started(_) => false,
        });
    for event in deadline_events.into_iter().chain(ordered_events) {
        emit(event);
    }
}

fn finish_shutdown_if_requested(
    shutdown: &mpsc::Receiver<ShutdownRequest>,
    state: &mut ButtonState,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) -> bool {
    let Ok(request) = shutdown.try_recv() else {
        return false;
    };
    emit_canceled(state.cancel_all(), CancelReason::Shutdown, emit);
    let _ = request.done.send(());
    true
}

fn synchronize_generation(
    state: &mut ButtonState,
    shared_generation: &AtomicU64,
    generation: &mut u64,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    let current = shared_generation.load(Ordering::Acquire);
    if current != *generation {
        flush_awaiting_where(state, |_| true, emit);
        emit_canceled(state.cancel_all(), CancelReason::Invalidated, emit);
        *generation = current;
    }
}

pub(super) fn process_input(
    state: &mut ButtonState,
    input: ButtonInput,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    match input {
        ButtonInput::Down(mut press) => {
            claim_awaiting_second(state, &mut press, emit);
            if let Some(stale) = state.press(press.clone()) {
                emit(ButtonRuntimeEvent::Ended {
                    press: stale,
                    reason: EndReason::Canceled(CancelReason::RepeatedDown),
                });
            }
            emit(ButtonRuntimeEvent::Started(press));
        }
        ButtonInput::Up { key, released_at } => {
            if let Some(mut press) = state.release(&key) {
                if let Some(action) = press.fire_long(released_at) {
                    emit(ButtonRuntimeEvent::Triggered {
                        press: press.clone(),
                        action,
                    });
                }
                if let Some(press) = state.park_double(press, released_at) {
                    emit_released(press, emit);
                }
            }
        }
        ButtonInput::Pulse(mut press) => {
            claim_awaiting_second(state, &mut press, emit);
            if let Some(stale) = state.press(press.clone()) {
                emit(ButtonRuntimeEvent::Ended {
                    press: stale,
                    reason: EndReason::Canceled(CancelReason::RepeatedDown),
                });
            }
            emit(ButtonRuntimeEvent::Started(press.clone()));
            let pressed_at = press
                .behavior
                .double_pressed_at()
                .unwrap_or_else(Instant::now);
            if let Some(press) = state.release(&press.token.key)
                && let Some(press) = state.park_double(press, pressed_at)
            {
                emit_released(press, emit);
            }
        }
        ButtonInput::TriggerWhilePressed { token, action } => {
            if let Some(press) = state.active(&token).cloned() {
                emit(ButtonRuntimeEvent::Triggered { press, action });
            }
        }
    }
}

pub(super) fn emit_selected_long_presses(
    state: &mut ButtonState,
    tokens: &[PressToken],
    now: Instant,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    for (press, action) in state.fire_selected_long_presses(tokens, now) {
        emit(ButtonRuntimeEvent::Triggered { press, action });
    }
}

/// A press arriving while the same control's first press awaits a second one.
/// When this press is that second one, pressed inside the first one's window,
/// the first ends quietly and this press fires the double action at once. A
/// late press (the worker had not swept the lapsed window yet), or one whose
/// binding changed shape, lets the first run its single action before this one
/// starts.
fn claim_awaiting_second(
    state: &mut ButtonState,
    press: &mut ActivePress,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    let Some(first) = state.take_awaiting(&press.token.key) else {
        return;
    };
    if let PressBehavior::DoublePressPending {
        double, pressed_at, ..
    } = &press.behavior
        && *pressed_at < first.deadline
    {
        press.behavior = PressBehavior::Immediate(double.clone());
        emit(ButtonRuntimeEvent::Ended {
            press: first.press,
            reason: EndReason::Released,
        });
    } else {
        emit_single(first, emit);
    }
}

/// Fire the single action of every parked first press `matches` selects: its
/// click is complete, so an interruption short of shutdown still delivers it.
fn flush_awaiting_where(
    state: &mut ButtonState,
    matches: impl Fn(&PressKey) -> bool,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    for awaiting in state.take_awaiting_where(matches) {
        emit_single(awaiting, emit);
    }
}

/// Fire the single action of every first press whose window has lapsed.
pub(super) fn emit_due_double_presses(
    state: &mut ButtonState,
    now: Instant,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    for awaiting in state.take_due_doubles(now) {
        emit_single(awaiting, emit);
    }
}

fn emit_single(awaiting: AwaitingSecond, emit: &mut impl FnMut(ButtonRuntimeEvent)) {
    emit(ButtonRuntimeEvent::Triggered {
        press: awaiting.press.clone(),
        action: awaiting.single,
    });
    emit(ButtonRuntimeEvent::Ended {
        press: awaiting.press,
        reason: EndReason::Released,
    });
}

fn emit_released(press: ActivePress, emit: &mut impl FnMut(ButtonRuntimeEvent)) {
    if let Some(action) = press.release_action().cloned() {
        emit(ButtonRuntimeEvent::Triggered {
            press: press.clone(),
            action,
        });
    }
    emit(ButtonRuntimeEvent::Ended {
        press,
        reason: EndReason::Released,
    });
}

pub(super) fn emit_canceled(
    presses: Vec<ActivePress>,
    reason: CancelReason,
    emit: &mut impl FnMut(ButtonRuntimeEvent),
) {
    for press in presses {
        emit(ButtonRuntimeEvent::Ended {
            press,
            reason: EndReason::Canceled(reason),
        });
    }
}
