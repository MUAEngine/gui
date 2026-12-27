// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! Text measurement.
//!
//! # Why this is not a font library
//!
//! Real text layout needs a rasterizer, a shaper, kerning tables and a glyph
//! atlas. That is a large dependency and a large amount of work, and this
//! crate links no graphics API by design — it cannot own a glyph atlas.
//!
//! So measurement is a **trait the host implements**, with a built-in
//! implementation for the monospace case the engine's own tooling uses. A host
//! with a real font system supplies its own and gets exact widths; a host
//! without one still gets a usable profiler.
//!
//! The alternative — estimating a character as 0.6 em everywhere — is what the
//! first version did, and it is wrong in a way that matters: a right-aligned
//! numeric column drifts, and in a profiler a column you cannot scan is a
//! correctness problem, not a cosmetic one.

/// Measures text for layout.
///
/// Implement this to give the UI exact widths from a real font. The engine
/// never rasterizes; it only needs to know how much room a string takes.
pub trait TextMeasure {
    /// Width of `text` at `size` points, in pixels.
    fn width(&self, text: &str, size: f32) -> f32;

    /// Height of one line at `size` points, in pixels.
    fn line_height(&self, size: f32) -> f32 {
        size * 1.4
    }

    /// The longest prefix of `text` that fits in `max_width`, and its width.
    ///
    /// Used for truncation. The default is a binary search over
    /// [`TextMeasure::width`], which is correct for any implementation and
    /// costs `log n` measurements; an implementation with per-glyph advances
    /// can do better in one pass.
    fn fit(&self, text: &str, size: f32, max_width: f32) -> (usize, f32) {
        if max_width <= 0.0 || text.is_empty() {
            return (0, 0.0);
        }
        let full = self.width(text, size);
        if full <= max_width {
            return (text.len(), full);
        }
        // Binary search over character boundaries, never byte offsets — a
        // slice through the middle of a multi-byte character panics.
        let boundaries: Vec<usize> =
            text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
        let (mut lo, mut hi) = (0_usize, boundaries.len() - 1);
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if self.width(&text[..boundaries[mid]], size) <= max_width {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let end = boundaries[lo];
        (end, self.width(&text[..end], size))
    }

    /// Truncates `text` to `max_width`, appending an ellipsis if it had to.
    ///
    /// The ellipsis is included in the measurement, so the result genuinely
    /// fits rather than overflowing by the width of the ellipsis — which is
    /// the usual way this is got wrong.
    fn truncate(&self, text: &str, size: f32, max_width: f32) -> String {
        if self.width(text, size) <= max_width {
            return text.to_owned();
        }
        let ellipsis = "…";
        let ellipsis_width = self.width(ellipsis, size);
        if ellipsis_width > max_width {
            return String::new();
        }
        let (end, _) = self.fit(text, size, max_width - ellipsis_width);
        let mut out = text[..end].to_owned();
        out.push('…');
        out
    }
}

/// Measurement for a fixed-advance font.
///
/// Every character occupies the same width, which is exactly true for a
/// monospace font and is what the profiler, inspector and debug overlay use —
/// numeric columns need a fixed advance to be scannable at all.
///
/// It is **not** correct for proportional text, and says so rather than
/// pretending: a host rendering proportional text must supply its own
/// [`TextMeasure`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonospaceMetrics {
    /// Character width as a fraction of the point size.
    ///
    /// 0.6 is the usual ratio for a monospace face; `DejaVu Sans Mono` is
    /// 0.602, Menlo 0.602, Consolas 0.55.
    pub advance_ratio: f32,
    /// Line height as a fraction of the point size.
    pub line_ratio: f32,
}

impl Default for MonospaceMetrics {
    fn default() -> Self {
        Self { advance_ratio: 0.6, line_ratio: 1.4 }
    }
}

impl MonospaceMetrics {
    /// Metrics with a given advance ratio, clamped to something plausible.
    #[must_use]
    pub fn with_advance(ratio: f32) -> Self {
        Self { advance_ratio: ratio.clamp(0.1, 2.0), ..Self::default() }
    }
}

impl TextMeasure for MonospaceMetrics {
    fn width(&self, text: &str, size: f32) -> f32 {
        // Counted in characters, not bytes: a multi-byte character is one
        // glyph, and measuring by `len()` makes any non-ASCII string far too
        // wide.
        text.chars().count() as f32 * size * self.advance_ratio
    }

    fn line_height(&self, size: f32) -> f32 {
        size * self.line_ratio
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m() -> MonospaceMetrics {
        MonospaceMetrics::default()
    }

    #[test]
    fn width_scales_with_character_count_and_size() {
        let w1 = m().width("abc", 10.0);
        assert!((w1 - 18.0).abs() < 1e-5, "got {w1}");
        assert!((m().width("abcabc", 10.0) - w1 * 2.0).abs() < 1e-5);
        assert!((m().width("abc", 20.0) - w1 * 2.0).abs() < 1e-5);
    }

    #[test]
    fn a_multi_byte_character_counts_as_one_glyph() {
        // Measuring by byte length makes any non-ASCII string far too wide.
        assert!((m().width("é", 10.0) - m().width("e", 10.0)).abs() < 1e-5);
        assert!((m().width("日本", 10.0) - m().width("ab", 10.0)).abs() < 1e-5);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn an_empty_string_has_no_width() {
        assert_eq!(m().width("", 14.0), 0.0);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn fit_returns_the_whole_string_when_it_fits() {
        let (end, w) = m().fit("hello", 10.0, 1000.0);
        assert_eq!(end, 5);
        assert!((w - 30.0).abs() < 1e-5);
    }

    #[test]
    fn fit_returns_the_longest_prefix_that_fits() {
        // 10pt monospace at 0.6 is 6px per character, so 20px fits three.
        let (end, w) = m().fit("abcdefgh", 10.0, 20.0);
        assert_eq!(end, 3, "expected 3 characters in 20px");
        assert!(w <= 20.0, "width {w} exceeds the limit");
    }

    #[test]
    fn fit_never_splits_a_multi_byte_character() {
        // Slicing a string at a byte offset inside a character panics. The
        // search is over character boundaries for exactly this reason.
        for limit in [0.0_f32, 3.0, 6.0, 9.0, 12.0, 15.0, 100.0] {
            let (end, _) = m().fit("日本語テスト", 10.0, limit);
            // The only proof that matters: slicing there does not panic.
            let _ = &"日本語テスト"[..end];
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn fit_handles_a_zero_or_negative_limit() {
        assert_eq!(m().fit("abc", 10.0, 0.0), (0, 0.0));
        assert_eq!(m().fit("abc", 10.0, -5.0), (0, 0.0));
        assert_eq!(m().fit("", 10.0, 100.0), (0, 0.0));
    }

    #[test]
    fn truncation_leaves_short_text_alone() {
        assert_eq!(m().truncate("short", 10.0, 1000.0), "short");
    }

    #[test]
    fn a_truncated_string_including_its_ellipsis_actually_fits() {
        // The usual way this is got wrong: truncating to the limit and then
        // appending an ellipsis, so the result overflows by its width.
        let limit = 40.0_f32;
        let out = m().truncate("a very long line of text", 10.0, limit);
        assert!(out.ends_with('…'), "{out}");
        assert!(m().width(&out, 10.0) <= limit, "'{out}' is {} wide", m().width(&out, 10.0));
    }

    #[test]
    fn truncation_to_a_width_smaller_than_the_ellipsis_gives_nothing() {
        assert_eq!(m().truncate("anything", 10.0, 1.0), "");
    }

    #[test]
    fn truncation_never_splits_a_multi_byte_character() {
        for limit in [0.0_f32, 7.0, 13.0, 19.0, 50.0] {
            let out = m().truncate("日本語テストです", 10.0, limit);
            // The only property that matters: the slice boundary was valid,
            // which it must have been for `out` to exist at all.
            assert!(out.is_char_boundary(out.len()), "'{out}' is malformed");
        }
    }

    #[test]
    fn line_height_follows_the_point_size() {
        assert!((m().line_height(10.0) - 14.0).abs() < 1e-5);
        assert!((m().line_height(20.0) - 28.0).abs() < 1e-5);
    }

    #[test]
    fn an_absurd_advance_ratio_is_clamped() {
        assert!(MonospaceMetrics::with_advance(0.0).advance_ratio > 0.0);
        assert!(MonospaceMetrics::with_advance(100.0).advance_ratio <= 2.0);
    }

    #[test]
    fn a_custom_measure_is_used_instead_of_the_default() {
        // The point of the trait: a host with a real font supplies exact
        // widths and the UI lays out correctly against them.
        struct Wide;
        impl TextMeasure for Wide {
            fn width(&self, text: &str, size: f32) -> f32 {
                text.chars().count() as f32 * size * 2.0
            }
        }
        assert!(Wide.width("ab", 10.0) > m().width("ab", 10.0));
        // And the default `fit`/`truncate` work against it unchanged.
        let (end, w) = Wide.fit("abcdef", 10.0, 45.0);
        assert_eq!(end, 2);
        assert!(w <= 45.0);
    }
}
