use super::*;
use ActionRingSlot as S;
use openlogi_ipc::RingPick;

const ALL: fn(RingPick) -> bool = |_| true;

#[expect(
    clippy::unnecessary_wraps,
    reason = "reads as the Option the arming and hit test return"
)]
const fn near(slot: ActionRingSlot) -> Option<RingPick> {
    Some(RingPick::near(slot))
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "reads as the Option the arming and hit test return"
)]
const fn far(slot: ActionRingSlot) -> Option<RingPick> {
    Some(RingPick::far(slot))
}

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
    assert_eq!(arming.follow((0.0, -16.0), ALL), near(S::Top), "arms");
    assert_eq!(
        arming.follow((0.0, -14.0), ALL),
        None,
        "still armed: no tick"
    );
    assert_eq!(arming.armed(), near(S::Top));
    assert_eq!(arming.follow((0.0, -13.0), ALL), None);
    assert_eq!(arming.armed(), near(S::Top), "13 pt still holds it");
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
    assert_eq!(arming.follow((0.0, -340.0), ALL), near(S::Top), "340 holds");
    arming.follow((0.0, -341.0), ALL);
    assert!(arming.broken());
    assert_eq!(arming.armed(), None, "broken: nothing armed");
    arming.follow((0.0, -330.0), ALL);
    assert!(arming.broken(), "no flicker at the break");
    assert_eq!(arming.armed(), None);
    assert_eq!(
        arming.follow((0.0, -327.0), ALL),
        near(S::Top),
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
    assert_eq!(short.armed(), near(S::Top), "mends 12 pt inside it");

    let mut endless = Arming::new(Rose::new(16, None));
    assert_eq!(endless.follow((0.0, -5000.0), ALL), near(S::Top));
    assert!(!endless.broken(), "no break configured");
}

#[test]
fn the_break_counts_from_the_press_point_in_any_direction() {
    let mut arming = stock();
    arming.follow((245.0, 245.0), ALL);
    assert!(arming.broken(), "346 pt out on the diagonal");
    arming.follow((230.0, 230.0), ALL);
    assert_eq!(arming.armed(), near(S::BottomRight), "325 pt: mended");
}

#[test]
fn swinging_to_another_sector_while_armed_ticks_once_for_the_new_slot() {
    let mut arming = stock();
    assert_eq!(arming.follow((0.0, -40.0), ALL), near(S::Top));
    assert_eq!(arming.follow((40.0, 0.0), ALL), near(S::Right));
    assert_eq!(arming.follow((200.0, 2.0), ALL), None, "same slot, far out");
    assert_eq!(arming.armed(), near(S::Right));
}

#[test]
fn an_empty_sector_arms_nothing() {
    let mut arming = stock();
    let no_top = |pick: RingPick| pick.slot != S::Top;
    assert_eq!(arming.follow((0.0, -200.0), no_top), None);
    assert_eq!(arming.armed(), None);
    assert_eq!(arming.follow((200.0, 0.0), no_top), near(S::Right));
    arming.follow((0.0, -200.0), no_top);
    assert_eq!(arming.armed(), None, "moving onto an empty sector disarms");
}

#[test]
fn a_click_lands_on_a_wedge_between_the_hub_and_the_rim() {
    let rose = Rose::new(16, Some(340));
    assert_eq!(rose.slot_at((0.0, -47.0), ALL), near(S::Top));
    assert_eq!(rose.slot_at((0.0, -10.0), ALL), None, "the hub cancels");
    assert!(rose.in_hub((0.0, -10.0)) && !rose.in_hub((0.0, -16.0)));
    assert_eq!(rose.slot_at((0.0, -80.0), ALL), None, "outside the disc");
    assert_eq!(rose.slot_at((30.0, 30.0), ALL), near(S::BottomRight));
    assert_eq!(rose.slot_at((0.0, -47.0), |pick| pick.slot != S::Top), None);
}

#[test]
fn every_glyph_sits_in_its_own_sector() {
    let rose = Rose::new(16, Some(340));
    for slot in ActionRingSlot::ALL {
        let (x, y) = Rose::slot_centre(slot);
        assert_eq!(sector(x, y), slot);
        assert_eq!(rose.slot_at((x, y), ALL), Some(RingPick::near(slot)));
    }
}

#[test]
fn the_rose_opens_on_the_press_point_away_from_the_edges() {
    assert_eq!(
        Rose::new(16, Some(340)).centre_on((800.0, 500.0), (1600.0, 1000.0)),
        (800.0, 500.0)
    );
}

#[test]
fn near_an_edge_the_rose_is_pulled_in_whole() {
    let display = (1600.0, 1000.0);
    let extent = Rose::new(16, Some(340)).extent();
    for press in [(0.0, 0.0), (1600.0, 1000.0), (3.0, 990.0), (1599.0, 2.0)] {
        let centre = Rose::new(16, Some(340)).centre_on(press, display);
        assert!(centre.0 + extent.left >= 0.0, "{press:?} left");
        assert!(centre.1 + extent.top >= 0.0, "{press:?} top");
        assert!(centre.0 + extent.right() <= display.0, "{press:?} right");
        assert!(centre.1 + extent.bottom() <= display.1, "{press:?} bottom");
    }
}

#[test]
fn the_readout_sits_under_the_disc_and_inside_the_extent() {
    let extent = Rose::new(16, Some(340)).extent();
    assert!(extent.width >= READOUT_W);
    assert!(extent.bottom() >= READOUT_TOP + READOUT_H);
    let window = Rose::new(16, Some(340)).click_window();
    assert!(window.left < extent.left && window.right() > extent.right());
}

#[test]
fn a_click_window_near_an_edge_stays_on_the_display() {
    let display = (1600.0, 1000.0);
    let centre = Rose::new(16, Some(340)).centre_on((0.0, 0.0), display);
    let placed = window_on_display(Rose::new(16, Some(340)).click_window(), centre, display);
    assert!(placed.left >= 0.0 && placed.top >= 0.0);
    assert!(placed.right() <= display.0 && placed.bottom() <= display.1);
    // Away from the edges it is centred on the rose.
    let placed = window_on_display(
        Rose::new(16, Some(340)).click_window(),
        (800.0, 500.0),
        display,
    );
    assert!((placed.left - (800.0 + Rose::new(16, Some(340)).click_window().left)).abs() < 1e-3);
}

/// c11's far row at the stock distances: far slots beyond TopLeft,
/// BottomLeft and BottomRight, arming past 86 pt.
fn with_far_row() -> Arming {
    Arming::new(Rose::new(16, Some(340)).with_far_row(86))
}

const C11_FAR: fn(RingPick) -> bool = |pick| {
    pick.row == RingRow::Near || matches!(pick.slot, S::TopLeft | S::BottomLeft | S::BottomRight)
};

#[test]
fn a_throw_past_86_pt_arms_the_far_slot_and_it_lets_go_under_72() {
    let mut arming = with_far_row();
    let d = std::f32::consts::FRAC_1_SQRT_2;
    let at = |length: f32| (d * length, d * length);
    assert_eq!(arming.follow(at(40.0), C11_FAR), near(S::BottomRight));
    assert_eq!(
        arming.follow(at(86.0), C11_FAR),
        None,
        "86 holds the near slot"
    );
    assert_eq!(
        arming.follow(at(87.0), C11_FAR),
        far(S::BottomRight),
        "past the rim: the far slot, ticking again"
    );
    assert_eq!(arming.follow(at(73.0), C11_FAR), None);
    assert_eq!(arming.armed(), far(S::BottomRight), "no flicker at the rim");
    assert_eq!(
        arming.follow(at(71.0), C11_FAR),
        near(S::BottomRight),
        "back under 72: the near slot"
    );
    arming.follow(at(80.0), C11_FAR);
    assert_eq!(
        arming.armed(),
        near(S::BottomRight),
        "re-arming far needs 86"
    );
    arming.follow(at(339.0), C11_FAR);
    assert_eq!(
        arming.armed(),
        far(S::BottomRight),
        "far right up to the break"
    );
    arming.follow(at(341.0), C11_FAR);
    assert!(
        arming.broken() && arming.armed().is_none(),
        "and broken past it"
    );
}

#[test]
fn a_direction_without_a_far_slot_runs_its_slot_at_any_distance() {
    let mut arming = with_far_row();
    assert_eq!(arming.follow((200.0, 0.0), C11_FAR), near(S::Right));
    assert_eq!(arming.follow((0.0, -300.0), C11_FAR), near(S::Top));
}

#[test]
fn a_rose_without_a_far_row_never_arms_far() {
    let mut arming = stock();
    assert_eq!(arming.follow((0.0, -200.0), ALL), near(S::Top));
    let rose = Rose::new(16, Some(340));
    assert!(!rose.has_far_row());
    assert_eq!(rose.slot_at((0.0, -102.0), ALL), None, "no band to click");
    assert!(
        (rose.readout_top() - READOUT_TOP).abs() < 1e-3,
        "the readout stays put"
    );
}

#[test]
fn a_click_lands_on_a_far_slot_in_the_band_only_where_one_exists() {
    let rose = Rose::new(16, Some(340)).with_far_row(86);
    let d = std::f32::consts::FRAC_1_SQRT_2;
    assert_eq!(
        rose.slot_at((d * 102.0, d * 102.0), C11_FAR),
        far(S::BottomRight)
    );
    assert_eq!(
        rose.slot_at((0.0, -102.0), C11_FAR),
        None,
        "no far slot beyond Top"
    );
    assert_eq!(
        rose.slot_at((0.0, -78.0), C11_FAR),
        None,
        "the gap between disc and band"
    );
    assert_eq!(
        rose.slot_at((0.0, -125.0), C11_FAR),
        None,
        "outside the band"
    );
    assert_eq!(rose.slot_at((0.0, -47.0), C11_FAR), near(S::Top));
}

#[test]
fn a_far_row_moves_the_readout_below_the_band_and_grows_the_window() {
    let plain = Rose::new(16, Some(340));
    let rose = plain.with_far_row(86);
    assert!((rose.readout_top() - 138.0).abs() < 1e-3);
    let extent = rose.extent();
    assert!(extent.top <= -FAR_OUT && extent.left <= -FAR_OUT);
    assert!(extent.bottom() >= 138.0 + READOUT_H);
    assert!(rose.click_window().width > plain.click_window().width);
    for slot in ActionRingSlot::ALL {
        let (x, y) = Rose::far_slot_centre(slot);
        assert_eq!(rose.slot_at((x, y), ALL), far(slot));
    }
}
