//! Theme-aware battery visuals and readouts.
//!
//! The device gallery, detail header, and device-information panel all use
//! this component so charge thresholds, status labels, and the cold-start
//! charging state stay visually consistent. Datasheet Mono: the glyph is a
//! square cell with an ink fill, values are mono, and only a battery that
//! needs the user (low, critical, faulty) takes the orange.

use gpui::{
    App, Bounds, Hsla, IntoElement, ParentElement, PathBuilder, RenderOnce, Styled, Window, canvas,
    fill, outline, point, px, size,
};
use gpui_component::h_flex;
use openlogi_core::device::{BatteryInfo, BatteryLevel, BatteryStatus};

use super::dsm;
use super::theme::{self, Palette, Typography as _};

/// Box reserved for a battery readout: `100%` fits, so the value swaps in
/// place. A charging device with no reading yet shows `—` there and lets the
/// glyph's bolt (and the summary's status word) say it is charging.
const READOUT_W: f32 = 44.;

/// True when a charging device has not supplied a usable percentage yet.
///
/// Some devices cannot gauge charge while under load. On a cold start they
/// report 0% until a later poll, which must not be presented as an empty or
/// critically depleted battery.
pub(crate) fn battery_charging_no_reading(battery: &BatteryInfo) -> bool {
    is_charging(battery.status) && battery.percentage == 0
}

/// Whether a discharging battery should draw the user's attention.
pub(crate) fn battery_needs_attention(battery: &BatteryInfo) -> bool {
    battery.percentage <= 20
        && !matches!(
            battery.status,
            BatteryStatus::Charging | BatteryStatus::ChargingSlow | BatteryStatus::Full
        )
}

/// A battery readout with presentations sized for each desktop context.
#[derive(IntoElement)]
pub(crate) struct BatteryIndicator {
    battery: BatteryInfo,
    presentation: Presentation,
}

#[derive(Clone, Copy)]
enum Presentation {
    Inline,
    Meta { online: bool },
    Summary,
}

impl BatteryIndicator {
    /// The glyph and a mono readout, for the device-detail title bar.
    pub(crate) fn inline(battery: &BatteryInfo) -> Self {
        Self {
            battery: battery.clone(),
            presentation: Presentation::Inline,
        }
    }

    /// The value alone, in mono, for a gallery card's meta row. Its context
    /// (charging, last known) rides the caller's hover tip, see
    /// [`glance_hint`].
    pub(crate) fn meta(battery: &BatteryInfo, online: bool) -> Self {
        Self {
            battery: battery.clone(),
            presentation: Presentation::Meta { online },
        }
    }

    /// A larger readout for the device-information panel.
    pub(crate) fn summary(battery: &BatteryInfo) -> Self {
        Self {
            battery: battery.clone(),
            presentation: Presentation::Summary,
        }
    }
}

impl RenderOnce for BatteryIndicator {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pal = theme::palette(cx);
        match self.presentation {
            Presentation::Inline => inline_readout(&self.battery, pal).into_any_element(),
            Presentation::Meta { online } => {
                meta_readout(&self.battery, online, pal).into_any_element()
            }
            Presentation::Summary => summary_readout(&self.battery, pal).into_any_element(),
        }
    }
}

/// The value's ink: orange when the battery needs the user, the meta colour
/// for a last-known value, the primary text colour otherwise.
fn value_color(battery: &BatteryInfo, online: bool, pal: Palette) -> Hsla {
    if !online {
        pal.text_muted
    } else if needs_user(battery_tone(battery)) {
        theme::accent()
    } else {
        pal.text_primary
    }
}

fn inline_readout(battery: &BatteryInfo, pal: Palette) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_2()
        .child(battery_glyph(battery, pal, GlyphSize::Compact))
        .child(
            dsm::readout(readout_label(battery), px(READOUT_W), pal)
                .text_color(value_color(battery, true, pal)),
        )
}

fn meta_readout(battery: &BatteryInfo, online: bool, pal: Palette) -> impl IntoElement {
    gpui::div()
        .text_placard()
        .whitespace_nowrap()
        .text_color(value_color(battery, online, pal))
        .child(value_label(battery).to_uppercase())
}

/// The glyph at its larger size, the readout, and the status word when there
/// is one to say (charging, full, low, faulty).
fn summary_readout(battery: &BatteryInfo, pal: Palette) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_3()
        .child(battery_glyph(battery, pal, GlyphSize::Summary))
        .child(
            dsm::readout(readout_label(battery), px(READOUT_W), pal)
                .text_color(value_color(battery, true, pal)),
        )
        .children(status_word(battery).map(|word| dsm::mono_label(word, pal)))
}

fn value_label(battery: &BatteryInfo) -> String {
    if battery_charging_no_reading(battery) {
        tr!("device.charging").to_string()
    } else {
        format!("{}%", battery.percentage)
    }
}

/// The value as a boxed readout: the percentage, or `—` while a charging
/// device has no reading yet.
fn readout_label(battery: &BatteryInfo) -> String {
    if battery_charging_no_reading(battery) {
        "—".to_string()
    } else {
        format!("{}%", battery.percentage)
    }
}

/// The word beside a summary readout: what the battery is doing, when it is
/// anything but quietly discharging.
fn status_word(battery: &BatteryInfo) -> Option<gpui::SharedString> {
    match battery.status {
        BatteryStatus::Charging | BatteryStatus::ChargingSlow => Some(tr!("device.charging")),
        BatteryStatus::Full => Some(tr!("device.full")),
        BatteryStatus::Error => Some(tr!("device.battery_error")),
        BatteryStatus::Discharging | BatteryStatus::Unknown => {
            battery_needs_attention(battery).then(|| tr!("device.low_battery"))
        }
    }
}

fn secondary_label(battery: &BatteryInfo) -> Option<gpui::SharedString> {
    if battery_charging_no_reading(battery) {
        None
    } else {
        match battery.status {
            BatteryStatus::Charging | BatteryStatus::ChargingSlow => Some(tr!("device.charging")),
            BatteryStatus::Full => Some(tr!("device.full")),
            BatteryStatus::Error => Some(tr!("device.battery_error")),
            BatteryStatus::Discharging | BatteryStatus::Unknown => {
                battery_needs_attention(battery).then(|| tr!("device.low_battery"))
            }
        }
    }
}

/// Everything a [`BatteryIndicator::meta`] value does not say — the status and
/// last-known words beside the value — for its caller's hover tip.
pub(crate) fn glance_hint(battery: &BatteryInfo, online: bool) -> String {
    match context_label(battery, online) {
        Some(context) => format!("{} · {context}", value_label(battery)),
        None => value_label(battery),
    }
}

fn context_label(battery: &BatteryInfo, online: bool) -> Option<String> {
    match (!online, secondary_label(battery)) {
        (true, Some(status)) => Some(format!("{} · {status}", tr!("device.last_known_battery"))),
        (true, None) => Some(tr!("device.last_known_battery").to_string()),
        (false, Some(status)) => Some(status.to_string()),
        (false, None) => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatteryTone {
    Normal,
    Charging,
    Full,
    Low,
    Critical,
    Error,
}

fn battery_tone(battery: &BatteryInfo) -> BatteryTone {
    match battery.status {
        BatteryStatus::Charging | BatteryStatus::ChargingSlow => BatteryTone::Charging,
        BatteryStatus::Error => BatteryTone::Error,
        BatteryStatus::Full => BatteryTone::Full,
        BatteryStatus::Discharging | BatteryStatus::Unknown => {
            if battery.level == BatteryLevel::Critical {
                BatteryTone::Critical
            } else if battery_needs_attention(battery) {
                BatteryTone::Low
            } else {
                BatteryTone::Normal
            }
        }
    }
}

/// Whether a battery in `tone` needs the user: low, critical, or faulty.
const fn needs_user(tone: BatteryTone) -> bool {
    matches!(
        tone,
        BatteryTone::Low | BatteryTone::Critical | BatteryTone::Error
    )
}

fn tone_color(tone: BatteryTone, pal: Palette) -> Hsla {
    // No green, amber or red: a healthy or charging cell is ink, and only a
    // cell that needs the user takes the orange.
    if needs_user(tone) {
        theme::accent()
    } else {
        pal.ink
    }
}

#[derive(Clone, Copy)]
enum GlyphSize {
    Compact,
    Summary,
}

impl GlyphSize {
    const fn dimensions(self) -> (f32, f32) {
        match self {
            Self::Compact => (27., 14.),
            Self::Summary => (46., 22.),
        }
    }
}

#[derive(Clone, Copy)]
enum GlyphMark {
    None,
    Charging,
    Error,
}

#[derive(Clone, Copy)]
struct GlyphPaint {
    percentage: Option<u8>,
    fill: Hsla,
    outline: Hsla,
    mark: GlyphMark,
    mark_color: Hsla,
    mark_contrast: Hsla,
}

fn battery_glyph(battery: &BatteryInfo, pal: Palette, glyph_size: GlyphSize) -> impl IntoElement {
    let tone = battery_tone(battery);
    let color = tone_color(tone, pal);
    let mark = match battery.status {
        BatteryStatus::Charging | BatteryStatus::ChargingSlow => GlyphMark::Charging,
        BatteryStatus::Error => GlyphMark::Error,
        BatteryStatus::Discharging | BatteryStatus::Full | BatteryStatus::Unknown => {
            GlyphMark::None
        }
    };
    let paint = GlyphPaint {
        percentage: (!battery_charging_no_reading(battery)).then_some(battery.percentage),
        fill: color,
        outline: pal.text_muted,
        mark,
        mark_color: color,
        mark_contrast: pal.page,
    };
    let (width, height) = glyph_size.dimensions();
    canvas(
        move |_, _, _| paint,
        move |bounds, paint, window, _| paint_battery(bounds, paint, window),
    )
    .flex_none()
    .w(px(width))
    .h(px(height))
}

/// Paint the cell: a square 1 px outline, a square terminal, and a square ink
/// fill proportional to the charge, all snapped to whole points. No radius
/// anywhere.
fn paint_battery(bounds: Bounds<gpui::Pixels>, paint: GlyphPaint, window: &mut Window) {
    let width = f32::from(bounds.size.width).round();
    let height = f32::from(bounds.size.height).round();
    let large = height > 14.;
    let cap_width = if large { 3. } else { 2. };
    let body_height = height - 2.;
    let body_width = width - cap_width;
    let body_x = f32::from(bounds.origin.x).round();
    let body_y = f32::from(bounds.origin.y).round() + 1.;
    let body = Bounds {
        origin: point(px(body_x), px(body_y)),
        size: size(px(body_width), px(body_height)),
    };
    let terminal_height = (body_height * 0.38).round();
    let terminal = Bounds {
        origin: point(
            px(body_x + body_width),
            px(body_y + ((body_height - terminal_height) / 2.).round()),
        ),
        size: size(px(cap_width), px(terminal_height)),
    };
    window.paint_quad(fill(terminal, paint.outline));
    window.paint_quad(outline(body, paint.outline, gpui::BorderStyle::default()));

    if let Some(percentage) = paint.percentage.filter(|percentage| *percentage > 0) {
        let inset = 2.;
        let inner_width = body_width - inset * 2.;
        let inner_height = body_height - inset * 2.;
        let fill_width = (inner_width * f32::from(percentage.min(100)) / 100.)
            .round()
            .max(1.);
        let fill_bounds = Bounds {
            origin: point(px(body_x + inset), px(body_y + inset)),
            size: size(px(fill_width), px(inner_height)),
        };
        window.paint_quad(fill(fill_bounds, paint.fill));
    }

    match paint.mark {
        GlyphMark::None => {}
        GlyphMark::Charging => {
            paint_charging_mark(body, mark_color(paint), window);
        }
        GlyphMark::Error => {
            paint_error_mark(body, mark_color(paint), window);
        }
    }
}

fn mark_color(paint: GlyphPaint) -> Hsla {
    if paint.percentage.is_some_and(|percentage| percentage >= 55) {
        paint.mark_contrast
    } else {
        paint.mark_color
    }
}

fn paint_charging_mark(body: Bounds<gpui::Pixels>, color: Hsla, window: &mut Window) {
    let center_x = f32::from(body.origin.x) + f32::from(body.size.width) / 2.;
    let center_y = f32::from(body.origin.y) + f32::from(body.size.height) / 2.;
    let mark_height = f32::from(body.size.height) * 0.76;
    let mark_width = mark_height * 0.54;
    let mut path = PathBuilder::fill();
    path.add_polygon(
        &[
            point(
                px(center_x + mark_width * 0.12),
                px(center_y - mark_height / 2.),
            ),
            point(
                px(center_x - mark_width * 0.42),
                px(center_y + mark_height * 0.05),
            ),
            point(
                px(center_x - mark_width * 0.06),
                px(center_y + mark_height * 0.05),
            ),
            point(
                px(center_x - mark_width * 0.18),
                px(center_y + mark_height / 2.),
            ),
            point(
                px(center_x + mark_width * 0.45),
                px(center_y - mark_height * 0.12),
            ),
            point(
                px(center_x + mark_width * 0.08),
                px(center_y - mark_height * 0.12),
            ),
        ],
        true,
    );
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// An exclamation mark of two square blocks.
fn paint_error_mark(body: Bounds<gpui::Pixels>, color: Hsla, window: &mut Window) {
    let center_x = f32::from(body.origin.x) + f32::from(body.size.width) / 2.;
    let center_y = f32::from(body.origin.y) + f32::from(body.size.height) / 2.;
    let height = f32::from(body.size.height);
    let stroke = (height * 0.13).max(1.).round();
    let line_height = (height * 0.34).round();
    let left = (center_x - stroke / 2.).round();
    window.paint_quad(fill(
        Bounds {
            origin: point(px(left), px((center_y - height * 0.32).round())),
            size: size(px(stroke), px(line_height)),
        },
        color,
    ));
    window.paint_quad(fill(
        Bounds {
            origin: point(px(left), px((center_y + height * 0.2).round())),
            size: size(px(stroke), px(stroke)),
        },
        color,
    ));
}

const fn is_charging(status: BatteryStatus) -> bool {
    matches!(
        status,
        BatteryStatus::Charging | BatteryStatus::ChargingSlow
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tone_respects_status_priority_and_discharge_thresholds() {
        let cases = [
            (
                5,
                BatteryLevel::Critical,
                BatteryStatus::Charging,
                BatteryTone::Charging,
            ),
            (
                80,
                BatteryLevel::Good,
                BatteryStatus::Error,
                BatteryTone::Error,
            ),
            (
                5,
                BatteryLevel::Critical,
                BatteryStatus::Full,
                BatteryTone::Full,
            ),
            (
                8,
                BatteryLevel::Critical,
                BatteryStatus::Discharging,
                BatteryTone::Critical,
            ),
            (
                20,
                BatteryLevel::Low,
                BatteryStatus::Discharging,
                BatteryTone::Low,
            ),
            (
                21,
                BatteryLevel::Low,
                BatteryStatus::Discharging,
                BatteryTone::Normal,
            ),
        ];
        for (percentage, level, status, expected) in cases {
            let battery = BatteryInfo {
                percentage,
                level,
                status,
            };
            assert_eq!(battery_tone(&battery), expected);
        }
    }
}
