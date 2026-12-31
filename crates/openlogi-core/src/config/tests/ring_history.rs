//! The ring history: who last changed each slot, and when.

use std::path::{Path, PathBuf};

use super::*;
use crate::binding::{Action, ActionRingLayout, ActionRingSlot, RingAction};

const TOP: &str = "action_ring.default.slots.Top";
const LEFT: &str = "action_ring.default.slots.Left";

const RING: &str = r#"schema_version = 7

[action_ring.default.slots.Top]
action = "NewTab"

[action_ring.default.slots.Left]
action = "Undo"
"#;

fn history(path: &Path) -> toml::Table {
    fs::read_to_string(path.with_file_name("ring-history.toml"))
        .expect("history file")
        .parse()
        .expect("history is TOML")
}

/// `(by, has a time, has a value)` for one slot.
fn slot(path: &Path, key: &str) -> (Option<String>, bool, bool) {
    let history = history(path);
    let slot = &history["slots"][key];
    (
        slot.get("by")
            .and_then(toml::Value::as_str)
            .map(str::to_owned),
        slot.get("at").is_some_and(toml::Value::is_datetime),
        slot.get("value").is_some(),
    )
}

fn by(editor: &str) -> (Option<String>, bool, bool) {
    (Some(editor.to_owned()), true, true)
}

fn untouched() -> (Option<String>, bool, bool) {
    (None, false, true)
}

fn ring_file() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("config.toml");
    fs::write(&path, RING).expect("write config");
    (dir, path)
}

/// What the agent does when it starts or reloads.
fn agent_loads(path: &Path) {
    let (config, file) = ConfigFile::load_from_path(path).expect("load");
    file.record_outside_edits(&config);
}

/// What the settings app does when a person picks an action for a slot.
fn person_sets(path: &Path, slot: ActionRingSlot, action: Option<Action>) {
    let (mut config, mut file) = ConfigFile::load_from_path(path).expect("load");
    let action = action.map(|action| RingAction::new(action).expect("ring action"));
    config.set_action_ring_slot("mouse", slot, action);
    file.save(&config).expect("save");
}

#[test]
fn the_ring_it_starts_with_is_credited_to_nobody() {
    let (_dir, path) = ring_file();
    agent_loads(&path);
    assert_eq!(slot(&path, TOP), untouched());
    assert!(history(&path)["since"].is_datetime());
}

#[test]
fn each_editor_is_credited_with_its_own_slot() {
    let (_dir, path) = ring_file();
    agent_loads(&path);

    fs::write(&path, RING.replace("NewTab", "CloseTab")).expect("edit the file");
    agent_loads(&path);
    assert_eq!(slot(&path, TOP), by("file"));
    assert_eq!(slot(&path, LEFT), untouched());

    person_sets(&path, ActionRingSlot::Left, Some(Action::Redo));
    agent_loads(&path);
    assert_eq!(slot(&path, TOP), by("file"));
    assert_eq!(slot(&path, LEFT), by("settings"));

    person_sets(&path, ActionRingSlot::Top, None);
    agent_loads(&path);
    assert_eq!(
        slot(&path, TOP),
        (Some("settings".to_owned()), true, false),
        "an emptied slot keeps who emptied it"
    );
}

#[test]
fn a_file_edit_the_agent_never_saw_is_not_credited_to_the_next_save() {
    let (_dir, path) = ring_file();
    agent_loads(&path);
    fs::write(&path, RING.replace("NewTab", "CloseTab")).expect("edit the file");
    let edited = fs::File::options()
        .write(true)
        .open(&path)
        .expect("open config");
    edited
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000))
        .expect("date the edit");

    person_sets(&path, ActionRingSlot::Left, Some(Action::Redo));

    assert_eq!(slot(&path, TOP), by("file"));
    assert_eq!(slot(&path, LEFT), by("settings"));
    assert_eq!(
        history(&path)["slots"][TOP]["at"]
            .as_datetime()
            .map(ToString::to_string)
            .as_deref(),
        Some("2023-11-14T22:13:20Z"),
        "a file edit is dated by the file, not by when it was noticed"
    );
}

#[test]
fn a_load_or_save_that_leaves_the_ring_alone_leaves_the_history_alone() {
    let (_dir, path) = ring_file();
    agent_loads(&path);
    let before = fs::read_to_string(path.with_file_name("ring-history.toml")).expect("history");

    fs::write(&path, format!("# a comment\n{RING}")).expect("edit the file");
    agent_loads(&path);
    let (mut config, mut file) = ConfigFile::load_from_path(&path).expect("load");
    config.app_settings.check_for_updates = !config.app_settings.check_for_updates;
    file.save(&config).expect("save");

    let after = fs::read_to_string(path.with_file_name("ring-history.toml")).expect("history");
    assert_eq!(before, after);
}

#[test]
fn device_and_app_rings_are_followed_by_their_place_in_the_config() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("config.toml");
    let (mut config, mut file) = ConfigFile::load_from_path(&path).expect("load");
    config.set_action_ring_haptics("quiet", true);
    config
        .action_ring_mut("unit:1")
        .per_app
        .insert("com.apple.Safari".to_owned(), ActionRingLayout::default());
    file.save(&config).expect("save");

    let ring = r#"devices."unit:1".action_ring."#;
    let safari = format!(r#"{ring}per_app."com.apple.Safari".slots.Top"#);
    assert_eq!(slot(&path, &safari), by("settings"));
    let slots = history(&path)["slots"].as_table().expect("slots").clone();
    assert!(
        !slots.keys().any(|key| key.contains("quiet")),
        "a ring at its default is not followed"
    );
}

#[test]
fn a_broken_or_unwritable_history_never_fails_a_save() {
    let (_dir, path) = ring_file();
    let history_path = path.with_file_name("ring-history.toml");
    fs::write(&history_path, "not toml").expect("break the history");
    person_sets(&path, ActionRingSlot::Left, Some(Action::Redo));
    assert_eq!(slot(&path, LEFT), by("settings"));

    fs::remove_file(&history_path).expect("remove");
    fs::create_dir(&history_path).expect("block the history");
    person_sets(&path, ActionRingSlot::Left, Some(Action::Undo));
    assert!(fs::read_to_string(&path).expect("config").contains("Undo"));
}
