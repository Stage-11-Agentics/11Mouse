//! Double-press mode: which buttons of a device time a second press, and the
//! edits that take a button into and out of that mode.
//!
//! Like gesture mode, the mode is read from the binding shape: a stored
//! [`Binding::DoublePress`] is the whole fact.

use super::Config;
use crate::binding::{
    Action, Binding, ButtonId, DoublePressBinding, PressCount, default_binding, default_binding_for,
};

impl Config {
    /// `button`'s double-press binding on `device_key`, when it has one.
    #[must_use]
    pub fn double_press(&self, device_key: &str, button: ButtonId) -> Option<&DoublePressBinding> {
        match self.devices.get(device_key)?.bindings.get(&button)? {
            Binding::DoublePress(binding) => Some(binding),
            _ => None,
        }
    }

    /// Turn double-press mode on or off for one button.
    ///
    /// On: the button's current plain-click action becomes the single press,
    /// and the second press starts at the button's canonical
    /// [`default_binding`] (browser back on Back), or [`Action::None`] when
    /// that is already the single press. A gesture map is stashed in
    /// [`DeviceConfig::disabled_gestures`] first, so turning gestures back on
    /// restores it.
    ///
    /// Off: demote to a [`Binding::Single`] of the single press.
    ///
    /// [`DeviceConfig::disabled_gestures`]: super::DeviceConfig::disabled_gestures
    pub fn set_double_press_mode(&mut self, device_key: &str, button: ButtonId, enabled: bool) {
        let device = self.devices.entry(device_key.to_string()).or_default();
        let current = device
            .bindings
            .get(&button)
            .cloned()
            .unwrap_or_else(|| default_binding_for(button));
        let next = match (enabled, current) {
            (true, Binding::DoublePress(_)) | (false, Binding::Single(_)) => return,
            (true, current) => {
                if let Binding::Gesture(map) = &current {
                    device.disabled_gestures.insert(button, map.clone());
                }
                let single = current.click_action();
                let double = Some(default_binding(button))
                    .filter(|double| *double != single)
                    .unwrap_or(Action::None);
                Binding::DoublePress(DoublePressBinding::new(single, double))
            }
            (false, Binding::DoublePress(binding)) => Binding::Single(binding.single().clone()),
            (false, _) => return,
        };
        device.bindings.insert(button, next);
    }

    /// Record `action` for one press of `button`'s double-press binding. A
    /// no-op when the button is not in double-press mode, so a stray edit
    /// never promotes it.
    pub fn set_double_press_action(
        &mut self,
        device_key: &str,
        button: ButtonId,
        press: PressCount,
        action: Action,
    ) {
        if let Some(Binding::DoublePress(binding)) = self
            .devices
            .get_mut(device_key)
            .and_then(|device| device.bindings.get_mut(&button))
        {
            binding.set_action(press, action);
        }
    }
}
