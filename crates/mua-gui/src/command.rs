// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! What the UI emits.

/// A rectangle in pixels, origin top-left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// A rectangle from position and size.
    #[inline]
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    /// Right edge.
    #[inline]
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// Bottom edge.
    #[inline]
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// `true` when the point is inside.
    ///
    /// Half-open on the right and bottom, so adjacent rectangles do not both
    /// claim a pixel on their shared edge.
    #[inline]
    #[must_use]
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// A copy inset by `amount` on every side.
    #[inline]
    #[must_use]
    pub fn inset(self, amount: f32) -> Self {
        Self {
            x: self.x + amount,
            y: self.y + amount,
            width: (self.width - amount * 2.0).max(0.0),
            height: (self.height - amount * 2.0).max(0.0),
        }
    }
}

/// Linear RGBA, 8 bits per channel.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha.
    pub a: u8,
}

impl Color {
    /// An opaque colour.
    #[inline]
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// A colour with alpha.
    #[inline]
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// From a `0xRRGGBB` literal, which is how the design tokens are written.
    #[inline]
    #[must_use]
    pub const fn hex(v: u32) -> Self {
        Self {
            r: ((v >> 16) & 0xFF) as u8,
            g: ((v >> 8) & 0xFF) as u8,
            b: (v & 0xFF) as u8,
            a: 255,
        }
    }

    /// A copy with a different alpha.
    #[inline]
    #[must_use]
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// Relative luminance, for contrast checks.
    #[must_use]
    pub fn luminance(self) -> f32 {
        // sRGB coefficients. Approximate — enough to catch text that is
        // unreadable on its background, which is what this is for.
        0.2126_f32.mul_add(
            f32::from(self.r) / 255.0,
            0.7152_f32.mul_add(f32::from(self.g) / 255.0, 0.0722 * (f32::from(self.b) / 255.0)),
        )
    }
}

/// One thing to draw.
///
/// Deliberately small: a backend that can fill a rectangle and draw text can
/// render the whole UI. Anything richer would make every backend harder to
/// write for no benefit a debug overlay can use.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum DrawCommand {
    /// Restrict subsequent drawing to this rectangle.
    PushClip(Rect),
    /// Restore the previous clip.
    PopClip,
    /// A filled rectangle.
    Rect {
        /// Where.
        rect: Rect,
        /// What colour.
        color: Color,
        /// Corner radius in pixels; 0 for square corners.
        radius: f32,
    },
    /// A rectangle outline.
    Border {
        /// Where.
        rect: Rect,
        /// What colour.
        color: Color,
        /// Line thickness in pixels.
        thickness: f32,
    },
    /// A run of text, with its top-left corner at `x, y`.
    Text {
        /// Left edge of the first glyph.
        x: f32,
        /// Top edge of the line.
        y: f32,
        /// The text.
        text: String,
        /// What colour.
        color: Color,
        /// Point size.
        size: f32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_edges_and_containment() {
        let r = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert!((r.right() - 110.0).abs() < f32::EPSILON);
        assert!((r.bottom() - 70.0).abs() < f32::EPSILON);
        assert!(r.contains(10.0, 20.0), "the top-left corner is inside");
        assert!(r.contains(109.0, 69.0));
        assert!(!r.contains(110.0, 20.0), "the right edge is exclusive");
        assert!(!r.contains(10.0, 70.0), "the bottom edge is exclusive");
        assert!(!r.contains(9.0, 20.0));
    }

    #[test]
    fn adjacent_rects_do_not_both_claim_a_pixel() {
        // Half-open containment is what makes a row of buttons unambiguous.
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(10.0, 0.0, 10.0, 10.0);
        assert!(a.contains(9.99, 5.0));
        assert!(!a.contains(10.0, 5.0));
        assert!(b.contains(10.0, 5.0));
    }

    #[test]
    fn inset_never_produces_a_negative_size() {
        let r = Rect::new(0.0, 0.0, 4.0, 4.0).inset(10.0);
        assert!(r.width >= 0.0 && r.height >= 0.0, "{r:?}");
    }

    #[test]
    fn hex_colours_match_the_design_tokens() {
        // These are the values from docs/design/design-system.md.
        assert_eq!(Color::hex(0x000E_1116), Color::rgb(14, 17, 22));
        assert_eq!(Color::hex(0x00E6_EDF3), Color::rgb(230, 237, 243));
        assert_eq!(Color::hex(0x00FF_FFFF), Color::rgb(255, 255, 255));
        assert_eq!(Color::hex(0x0000_0000), Color::rgb(0, 0, 0));
    }

    #[test]
    fn luminance_orders_colours_sensibly() {
        assert!(Color::rgb(255, 255, 255).luminance() > 0.99);
        assert!(Color::rgb(0, 0, 0).luminance() < 0.01);
        assert!(Color::rgb(0, 255, 0).luminance() > Color::rgb(0, 0, 255).luminance());
    }
}
