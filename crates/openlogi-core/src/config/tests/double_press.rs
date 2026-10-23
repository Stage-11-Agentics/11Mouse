//! Double-press mode: entering it, editing one press, and leaving it.

use super::*;
use crate::binding::{DoublePressBinding, PressCount};

#[test]
fn double_press_mode_keeps_the_single_action_and_seeds_the_default_double() {
    let mut cfg = Config::default();
    cfg.set_binding("dev", ButtonId::Back, Binding::Single(Action::Copy));
    cfg.set_double_press_mode("dev", ButtonId::Back, true);

    assert_eq!(
        cfg.double_press("dev", ButtonId::Back),
        Some(&DoublePressBinding::new(
            Action::Copy,
            default_binding(ButtonId::Back),
        ))
    );
}

#[test]
fn double_press_mode_on_an_unbound_button_leaves_the_second_press_empty() {
    let mut cfg = Config::default();
    cfg.set_double_press_mode("dev", ButtonId::Forward, true);

    let binding = cfg
        .double_press("dev", ButtonId::Forward)
        .expect("double press");
    assert_eq!(binding.single(), &default_binding(ButtonId::Forward));
    assert_eq!(binding.double(), &Action::None);
}

#[test]
fn editing_one_press_leaves_the_other_and_survives_a_save() {
    let mut cfg = Config::default();
    cfg.set_binding("dev", ButtonId::Back, Binding::Single(Action::Paste));
    cfg.set_double_press_mode("dev", ButtonId::Back, true);
    cfg.set_double_press_action("dev", ButtonId::Back, PressCount::Single, Action::Copy);

    let loaded = write_and_read(&cfg);
    let binding = loaded
        .double_press("dev", ButtonId::Back)
        .expect("double press");
    assert_eq!(binding.single(), &Action::Copy);
    assert_eq!(binding.double(), &default_binding(ButtonId::Back));
}

#[test]
fn a_press_edit_never_promotes_a_single_binding() {
    let mut cfg = Config::default();
    cfg.set_binding("dev", ButtonId::Back, Binding::Single(Action::Copy));
    cfg.set_double_press_action("dev", ButtonId::Back, PressCount::Double, Action::Paste);

    assert_eq!(
        cfg.stored_bindings("dev").get(&ButtonId::Back),
        Some(&Binding::Single(Action::Copy))
    );
}

#[test]
fn leaving_double_press_mode_keeps_the_single_press() {
    let mut cfg = Config::default();
    cfg.set_binding(
        "dev",
        ButtonId::Back,
        Binding::DoublePress(DoublePressBinding::new(Action::Copy, Action::BrowserBack)),
    );
    cfg.set_double_press_mode("dev", ButtonId::Back, false);

    assert_eq!(
        cfg.stored_bindings("dev").get(&ButtonId::Back),
        Some(&Binding::Single(Action::Copy))
    );
}

#[test]
fn double_press_from_gesture_mode_stashes_the_map() {
    let mut cfg = Config::default();
    cfg.set_gesture_mode("dev", ButtonId::Back, true);
    cfg.set_gesture_direction("dev", ButtonId::Back, GestureDirection::Up, Action::Copy);
    cfg.set_double_press_mode("dev", ButtonId::Back, true);
    assert!(cfg.double_press("dev", ButtonId::Back).is_some());

    cfg.set_gesture_mode("dev", ButtonId::Back, true);
    match cfg.stored_bindings("dev").get(&ButtonId::Back) {
        Some(Binding::Gesture(map)) => {
            assert_eq!(map.get(&GestureDirection::Up), Some(&Action::Copy));
        }
        other => panic!("expected the stashed gesture map back, got {other:?}"),
    }
}
