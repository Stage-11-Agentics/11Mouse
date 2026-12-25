//! The shared Actions Ring: one top-level ring that every device opens.

use super::*;
use crate::binding::{
    Action, ActionRingConfig, ActionRingLayout, ActionRingLook, ActionRingSlot, ActionRingStyle,
    DEFAULT_ROSE_BREAK_AT, DEFAULT_ROSE_FAR_AT, DEFAULT_ROSE_LEAN, ROSE_BREAK_AT_MIN,
    ROSE_FAR_AT_MIN, ROSE_LEAN_RANGE, RingAction,
};

fn shared() -> Config {
    Config {
        action_ring: Some(ActionRingConfig::default()),
        ..Config::default()
    }
}

fn new_tab() -> RingAction {
    RingAction::new(Action::NewTab).expect("new tab must be a valid ring action")
}

#[test]
fn without_a_shared_ring_each_device_keeps_its_own() {
    let mut cfg = Config::default();
    cfg.set_action_ring_slot("mouse", ActionRingSlot::Top, Some(new_tab()));
    assert_eq!(
        cfg.action_ring("mouse").default.slots[&ActionRingSlot::Top].action(),
        &Action::NewTab
    );
    assert_ne!(cfg.action_ring("trackball"), cfg.action_ring("mouse"));
    assert!(cfg.action_ring.is_none());
}

#[test]
fn a_shared_ring_wins_over_every_device_ring() {
    let mut cfg = Config::default();
    cfg.set_action_ring_haptics("mouse", false);
    cfg.action_ring = Some(ActionRingConfig::default());
    cfg.set_action_ring_slot("trackball", ActionRingSlot::Top, Some(new_tab()));

    let mouse = cfg.action_ring("mouse");
    assert_eq!(mouse, cfg.action_ring("trackball"));
    assert_eq!(mouse, cfg.action_ring("never-seen"));
    assert_eq!(
        mouse.default.slots[&ActionRingSlot::Top].action(),
        &Action::NewTab
    );
    assert!(mouse.haptics, "the device's own ring no longer applies");
    assert!(
        !cfg.devices.contains_key("trackball"),
        "an edit to the shared ring creates no device entry"
    );
}

#[test]
fn edits_through_any_device_reach_the_shared_ring() {
    let mut cfg = shared();
    cfg.action_ring_mut("mouse")
        .per_app
        .insert("com.example".to_owned(), ActionRingLayout::default());
    cfg.set_action_ring_enabled("trackball", false);

    let shared = cfg.action_ring.as_ref().expect("shared ring");
    assert!(shared.per_app.contains_key("com.example"));
    assert!(!shared.enabled);
}

#[test]
fn shared_ring_roundtrips_and_is_omitted_when_unset() {
    let mut cfg = Config::default();
    let text = toml::to_string(&cfg).expect("serialize");
    assert!(!text.contains("action_ring"));

    cfg.action_ring = Some(ActionRingConfig::default());
    cfg.set_action_ring_slot("mouse", ActionRingSlot::Top, Some(new_tab()));
    let restored = write_and_read(&cfg);
    assert_eq!(restored.action_ring, cfg.action_ring);
    assert_eq!(restored.action_ring("trackball"), cfg.action_ring("mouse"));
}

#[test]
fn a_ring_without_style_keys_is_the_default_rose() {
    let cfg: Config = toml::from_str(
        "schema_version = 7\n[action_ring]\nenabled = true\n[action_ring.default.slots.Top]\naction = \"NewTab\"\n",
    )
    .expect("parse");
    let ring = cfg.action_ring("mouse");
    assert_eq!(ring.style, ActionRingStyle::Rose);
    assert_eq!(
        ring.look(),
        ActionRingLook::Rose {
            lean: DEFAULT_ROSE_LEAN,
            break_at: Some(DEFAULT_ROSE_BREAK_AT),
            far_at: DEFAULT_ROSE_FAR_AT,
        }
    );
    let written: toml::Table = toml::to_string(&cfg)
        .expect("serialize")
        .parse()
        .expect("reparse");
    let ring = written["action_ring"].as_table().expect("ring table");
    for key in ["style", "lean", "break_at", "far_at"] {
        assert!(!ring.contains_key(key), "{key} written at its default");
    }
}

#[test]
fn a_keypad_ring_is_written_out_and_survives_a_roundtrip() {
    let mut cfg = shared();
    cfg.set_action_ring_style("mouse", ActionRingStyle::Keypad);
    assert_eq!(cfg.action_ring("trackball").look(), ActionRingLook::Keypad);
    let written: toml::Table = toml::to_string(&cfg)
        .expect("serialize")
        .parse()
        .expect("reparse");
    assert_eq!(written["action_ring"]["style"].as_str(), Some("keypad"));
    assert_eq!(
        write_and_read(&cfg).action_ring("mouse").look(),
        ActionRingLook::Keypad
    );

    // The same choice on a device's own ring, with no shared one.
    let mut own = Config::default();
    own.set_action_ring_style("mouse", ActionRingStyle::Keypad);
    let restored = write_and_read(&own);
    assert_eq!(restored.action_ring("mouse").look(), ActionRingLook::Keypad);
    assert_ne!(
        restored.action_ring("trackball").look(),
        ActionRingLook::Keypad,
        "another device keeps the default rose"
    );
}

#[test]
fn a_rose_ring_parses_and_roundtrips() {
    let cfg: Config = toml::from_str(
        "schema_version = 7\n[action_ring]\nstyle = \"rose\"\nlean = 20\nbreak_at = 400\n",
    )
    .expect("parse");
    assert_eq!(
        cfg.action_ring("mouse").look(),
        ActionRingLook::Rose {
            lean: 20,
            break_at: Some(400),
            far_at: DEFAULT_ROSE_FAR_AT,
        }
    );
    let restored = write_and_read(&cfg);
    assert_eq!(restored.action_ring, cfg.action_ring);

    let plain: Config =
        toml::from_str("schema_version = 7\n[action_ring]\nstyle = \"rose\"\n").expect("parse");
    assert_eq!(
        plain.action_ring("mouse").look(),
        ActionRingLook::Rose {
            lean: DEFAULT_ROSE_LEAN,
            break_at: Some(DEFAULT_ROSE_BREAK_AT),
            far_at: DEFAULT_ROSE_FAR_AT,
        }
    );
}

#[test]
fn a_rose_lean_is_held_to_its_range() {
    let lean_of = |lean: u8| {
        let ring = ActionRingConfig {
            style: ActionRingStyle::Rose,
            lean,
            ..ActionRingConfig::default()
        };
        match ring.look() {
            ActionRingLook::Rose { lean, .. } => lean,
            ActionRingLook::Keypad => panic!("a rose resolved to the keypad"),
        }
    };
    assert_eq!(lean_of(0), *ROSE_LEAN_RANGE.start());
    assert_eq!(lean_of(16), 16);
    assert_eq!(lean_of(255), *ROSE_LEAN_RANGE.end());
}

#[test]
fn a_rose_break_of_zero_never_breaks_and_a_short_one_is_held_to_the_minimum() {
    let break_of = |break_at: u16| {
        let ring = ActionRingConfig {
            style: ActionRingStyle::Rose,
            break_at,
            ..ActionRingConfig::default()
        };
        match ring.look() {
            ActionRingLook::Rose { break_at, .. } => break_at,
            ActionRingLook::Keypad => panic!("a rose resolved to the keypad"),
        }
    };
    assert_eq!(break_of(0), None);
    assert_eq!(break_of(1), Some(ROSE_BREAK_AT_MIN));
    assert_eq!(break_of(340), Some(340));
    assert_eq!(break_of(u16::MAX), Some(u16::MAX));
}

#[test]
fn an_unknown_style_is_rejected() {
    toml::from_str::<Config>("schema_version = 7\n[action_ring]\nstyle = \"pie\"\n")
        .expect_err("a style the overlay cannot draw");
}

#[test]
fn a_slot_may_hold_one_far_slot_that_roundtrips() {
    let cfg: Config = toml::from_str(concat!(
        "schema_version = 7\n[action_ring]\nstyle = \"rose\"\nfar_at = 90\n",
        "[action_ring.default.slots.Top]\naction = \"Cut\"\n",
        "[action_ring.default.slots.BottomRight]\naction = \"BrowserForward\"\n",
        "[action_ring.default.slots.BottomRight.far]\nicon = \"SelectAll\"\nlabel = \"Return\"\n",
        "[action_ring.default.slots.BottomRight.far.action]\nCustomShortcut = \"Return\"\n",
    ))
    .expect("parse");
    let ring = cfg.action_ring("mouse");
    let entry = &ring.default.slots[&ActionRingSlot::BottomRight];
    assert_eq!(entry.action(), &Action::BrowserForward);
    let far = entry.far().expect("far slot");
    assert_eq!(far.custom_label(), Some("Return"));
    assert!(far.far().is_none());
    assert!(
        ring.default.slots[&ActionRingSlot::Top].far().is_none(),
        "a slot without a far table has none"
    );
    match ring.look() {
        ActionRingLook::Rose { far_at, .. } => assert_eq!(far_at, 90),
        ActionRingLook::Keypad => panic!("a rose resolved to the keypad"),
    }
    assert_eq!(write_and_read(&cfg).action_ring, cfg.action_ring);
}

#[test]
fn a_far_slot_cannot_hold_its_own_far_slot() {
    let error = toml::from_str::<Config>(concat!(
        "schema_version = 7\n[action_ring]\nstyle = \"rose\"\n",
        "[action_ring.default.slots.Top]\naction = \"Cut\"\n",
        "[action_ring.default.slots.Top.far]\naction = \"Copy\"\n",
        "[action_ring.default.slots.Top.far.far]\naction = \"Paste\"\n",
    ))
    .expect_err("a far inside a far");
    assert!(error.to_string().contains("far slot of its own"), "{error}");
}

#[test]
fn a_short_far_at_is_held_to_the_minimum() {
    let ring = ActionRingConfig {
        style: ActionRingStyle::Rose,
        far_at: 1,
        ..ActionRingConfig::default()
    };
    match ring.look() {
        ActionRingLook::Rose { far_at, .. } => assert_eq!(far_at, ROSE_FAR_AT_MIN),
        ActionRingLook::Keypad => panic!("a rose resolved to the keypad"),
    }
}
