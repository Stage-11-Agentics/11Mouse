//! The one accent both GPUI processes paint with: Datasheet Mono's
//! international orange.
//!
//! It does *not* flip with the OS appearance: it is the same orange on the
//! settings app's paper-white light sheet and on the overlay's near-black ring
//! panel alike, so a single constant serves both. That is why it lives here
//! rather than in either binary — the overlay cannot depend on
//! `openlogi-desktop`, and a local copy is how the ring once ended up drawing
//! an accent of its own.
//!
//! Orange marks exactly one thing: what is live, or needs you now (a pressed
//! button on the device diagram, a held trigger, a permission that is missing,
//! a destructive confirm). Selection is drawn by inversion and hover by
//! brackets, never by this colour. Everything else stays with its owner: the
//! settings app's appearance-derived surface and text colours are resolved
//! from the active `gpui-component` theme, which this crate deliberately does
//! not depend on, and the overlay never draws them.

use gpui::{Hsla, rgb};

/// International orange, `#FF4F1F`. The same in both appearances.
pub const ACCENT: u32 = 0x00FF_4F1F;

/// [`ACCENT`] as an [`Hsla`], so callers stop re-`rgb()`-ing the constant.
#[must_use]
pub fn accent() -> Hsla {
    rgb(ACCENT).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The accent is the Datasheet Mono orange, number for number; a drift
    /// here would put a second accent into one of the two processes.
    #[test]
    fn accent_is_international_orange() {
        let a = accent().to_rgb();
        assert!((a.r - 1.0).abs() < 0.002, "r {}", a.r);
        assert!((a.g - f32::from(0x4F_u8) / 255.).abs() < 0.002, "g {}", a.g);
        assert!((a.b - f32::from(0x1F_u8) / 255.).abs() < 0.002, "b {}", a.b);
    }
}
