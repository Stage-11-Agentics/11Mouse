use super::*;
use ActionRingSlot as S;

const ALL: fn(ActionRingSlot) -> bool = |_| true;

/// The rose as shipped: a 16 pt lean and a break at 340 pt.
fn stock() -> Arming {
    Arming::new(Rose::new(16, Some(340)))
}

#[test]
fn each_compass_direction_picks_its_own_slot() {
    let d = std::f32::consts::FRAC_1_SQRT_2;
    for (dx, dy, slot) in [
        (0.0, -1.0, S::Top),
        (d, -d, S::TopRight),
        (1.0, 0.0, S::Right),
        (d, d, S::BottomRight),
        (0.0, 1.0, S::Bottom),
        (-d, d, S::BottomLeft),
        (-1.0, 0.0, S::Left),
        (-d, -d, S::TopLeft),
    ] {
        assert_eq!(sector(dx, dy), slot, "({dx}, {dy})");
        // Distance never matters, only direction.
        assert_eq!(sector(dx * 900.0, dy * 900.0), slot);
    }
}

#[test]
fn a_sector_spans_22_5_degrees_either_side_of_its_point() {
    let at = |degrees: f32| {
        let radians = degrees.to_radians();
        sector(radians.cos(), radians.sin())
    };
    // East is 0°, and screen Y down makes positive angles clockwise.
    assert_eq!(at(22.0), S::Right);
    assert_eq!(at(23.0), S::BottomRight);
    assert_eq!(at(-22.0), S::Right);
    assert_eq!(at(-23.0), S::TopRight);
    assert_eq!(at(-67.0), S::TopRight);
    assert_eq!(at(-68.0), S::Top);
    assert_eq!(at(179.0), S::Left);
    assert_eq!(at(-179.0), S::Left);
}

#[test]
fn a_slot_arms_at_the_lean_and_lets_go_only_back_inside_the_hub() {
    let mut arming = stock();
    assert_eq!(arming.follow((0.0, -15.9), ALL), None, "short of the lean");
    assert_eq!(arming.follow((0.0, -16.0), ALL), Some(S::Top), "arms");
    assert_eq!(
        arming.follow((0.0, -14.0), ALL),
        None,
        "still armed: no tick"
    );
    assert_eq!(arming.armed(), Some(S::Top));
    assert_eq!(arming.follow((0.0, -13.0), ALL), None);
    assert_eq!(arming.armed(), Some(S::Top), "13 pt still holds it");
    arming.follow((0.0, -12.9), ALL);
    assert_eq!(arming.armed(), None, "lets go under 13 pt, inside the hub");
    arming.follow((0.0, -15.0), ALL);
    assert_eq!(arming.armed(), None, "re-arming needs the full lean again");
}

#[test]
fn the_middle_arms_nothing_from_the_start() {
    let mut arming = stock();
    assert_eq!(arming.armed(), None, "opens with nothing armed");
    arming.follow((10.0, -11.0), ALL);
    assert_eq!(arming.armed(), None, "still inside the hub");
}

#[test]
fn past_340_pt_the_line_breaks_and_mends_only_under_328() {
    let mut arming = stock();
    assert_eq!(arming.follow((0.0, -340.0), ALL), Some(S::Top), "340 holds");
    arming.follow((0.0, -341.0), ALL);
    assert!(arming.broken());
    assert_eq!(arming.armed(), None, "broken: nothing armed");
    arming.follow((0.0, -330.0), ALL);
    assert!(arming.broken(), "no flicker at the break");
    assert_eq!(arming.armed(), None);
    assert_eq!(
        arming.follow((0.0, -327.0), ALL),
        Some(S::Top),
        "mends under 328 and arms, ticking again"
    );
    assert!(!arming.broken());
}

#[test]
fn the_break_follows_the_configured_length_and_none_never_breaks() {
    let mut short = Arming::new(Rose::new(16, Some(200)));
    short.follow((0.0, -201.0), ALL);
    assert!(short.broken(), "a 200 pt break");
    short.follow((0.0, -187.0), ALL);
    assert_eq!(short.armed(), Some(S::Top), "mends 12 pt inside it");

    let mut endless = Arming::new(Rose::new(16, None));
    assert_eq!(endless.follow((0.0, -5000.0), ALL), Some(S::Top));
    assert!(!endless.broken(), "no break configured");
}

#[test]
fn the_break_counts_from_the_press_point_in_any_direction() {
    let mut arming = stock();
    arming.follow((245.0, 245.0), ALL);
    assert!(arming.broken(), "346 pt out on the diagonal");
    arming.follow((230.0, 230.0), ALL);
    assert_eq!(arming.armed(), Some(S::BottomRight), "325 pt: mended");
}

#[test]
fn swinging_to_another_sector_while_armed_ticks_once_for_the_new_slot() {
    let mut arming = stock();
    assert_eq!(arming.follow((0.0, -40.0), ALL), Some(S::Top));
    assert_eq!(arming.follow((40.0, 0.0), ALL), Some(S::Right));
    assert_eq!(arming.follow((200.0, 2.0), ALL), None, "same slot, far out");
    assert_eq!(arming.armed(), Some(S::Right));
}

#[test]
fn an_empty_sector_arms_nothing() {
    let mut arming = stock();
    let no_top = |slot: ActionRingSlot| slot != S::Top;
    assert_eq!(arming.follow((0.0, -200.0), no_top), None);
    assert_eq!(arming.armed(), None);
    assert_eq!(arming.follow((200.0, 0.0), no_top), Some(S::Right));
    arming.follow((0.0, -200.0), no_top);
    assert_eq!(arming.armed(), None, "moving onto an empty sector disarms");
}

#[test]
fn a_click_lands_on_a_wedge_between_the_hub_and_the_rim() {
    let rose = Rose::new(16, Some(340));
    assert_eq!(rose.slot_at((0.0, -47.0), ALL), Some(S::Top));
    assert_eq!(rose.slot_at((0.0, -10.0), ALL), None, "the hub cancels");
    assert!(rose.in_hub((0.0, -10.0)) && !rose.in_hub((0.0, -16.0)));
    assert_eq!(rose.slot_at((0.0, -80.0), ALL), None, "outside the disc");
    assert_eq!(rose.slot_at((30.0, 30.0), ALL), Some(S::BottomRight));
    assert_eq!(rose.slot_at((0.0, -47.0), |slot| slot != S::Top), None);
}

#[test]
fn every_glyph_sits_in_its_own_sector() {
    let rose = Rose::new(16, Some(340));
    for slot in ActionRingSlot::ALL {
        let (x, y) = Rose::slot_centre(slot);
        assert_eq!(sector(x, y), slot);
        assert_eq!(rose.slot_at((x, y), ALL), Some(slot));
    }
}

#[test]
fn the_rose_opens_on_the_press_point_away_from_the_edges() {
    assert_eq!(
        Rose::centre_on((800.0, 500.0), (1600.0, 1000.0)),
        (800.0, 500.0)
    );
}

#[test]
fn near_an_edge_the_rose_is_pulled_in_whole() {
    let display = (1600.0, 1000.0);
    let extent = Rose::extent();
    for press in [(0.0, 0.0), (1600.0, 1000.0), (3.0, 990.0), (1599.0, 2.0)] {
        let centre = Rose::centre_on(press, display);
        assert!(centre.0 + extent.left >= 0.0, "{press:?} left");
        assert!(centre.1 + extent.top >= 0.0, "{press:?} top");
        assert!(centre.0 + extent.right() <= display.0, "{press:?} right");
        assert!(centre.1 + extent.bottom() <= display.1, "{press:?} bottom");
    }
}

#[test]
fn the_readout_sits_under_the_disc_and_inside_the_extent() {
    let extent = Rose::extent();
    assert!(extent.width >= READOUT_W);
    assert!(extent.bottom() >= READOUT_TOP + READOUT_H);
    let window = Rose::click_window();
    assert!(window.left < extent.left && window.right() > extent.right());
}

#[test]
fn a_click_window_near_an_edge_stays_on_the_display() {
    let display = (1600.0, 1000.0);
    let centre = Rose::centre_on((0.0, 0.0), display);
    let placed = window_on_display(Rose::click_window(), centre, display);
    assert!(placed.left >= 0.0 && placed.top >= 0.0);
    assert!(placed.right() <= display.0 && placed.bottom() <= display.1);
    // Away from the edges it is centred on the rose.
    let placed = window_on_display(Rose::click_window(), (800.0, 500.0), display);
    assert!((placed.left - (800.0 + Rose::click_window().left)).abs() < 1e-3);
}
