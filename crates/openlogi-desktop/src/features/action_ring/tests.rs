use gpui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, size};
use openlogi_core::config::Config;

use super::*;
use crate::services::assets::AssetResolver;
use crate::state::Sources;

fn open_panel(cx: &mut TestAppContext) -> (Entity<ActionRingPanel>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        let resolver = AssetResolver::new();
        let (commands, _receiver) = tokio::sync::mpsc::unbounded_channel();
        let state =
            cx.new(|_| AppState::new(Sources::in_memory(Config::ephemeral(), &resolver, commands)));
        AppState::set_global(state, cx);
    });
    let (view, cx) = cx.add_window_view(|_, cx| ActionRingPanel::new(cx));
    cx.simulate_resize(size(px(900.), px(900.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (view, cx)
}

/// The debug selectors of the slot cells, by [`ActionRingSlot::index`].
const SLOT_SELECTORS: [&str; 8] = [
    "action-ring-slot-0",
    "action-ring-slot-1",
    "action-ring-slot-2",
    "action-ring-slot-3",
    "action-ring-slot-4",
    "action-ring-slot-5",
    "action-ring-slot-6",
    "action-ring-slot-7",
];

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not drawn"))
}

/// Layout positions may land between device pixels; half a pixel is the
/// tolerance for "the same place".
fn assert_near(actual: Pixels, expected: f32, what: &str) {
    assert!(
        (f32::from(actual) - expected).abs() < 0.5,
        "{what}: {actual:?}, expected {expected}"
    );
}

/// The editor draws the overlay's keypad number for number: the same grid,
/// every slot in the cell the overlay puts it in, and the ruled readout row
/// under it, so what a user arranges here is what opens under the cursor.
#[gpui::test]
fn the_editor_keypad_is_the_overlay_keypad(cx: &mut TestAppContext) {
    let (view, cx) = open_panel(cx);

    let keypad = bounds(cx, "action-ring-keypad");
    assert_near(keypad.size.width, GRID, "keypad width");
    assert_near(keypad.size.height, GRID, "keypad height");

    for slot in ActionRingSlot::ALL {
        let cell = bounds(cx, SLOT_SELECTORS[slot.index()]);
        let (column, row) = grid_position(slot);
        let (left, top) = cell_offset(column, row);
        assert_near(cell.origin.x - keypad.origin.x, left, "cell left");
        assert_near(cell.origin.y - keypad.origin.y, top, "cell top");
        assert_near(cell.size.width, CELL, "cell width");
        assert_near(cell.size.height, CELL, "cell height");
    }

    let readout = bounds(cx, "action-ring-readout");
    assert_near(readout.size.height, READOUT_H, "readout height");
    // Under the keypad's bottom padding and the 1 px rule.
    assert_near(
        readout.origin.y - keypad.bottom_left().y,
        KEYPAD_PAD + 1.0,
        "readout top",
    );

    drop(view);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
}

/// A click on a keypad cell selects that slot for the action library.
#[gpui::test]
fn clicking_a_keypad_cell_selects_its_slot(cx: &mut TestAppContext) {
    let (view, cx) = open_panel(cx);
    assert_eq!(
        view.read_with(cx, |panel, _| panel.selected_slot),
        ActionRingSlot::Top
    );

    let cell = bounds(cx, SLOT_SELECTORS[ActionRingSlot::BottomLeft.index()]);
    cx.simulate_click(cell.center(), Modifiers::default());

    assert_eq!(
        view.read_with(cx, |panel, _| panel.selected_slot),
        ActionRingSlot::BottomLeft
    );

    drop(view);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
}
