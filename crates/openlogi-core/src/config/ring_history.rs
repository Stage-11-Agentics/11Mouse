//! Who last changed each slot of the Actions Ring, and when.
//!
//! The ring has two editors: a person in the settings app, and whoever edits
//! `config.toml` directly, usually their agent. The history sits beside the
//! config as `ring-history.toml`, one entry per slot, so either can find out
//! whose change a slot carries. Nothing reads it back into the ring, and
//! failing to write it never fails a save.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use toml::value::Datetime;

use super::{Config, file::write_atomic};
use crate::binding::{ActionRingConfig, ActionRingLayout};

const HISTORY_FILE: &str = "ring-history.toml";

const HEADER: &str = "\
# Who last changed each slot of the Actions Ring, and when. Written by 11mouse;
# editing it changes nothing. Times are UTC.
#   by = \"settings\"  the settings app
#   by = \"file\"      config.toml was edited directly, by an agent or in an editor
# A slot with no `by` has not changed since `since`. One with no `value` is empty.

";

/// Which of the ring's two editors made a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Editor {
    /// The settings app, through [`super::ConfigFile::save`].
    Settings,
    /// Anything that wrote `config.toml` itself.
    File,
}

#[derive(Debug, Error)]
pub(super) enum HistoryError {
    #[error("could not access {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("could not write the history as TOML: {0}")]
    Serialize(#[from] toml::ser::Error),
    #[error("could not format a time: {0}")]
    Time(#[from] time::error::Format),
}

/// One slot's last change. `value` is last: TOML writes tables after scalars.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct SlotRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<Editor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<Datetime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<toml::Value>,
}

/// The history file. Slots are keyed by their path in `config.toml`, such as
/// `action_ring.default.slots.Top`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct RingHistory {
    since: Datetime,
    #[serde(default)]
    slots: BTreeMap<String, SlotRecord>,
}

type Slots = BTreeMap<String, toml::Value>;

impl RingHistory {
    /// Start tracking from the ring as it is: nobody is credited with it.
    fn start(config: &Config, now: SystemTime) -> Result<Self, HistoryError> {
        let slots = slots_of(config, |_| true)?
            .into_iter()
            .map(|(key, value)| {
                let value = Some(value);
                (
                    key,
                    SlotRecord {
                        value,
                        ..SlotRecord::default()
                    },
                )
            })
            .collect();
        Ok(Self {
            since: datetime(now)?,
            slots,
        })
    }

    /// Credit `by` with every slot of `config` that differs from the record.
    fn record(&mut self, config: &Config, by: Editor, at: SystemTime) -> Result<(), HistoryError> {
        let at = datetime(at)?;
        let mut current = slots_of(config, |ring| {
            self.slots.keys().any(|key| key.starts_with(ring))
        })?;
        for (key, record) in &mut self.slots {
            let value = current.remove(key);
            if record.value != value {
                *record = SlotRecord {
                    by: Some(by),
                    at: Some(at),
                    value,
                };
            }
        }
        for (key, value) in current {
            self.slots.insert(
                key,
                SlotRecord {
                    by: Some(by),
                    at: Some(at),
                    value: Some(value),
                },
            );
        }
        Ok(())
    }
}

/// Bring the history beside `config_path` up to `config`, crediting `by`.
///
/// `before` is the config the change was made to, for a history that has to
/// start here.
pub(super) fn update(
    config_path: &Path,
    before: &Config,
    config: &Config,
    by: Editor,
    at: SystemTime,
) -> Result<(), HistoryError> {
    let path = config_path.with_file_name(HISTORY_FILE);
    let io_error = |source| HistoryError::Io {
        path: path.clone(),
        source,
    };
    let stored = match fs::read_to_string(&path) {
        Ok(text) => toml::from_str::<RingHistory>(&text)
            .inspect_err(|error| {
                tracing::warn!(%error, path = %path.display(), "ring history is unreadable; starting over");
            })
            .ok(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(io_error(error)),
    };
    let mut history = match &stored {
        Some(stored) => stored.clone(),
        None => RingHistory::start(before, SystemTime::now())?,
    };
    history.record(config, by, at)?;
    if stored.as_ref() == Some(&history) {
        return Ok(());
    }
    let body = format!("{HEADER}{}", toml::to_string_pretty(&history)?);
    write_atomic(&path, body.as_bytes()).map_err(io_error)
}

/// Every filled slot of every ring in `config`. A ring still at its built-in
/// default is left out, as `config.toml` leaves it out, unless `tracked` says
/// the history already follows it.
fn slots_of(config: &Config, tracked: impl Fn(&str) -> bool) -> Result<Slots, HistoryError> {
    let mut slots = Slots::new();
    if let Some(shared) = &config.action_ring {
        add_ring(&mut slots, "action_ring.", shared)?;
    }
    for (key, device) in &config.devices {
        let ring = format!("devices.{key:?}.action_ring.");
        if !device.action_ring.is_default() || tracked(&ring) {
            add_ring(&mut slots, &ring, &device.action_ring)?;
        }
    }
    Ok(slots)
}

fn add_ring(slots: &mut Slots, ring: &str, config: &ActionRingConfig) -> Result<(), HistoryError> {
    let mut add = |layout: &str, content: &ActionRingLayout| -> Result<(), HistoryError> {
        for (slot, value) in toml::Table::try_from(&content.slots)? {
            slots.insert(format!("{ring}{layout}.slots.{slot}"), value);
        }
        Ok(())
    };
    add("default", &config.default)?;
    for (app, layout) in &config.per_app {
        add(&format!("per_app.{app:?}"), layout)?;
    }
    Ok(())
}

/// `at` as a TOML date-time in UTC, to the second.
fn datetime(at: SystemTime) -> Result<Datetime, HistoryError> {
    let at = OffsetDateTime::from(at);
    let at = at.replace_nanosecond(0).unwrap_or(at);
    let text = at.format(&Rfc3339)?;
    text.parse()
        .map_err(|_| HistoryError::Time(time::error::Format::InvalidComponent("date-time")))
}
