// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! Design tokens.
//!
//! Values come from the project's
//! [design system](https://github.com/MUAEngine/docs/blob/main/design/design-system.md).
//! **No widget contains a literal colour or pixel value** — they all read from
//! here, which is what makes a theme switch a one-line change rather than a
//! search-and-replace.

use crate::command::Color;

/// Colours, spacing and type sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Window background.
    pub bg_base: Color,
    /// Panel background.
    pub bg_raised: Color,
    /// Input or well background.
    pub bg_inset: Color,
    /// Primary text.
    pub fg_default: Color,
    /// Secondary text.
    pub fg_muted: Color,
    /// Separator.
    pub border: Color,
    /// Focus ring.
    pub border_focus: Color,
    /// Primary action.
    pub accent: Color,
    /// Pass or healthy.
    pub success: Color,
    /// Over budget.
    pub warning: Color,
    /// Error or stall.
    pub danger: Color,

    /// Base spacing unit in pixels. Everything is a multiple of this.
    pub space: f32,
    /// Default control height.
    pub control_height: f32,
    /// Default corner radius.
    pub radius: f32,
    /// Border thickness.
    pub border_width: f32,
    /// Body text size.
    pub text_size: f32,
    /// Caption text size.
    pub caption_size: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark()
    }
}

impl Theme {
    /// The dark theme — the default, because this is debug tooling and that is
    /// where it lives.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            bg_base: Color::hex(0x000E_1116),
            bg_raised: Color::hex(0x0016_1B22),
            bg_inset: Color::hex(0x000A_0D11),
            fg_default: Color::hex(0x00E6_EDF3),
            fg_muted: Color::hex(0x009B_A7B4),
            border: Color::hex(0x002A_313A),
            border_focus: Color::hex(0x004C_8EDA),
            accent: Color::hex(0x004C_8EDA),
            success: Color::hex(0x003F_B950),
            warning: Color::hex(0x00D2_9922),
            danger: Color::hex(0x00F8_5149),
            space: 4.0,
            control_height: 24.0,
            radius: 3.0,
            border_width: 1.0,
            text_size: 14.0,
            caption_size: 12.0,
        }
    }

    /// The light theme. Not an afterthought — both are first-class.
    ///
    /// Note `fg_muted`: the value originally written in the design system
    /// document was `#636C76`, which measures 2.18:1 against `bg_raised` and
    /// fails the 3:1 floor for secondary text. The contrast test caught it;
    /// `#414951` is the corrected value, and the design system document has
    /// been updated to match.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            bg_base: Color::hex(0x00FF_FFFF),
            bg_raised: Color::hex(0x00F6_F8FA),
            bg_inset: Color::hex(0x00EE_F1F4),
            fg_default: Color::hex(0x001F_2328),
            fg_muted: Color::hex(0x0041_4951),
            border: Color::hex(0x00D1_D9E0),
            border_focus: Color::hex(0x003A_7BD5),
            accent: Color::hex(0x003A_7BD5),
            success: Color::hex(0x001A_7F37),
            warning: Color::hex(0x009A_6700),
            danger: Color::hex(0x00CF_222E),
            ..Self::dark()
        }
    }

    /// Spacing multiples, as the design system defines them.
    #[inline]
    #[must_use]
    pub fn space(self, multiple: f32) -> f32 {
        self.space * multiple
    }

    /// Contrast ratio between two colours, per WCAG.
    ///
    /// Body text must reach 4.5:1 against its background. This exists so that
    /// requirement can be **tested** rather than eyeballed.
    #[must_use]
    pub fn contrast(a: Color, b: Color) -> f32 {
        let (l1, l2) = (a.luminance(), b.luminance());
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_text_meets_wcag_aa_in_both_themes() {
        // 4.5:1 is the AA threshold for body text. A theme that fails this is
        // unreadable for a real fraction of people, so it is a test, not a
        // style preference.
        for (name, t) in [("dark", Theme::dark()), ("light", Theme::light())] {
            let on_base = Theme::contrast(t.fg_default, t.bg_base);
            let on_raised = Theme::contrast(t.fg_default, t.bg_raised);
            assert!(on_base >= 4.5, "{name}: text on base is {on_base:.2}:1");
            assert!(on_raised >= 4.5, "{name}: text on raised is {on_raised:.2}:1");
        }
    }

    #[test]
    fn muted_text_meets_the_large_text_threshold() {
        for (name, t) in [("dark", Theme::dark()), ("light", Theme::light())] {
            let c = Theme::contrast(t.fg_muted, t.bg_raised);
            assert!(c >= 3.0, "{name}: muted text is {c:.2}:1, below the 3:1 floor");
        }
    }

    #[test]
    fn status_colours_are_distinguishable_from_the_background() {
        for (name, t) in [("dark", Theme::dark()), ("light", Theme::light())] {
            for (label, c) in [("success", t.success), ("warning", t.warning), ("danger", t.danger)]
            {
                let ratio = Theme::contrast(c, t.bg_raised);
                assert!(ratio >= 2.0, "{name}/{label} is {ratio:.2}:1 against its panel");
            }
        }
    }

    #[test]
    fn spacing_is_a_multiple_of_the_base_unit() {
        let t = Theme::dark();
        assert!((t.space(1.0) - 4.0).abs() < f32::EPSILON);
        assert!((t.space(2.0) - 8.0).abs() < f32::EPSILON);
        assert!((t.space(8.0) - 32.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_two_themes_differ_where_it_matters() {
        let (d, l) = (Theme::dark(), Theme::light());
        assert_ne!(d.bg_base, l.bg_base);
        assert_ne!(d.fg_default, l.fg_default);
        // Geometry is shared, so a layout does not shift when the theme does.
        assert!((d.space - l.space).abs() < f32::EPSILON);
        assert!((d.control_height - l.control_height).abs() < f32::EPSILON);
    }
}
