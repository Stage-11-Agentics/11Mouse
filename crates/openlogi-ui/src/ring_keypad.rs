//! The Actions Ring keypad: the geometry both GPUI processes draw the ring
//! with.
//!
//! The overlay opens the ring as a three-by-three keypad under the cursor, and
//! the settings app previews the same keypad in its ring editor. The cell
//! size, the gap, the sheet around the keypad and its readout row, the glyph
//! sizes, where each of the eight positions sits and the compass code its
//! readout shows are decided here once, so the preview cannot drift from the
//! ring it edits. Window placement and colours stay with each frontend.

use openlogi_core::binding::ActionRingSlot;

/// Edge of one square keypad cell.
pub const CELL: f32 = 48.0;
/// Space between neighbouring cells.
pub const GAP: f32 = 8.0;
/// Edge of the whole keypad: three cells and the two gaps between them.
pub const GRID: f32 = 3.0 * CELL + 2.0 * GAP;
/// Padding of the sheet the keypad sits on, on every side of the keypad.
pub const SHEET_PAD: f32 = 10.0;
/// Height of the ruled readout row under the keypad, below a 1 px rule.
pub const READOUT_H: f32 = 28.0;
/// Width the readout reserves for the widest compass code (`NE`), so the
/// action name beside it never moves.
pub const COMPASS_W: f32 = 18.0;
/// Edge of a populated cell's action glyph.
pub const GLYPH: f32 = 22.0;
/// Edge of the cancel mark in the centre cell.
pub const CANCEL_GLYPH: f32 = 16.0;

/// Keypad column and row of a ring position, each in `-1..=1`, with the
/// centre (cancel) cell at `(0, 0)` and rows counting down the screen. The
/// eight positions sit one gap away from the centre, so the travel from the
/// cursor to any action is a single cell.
#[must_use]
pub const fn grid_position(slot: ActionRingSlot) -> (f32, f32) {
    match slot {
        ActionRingSlot::Top => (0.0, -1.0),
        ActionRingSlot::TopRight => (1.0, -1.0),
        ActionRingSlot::Right => (1.0, 0.0),
        ActionRingSlot::BottomRight => (1.0, 1.0),
        ActionRingSlot::Bottom => (0.0, 1.0),
        ActionRingSlot::BottomLeft => (-1.0, 1.0),
        ActionRingSlot::Left => (-1.0, 0.0),
        ActionRingSlot::TopLeft => (-1.0, -1.0),
    }
}

/// Top-left corner of the cell at `column`, `row` (each in `-1..=1`),
/// measured from the keypad's own top-left corner.
#[must_use]
pub const fn cell_offset(column: f32, row: f32) -> (f32, f32) {
    ((column + 1.0) * (CELL + GAP), (row + 1.0) * (CELL + GAP))
}

/// The compass code a ring readout shows for a position: `N`, `NE`, … `NW`.
#[must_use]
pub const fn compass(slot: ActionRingSlot) -> &'static str {
    match slot {
        ActionRingSlot::Top => "N",
        ActionRingSlot::TopRight => "NE",
        ActionRingSlot::Right => "E",
        ActionRingSlot::BottomRight => "SE",
        ActionRingSlot::Bottom => "S",
        ActionRingSlot::BottomLeft => "SW",
        ActionRingSlot::Left => "W",
        ActionRingSlot::TopLeft => "NW",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every position owns its own cell around the centre, and none of them
    /// takes the centre, which belongs to cancel.
    #[test]
    fn positions_fill_the_ring_around_the_centre() {
        let cells: Vec<(f32, f32)> = ActionRingSlot::ALL.into_iter().map(grid_position).collect();
        for (index, cell) in cells.iter().enumerate() {
            for other in &cells[index + 1..] {
                assert_ne!(cell, other, "two positions share a cell");
            }
        }
        assert!(
            !cells.contains(&(0.0, 0.0)),
            "a position took the cancel cell"
        );
        assert!(
            cells.iter().all(|(column, row)| {
                (-1.0..=1.0).contains(column) && (-1.0..=1.0).contains(row)
            })
        );
    }

    /// A keypad cell sits where its compass code says, with screen Y down.
    #[test]
    fn grid_matches_compass() {
        for slot in ActionRingSlot::ALL {
            let (column, row) = grid_position(slot);
            let code = compass(slot);
            assert_eq!(code.contains('N'), row < 0.0, "{code}");
            assert_eq!(code.contains('S'), row > 0.0, "{code}");
            assert_eq!(code.contains('E'), column > 0.0, "{code}");
            assert_eq!(code.contains('W'), column < 0.0, "{code}");
        }
    }

    /// The corner cells touch the keypad's edges, and the centre cell is
    /// centred, so a frontend that places the keypad places every cell.
    #[test]
    fn cell_offsets_span_the_grid() {
        assert_eq!(cell_offset(-1.0, -1.0), (0.0, 0.0));
        assert_eq!(cell_offset(1.0, 1.0), (GRID - CELL, GRID - CELL));
        assert_eq!(
            cell_offset(0.0, 0.0),
            ((GRID - CELL) / 2.0, (GRID - CELL) / 2.0)
        );
    }
}
