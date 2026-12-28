// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! The immediate-mode context.

use crate::command::{DrawCommand, Rect};
use crate::text::{MonospaceMetrics, TextMeasure};
use crate::theme::Theme;

/// A mouse button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseButton {
    /// Primary.
    #[default]
    Left,
    /// Secondary.
    Right,
    /// Tertiary.
    Middle,
}

/// Input for one frame.
///
/// The host fills this from whatever it uses for input; this crate depends on
/// no platform layer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// Pointer X in pixels.
    pub mouse_x: f32,
    /// Pointer Y in pixels.
    pub mouse_y: f32,
    /// Whether the primary button is down this frame.
    pub mouse_down: bool,
    /// Wheel movement this frame.
    pub wheel: f32,
}

/// A widget's identity, derived from its label and its panel.
///
/// Immediate mode has no widget tree, so interaction state is keyed by a hash
/// of what the caller wrote. Two buttons with the same label in the same panel
/// are the same widget — which is surprising once, and then is simply how
/// immediate mode works.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct WidgetId(u64);

impl WidgetId {
    fn new(panel: u64, label: &str) -> Self {
        // FNV-1a: small, no dependency, and good enough for identity.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ panel;
        for b in label.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
        Self(h)
    }
}

/// A panel being laid out.
#[derive(Clone, Debug)]
struct Panel {
    id: u64,
    rect: Rect,
    /// Y of the next widget, advancing as widgets are added.
    cursor_y: f32,
}

/// The UI context.
///
/// Holds the draw list for the current frame and the little interaction state
/// immediate mode genuinely needs: which widget the pointer is over, and which
/// one is being pressed.
pub struct Context {
    theme: Theme,
    /// How text is measured. Defaults to monospace metrics, which is exactly
    /// right for the profiler and inspector; a host with a real font supplies
    /// its own.
    metrics: Box<dyn TextMeasure + Send + Sync>,
    commands: Vec<DrawCommand>,
    input: Input,
    prev_mouse_down: bool,
    screen_width: u32,
    screen_height: u32,
    panels: Vec<Panel>,
    /// Rectangles of every panel closed this frame, for [`Context::wants_pointer`].
    ///
    /// Separate from `panels`, which is a stack and is empty by the time
    /// anyone asks.
    panel_rects: Vec<Rect>,
    hot: Option<WidgetId>,
    active: Option<WidgetId>,
    in_frame: bool,
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("commands", &self.commands.len())
            .field("panels_open", &self.panels.len())
            .finish_non_exhaustive()
    }
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    /// A context with the dark theme.
    #[must_use]
    pub fn new() -> Self {
        Self::with_theme(Theme::dark())
    }

    /// A context with a given theme.
    #[must_use]
    pub fn with_theme(theme: Theme) -> Self {
        Self {
            theme,
            metrics: Box::new(MonospaceMetrics::default()),
            commands: Vec::new(),
            input: Input::default(),
            prev_mouse_down: false,
            screen_width: 0,
            screen_height: 0,
            panels: Vec::new(),
            panel_rects: Vec::new(),
            hot: None,
            active: None,
            in_frame: false,
        }
    }

    /// The current theme.
    #[must_use]
    pub const fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Replaces the theme. Takes effect from the next widget.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Supplies exact text measurement from the host's font system.
    ///
    /// Without this the UI uses monospace metrics, which are exactly right for
    /// the profiler and inspector and wrong for proportional text.
    pub fn set_text_measure(&mut self, metrics: Box<dyn TextMeasure + Send + Sync>) {
        self.metrics = metrics;
    }

    /// Width of `text` at the body size, in pixels.
    #[must_use]
    pub fn measure(&self, text: &str) -> f32 {
        self.metrics.width(text, self.theme.text_size)
    }

    /// Begins a frame.
    ///
    /// Clears the draw list and takes this frame's input.
    pub fn begin_frame(&mut self, width: u32, height: u32, input: Input) {
        self.commands.clear();
        self.panels.clear();
        self.panel_rects.clear();
        self.prev_mouse_down = self.input.mouse_down;
        self.input = input;
        self.screen_width = width;
        self.screen_height = height;
        self.hot = None;
        self.in_frame = true;
    }

    /// Ends the frame and returns the draw list.
    ///
    /// # Panics
    ///
    /// Panics if a panel was opened and never ended, because the resulting
    /// draw list would have unbalanced clips — which a backend cannot recover
    /// from and would show as the rest of the UI silently vanishing.
    pub fn end_frame(&mut self) -> Vec<DrawCommand> {
        assert!(
            self.panels.is_empty(),
            "{} panel(s) opened but not ended; every panel() needs an end_panel()",
            self.panels.len()
        );
        // Release the active widget at the END of the frame, not the start.
        // Clearing it at the start destroys the state the release needs, so a
        // button would never report a click — which is exactly what the first
        // version did.
        if !self.input.mouse_down {
            self.active = None;
        }
        self.in_frame = false;
        std::mem::take(&mut self.commands)
    }

    /// `true` when the pointer is over this frame's UI.
    ///
    /// A host that draws its own world behind the UI — a viewport, a game —
    /// asks this before acting on a click. Without it, clicking a button also
    /// shoots whatever is behind the panel, which is the oldest bug in
    /// immediate-mode UI integration.
    ///
    /// Answers for the panels **closed so far**, so it is asked after the UI
    /// is built, not during. Panel rectangles rather than widget hit-boxes: a
    /// click on a panel's padding is still the UI's, and `hot` would say it is
    /// not.
    #[must_use]
    pub fn wants_pointer(&self) -> bool {
        let (x, y) = (self.input.mouse_x, self.input.mouse_y);
        self.panel_rects.iter().any(|rect| rect.contains(x, y))
    }

    /// `true` when the primary button went down this frame.
    #[must_use]
    pub const fn mouse_pressed(&self) -> bool {
        self.input.mouse_down && !self.prev_mouse_down
    }

    /// `true` when the primary button came up this frame.
    #[must_use]
    pub const fn mouse_released(&self) -> bool {
        !self.input.mouse_down && self.prev_mouse_down
    }

    /// The draw list so far, without ending the frame.
    #[must_use]
    pub fn commands(&self) -> &[DrawCommand] {
        &self.commands
    }

    fn panel_mut(&mut self) -> Option<&mut Panel> {
        self.panels.last_mut()
    }

    /// Allocates the next widget rectangle inside the current panel.
    fn next_rect(&mut self, height: f32) -> Rect {
        let pad = self.theme.space(2.0);
        let Some(panel) = self.panels.last().cloned() else {
            // Outside a panel, lay out from the top-left of the screen.
            return Rect::new(pad, pad, 200.0, height);
        };
        let rect = Rect::new(
            panel.rect.x + pad,
            panel.cursor_y,
            (panel.rect.width - pad * 2.0).max(0.0),
            height,
        );
        let advance = height + self.theme.space(1.0);
        if let Some(p) = self.panel_mut() {
            p.cursor_y += advance;
        }
        rect
    }

    fn current_panel_id(&self) -> u64 {
        self.panels.last().map_or(0, |p| p.id)
    }

    /// Opens a panel. Must be matched by [`Context::end_panel`].
    pub fn panel(&mut self, title: &str, x: f32, y: f32, width: f32) {
        let id = WidgetId::new(0, title).0;
        let header = self.theme.control_height;
        // Height is not known until the panel closes, so the background is
        // emitted at close and the title drawn now.
        self.panels.push(Panel { id, rect: Rect::new(x, y, width, 0.0), cursor_y: y + header });

        self.commands.push(DrawCommand::PushClip(Rect::new(
            x,
            y,
            width,
            self.screen_height as f32 - y,
        )));
        self.commands.push(DrawCommand::Rect {
            rect: Rect::new(x, y, width, header),
            color: self.theme.bg_raised,
            radius: self.theme.radius,
        });
        self.commands.push(DrawCommand::Text {
            x: x + self.theme.space(2.0),
            y: y + self.theme.space(1.5),
            text: title.to_owned(),
            color: self.theme.fg_default,
            size: self.theme.text_size,
        });
    }

    /// Closes the current panel.
    ///
    /// # Panics
    ///
    /// Panics if no panel is open, which means an unbalanced `end_panel`.
    pub fn end_panel(&mut self) {
        let panel = self.panels.pop().expect("end_panel without a matching panel()");
        let height = (panel.cursor_y - panel.rect.y) + self.theme.space(1.0);

        // The body goes behind everything drawn since the panel opened. The
        // title and widgets were emitted first, so insert the background just
        // after the clip push rather than appending it.
        let body = DrawCommand::Rect {
            rect: Rect::new(panel.rect.x, panel.rect.y, panel.rect.width, height),
            color: self.theme.bg_base.with_alpha(230),
            radius: self.theme.radius,
        };
        let insert_at = self
            .commands
            .iter()
            .rposition(|c| matches!(c, DrawCommand::PushClip(_)))
            .map_or(0, |i| i + 1);
        self.commands.insert(insert_at, body);

        self.commands.push(DrawCommand::Border {
            rect: Rect::new(panel.rect.x, panel.rect.y, panel.rect.width, height),
            color: self.theme.border,
            thickness: self.theme.border_width,
        });
        self.commands.push(DrawCommand::PopClip);

        // Recorded now that the height is known, so a host can ask whether a
        // click belongs to the UI or to whatever is behind it.
        self.panel_rects.push(Rect::new(panel.rect.x, panel.rect.y, panel.rect.width, height));
    }

    /// A line of text.
    pub fn label(&mut self, text: &str) {
        let rect = self.next_rect(self.theme.text_size + self.theme.space(1.0));
        self.commands.push(DrawCommand::Text {
            x: rect.x,
            y: rect.y,
            text: text.to_owned(),
            color: self.theme.fg_default,
            size: self.theme.text_size,
        });
    }

    /// A line of secondary text.
    pub fn caption(&mut self, text: &str) {
        let rect = self.next_rect(self.theme.caption_size + self.theme.space(1.0));
        self.commands.push(DrawCommand::Text {
            x: rect.x,
            y: rect.y,
            text: text.to_owned(),
            color: self.theme.fg_muted,
            size: self.theme.caption_size,
        });
    }

    /// A button. Returns `true` on the frame it is clicked.
    ///
    /// "Clicked" means pressed and released over the button, which is what
    /// every other UI does and what users expect — pressing and dragging away
    /// cancels.
    pub fn button(&mut self, label: &str) -> bool {
        let rect = self.next_rect(self.theme.control_height);
        let id = WidgetId::new(self.current_panel_id(), label);
        let hovered = rect.contains(self.input.mouse_x, self.input.mouse_y);

        if hovered {
            self.hot = Some(id);
            if self.mouse_pressed() {
                self.active = Some(id);
            }
        }
        let pressed = self.active == Some(id);
        let clicked = pressed && hovered && self.mouse_released();

        let bg = if pressed {
            self.theme.accent
        } else if hovered {
            self.theme.bg_inset
        } else {
            self.theme.bg_raised
        };
        self.commands.push(DrawCommand::Rect { rect, color: bg, radius: self.theme.radius });
        // A focus ring is not optional. A control without a visible focus
        // state is unusable without a mouse.
        if hovered {
            self.commands.push(DrawCommand::Border {
                rect,
                color: self.theme.border_focus,
                thickness: 2.0,
            });
        }
        self.commands.push(DrawCommand::Text {
            x: rect.x + self.theme.space(2.0),
            y: rect.y + self.theme.space(1.5),
            text: label.to_owned(),
            color: self.theme.fg_default,
            size: self.theme.text_size,
        });
        clicked
    }

    /// A labelled progress or utilization bar. `value` is clamped to `[0, 1]`.
    ///
    /// Colours by threshold — green under 70%, amber under 90%, red above —
    /// and **always draws the percentage as text**, because colour alone is
    /// not a signal roughly one in twelve people can read.
    pub fn bar(&mut self, label: &str, value: f32) {
        let v = value.clamp(0.0, 1.0);
        let rect = self.next_rect(self.theme.control_height);

        self.commands.push(DrawCommand::Rect {
            rect,
            color: self.theme.bg_inset,
            radius: self.theme.radius,
        });
        let fill_color = if v < 0.7 {
            self.theme.success
        } else if v < 0.9 {
            self.theme.warning
        } else {
            self.theme.danger
        };
        if v > 0.0 {
            self.commands.push(DrawCommand::Rect {
                rect: Rect::new(rect.x, rect.y, rect.width * v, rect.height),
                color: fill_color,
                radius: self.theme.radius,
            });
        }
        self.commands.push(DrawCommand::Text {
            x: rect.x + self.theme.space(2.0),
            y: rect.y + self.theme.space(1.5),
            text: format!("{label}  {:.0}%", v * 100.0),
            color: self.theme.fg_default,
            size: self.theme.caption_size,
        });
    }

    /// A horizontal separator.
    pub fn separator(&mut self) {
        let rect = self.next_rect(self.theme.space(2.0));
        self.commands.push(DrawCommand::Rect {
            rect: Rect::new(rect.x, rect.y + rect.height * 0.5, rect.width, 1.0),
            color: self.theme.border,
            radius: 0.0,
        });
    }

    /// A key-value row, with the value right-aligned in monospace style.
    ///
    /// Numbers that will be compared across rows need a fixed column, or the
    /// reader cannot scan them — which for a profiler is a correctness
    /// problem, not a cosmetic one.
    pub fn stat(&mut self, key: &str, value: &str) {
        let rect = self.next_rect(self.theme.text_size + self.theme.space(1.0));
        let value_width = self.metrics.width(value, self.theme.caption_size);
        // Truncate the key so it cannot run underneath the value.
        let key_room = (rect.width - value_width - self.theme.space(2.0)).max(0.0);
        let key_text = self.metrics.truncate(key, self.theme.caption_size, key_room);
        self.commands.push(DrawCommand::Text {
            x: rect.x,
            y: rect.y,
            text: key_text,
            color: self.theme.fg_muted,
            size: self.theme.caption_size,
        });
        // Right-aligned by actual measurement. An earlier version estimated
        // 0.6 em per character, which made numeric columns drift — and a
        // profiler column you cannot scan is a correctness problem, not a
        // cosmetic one.
        let value_width = self.metrics.width(value, self.theme.caption_size);
        self.commands.push(DrawCommand::Text {
            x: (rect.right() - value_width).max(rect.x),
            y: rect.y,
            text: value.to_owned(),
            color: self.theme.fg_default,
            size: self.theme.caption_size,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Color;

    fn frame(ui: &mut Context, input: Input, body: impl FnOnce(&mut Context)) -> Vec<DrawCommand> {
        ui.begin_frame(800, 600, input);
        body(ui);
        ui.end_frame()
    }

    fn at(x: f32, y: f32, down: bool) -> Input {
        Input { mouse_x: x, mouse_y: y, mouse_down: down, wheel: 0.0 }
    }

    #[test]
    fn a_frame_with_nothing_in_it_emits_nothing() {
        let mut ui = Context::new();
        assert!(frame(&mut ui, Input::default(), |_| {}).is_empty());
    }

    #[test]
    fn a_panel_emits_balanced_clips() {
        let mut ui = Context::new();
        let cmds = frame(&mut ui, Input::default(), |ui| {
            ui.panel("Test", 10.0, 10.0, 200.0);
            ui.label("hello");
            ui.end_panel();
        });
        let pushes = cmds.iter().filter(|c| matches!(c, DrawCommand::PushClip(_))).count();
        let pops = cmds.iter().filter(|c| matches!(c, DrawCommand::PopClip)).count();
        assert_eq!(pushes, pops, "unbalanced clips would hide the rest of the UI");
        assert_eq!(pushes, 1);
    }

    #[test]
    #[should_panic(expected = "panel(s) opened but not ended")]
    fn an_unclosed_panel_is_caught_rather_than_silently_breaking_the_frame() {
        let mut ui = Context::new();
        ui.begin_frame(800, 600, Input::default());
        ui.panel("Oops", 0.0, 0.0, 100.0);
        let _ = ui.end_frame();
    }

    #[test]
    fn widgets_stack_downward_without_overlapping() {
        let mut ui = Context::new();
        let cmds = frame(&mut ui, Input::default(), |ui| {
            ui.panel("P", 0.0, 0.0, 200.0);
            ui.label("one");
            ui.label("two");
            ui.label("three");
            ui.end_panel();
        });
        let ys: Vec<f32> = cmds
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Text { y, text, .. } if text != "P" => Some(*y),
                _ => None,
            })
            .collect();
        assert_eq!(ys.len(), 3);
        assert!(ys[0] < ys[1] && ys[1] < ys[2], "labels should stack: {ys:?}");
    }

    #[test]
    fn a_button_reports_a_click_only_on_press_then_release() {
        let mut ui = Context::new();
        // The button lands at roughly (8, 28) with the default theme.
        let probe = |ui: &mut Context, input: Input| -> bool {
            let mut clicked = false;
            ui.begin_frame(800, 600, input);
            ui.panel("P", 0.0, 0.0, 200.0);
            clicked = ui.button("go") || clicked;
            ui.end_panel();
            let _ = ui.end_frame();
            clicked
        };

        // Hover only: no click.
        assert!(!probe(&mut ui, at(50.0, 32.0, false)));
        // Press: still not a click.
        assert!(!probe(&mut ui, at(50.0, 32.0, true)));
        // Release over the button: click.
        assert!(probe(&mut ui, at(50.0, 32.0, false)));
    }

    #[test]
    fn dragging_off_a_button_cancels_the_click() {
        let mut ui = Context::new();
        let probe = |ui: &mut Context, input: Input| -> bool {
            let mut clicked = false;
            ui.begin_frame(800, 600, input);
            ui.panel("P", 0.0, 0.0, 200.0);
            clicked = ui.button("go") || clicked;
            ui.end_panel();
            let _ = ui.end_frame();
            clicked
        };
        probe(&mut ui, at(50.0, 32.0, false));
        probe(&mut ui, at(50.0, 32.0, true)); // press on the button
                                              // Release far away: no click, which is what every other UI does.
        assert!(!probe(&mut ui, at(700.0, 500.0, false)));
    }

    #[test]
    fn a_button_outside_the_pointer_is_never_clicked() {
        let mut ui = Context::new();
        let mut clicked = false;
        ui.begin_frame(800, 600, at(700.0, 500.0, false));
        ui.panel("P", 0.0, 0.0, 200.0);
        clicked = ui.button("go") || clicked;
        ui.end_panel();
        let _ = ui.end_frame();
        assert!(!clicked);
    }

    #[test]
    fn a_hovered_button_gets_a_focus_ring() {
        // A control with no visible focus state is unusable without a mouse,
        // so this is a test rather than a style note.
        let mut ui = Context::new();
        let cmds = frame(&mut ui, at(50.0, 32.0, false), |ui| {
            ui.panel("P", 0.0, 0.0, 200.0);
            ui.button("go");
            ui.end_panel();
        });
        let focus = ui.theme().border_focus;
        assert!(
            cmds.iter().any(|c| matches!(c, DrawCommand::Border { color, .. } if *color == focus)),
            "no focus ring was emitted"
        );
    }

    #[test]
    fn a_bar_always_shows_its_value_as_text() {
        // Colour alone is not a signal roughly one in twelve people can read.
        let mut ui = Context::new();
        for v in [0.0_f32, 0.5, 0.95] {
            let cmds = frame(&mut ui, Input::default(), |ui| {
                ui.panel("P", 0.0, 0.0, 200.0);
                ui.bar("gpu", v);
                ui.end_panel();
            });
            let has_percent = cmds.iter().any(|c| {
                matches!(c, DrawCommand::Text { text, .. } if text.contains('%') && text.contains("gpu"))
            });
            assert!(has_percent, "the bar at {v} did not print its value");
        }
    }

    #[test]
    fn a_bar_changes_colour_by_threshold() {
        let mut ui = Context::new();
        let mut fill_colors = |v: f32| -> Vec<Color> {
            let cmds = frame(&mut ui, Input::default(), |ui| {
                ui.panel("P", 0.0, 0.0, 200.0);
                ui.bar("x", v);
                ui.end_panel();
            });
            cmds.iter()
                .filter_map(|c| match c {
                    DrawCommand::Rect { color, .. } => Some(*color),
                    _ => None,
                })
                .collect()
        };
        let t = Theme::dark();
        assert!(fill_colors(0.5).contains(&t.success));
        assert!(fill_colors(0.8).contains(&t.warning));
        assert!(fill_colors(0.99).contains(&t.danger));
    }

    #[test]
    fn a_bar_clamps_out_of_range_values() {
        let mut ui = Context::new();
        for v in [-5.0_f32, 1.5, f32::NAN] {
            let cmds = frame(&mut ui, Input::default(), |ui| {
                ui.panel("P", 0.0, 0.0, 200.0);
                ui.bar("x", v);
                ui.end_panel();
            });
            for c in &cmds {
                if let DrawCommand::Rect { rect, .. } = c {
                    assert!(
                        rect.width >= 0.0 && rect.width.is_finite(),
                        "bad width for {v}: {rect:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_ui_is_deterministic_for_the_same_input() {
        let build = || {
            let mut ui = Context::new();
            frame(&mut ui, at(50.0, 32.0, false), |ui| {
                ui.panel("Profiler", 16.0, 16.0, 260.0);
                ui.label("frame 8.9 ms");
                ui.separator();
                ui.bar("gpu", 0.42);
                ui.stat("draw calls", "1284");
                ui.button("reset");
                ui.end_panel();
            })
        };
        assert_eq!(build(), build());
    }

    #[test]
    fn switching_theme_changes_colours_but_not_layout() {
        let positions = |theme: Theme| -> Vec<(f32, f32)> {
            let mut ui = Context::with_theme(theme);
            frame(&mut ui, Input::default(), |ui| {
                ui.panel("P", 0.0, 0.0, 200.0);
                ui.label("a");
                ui.button("b");
                ui.end_panel();
            })
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Rect { rect, .. } => Some((rect.x, rect.y)),
                _ => None,
            })
            .collect()
        };
        assert_eq!(
            positions(Theme::dark()),
            positions(Theme::light()),
            "a theme switch must not move anything"
        );
    }

    #[test]
    fn widgets_outside_a_panel_still_lay_out() {
        // Forgetting a panel should produce something visible rather than
        // nothing, so the mistake is obvious.
        let mut ui = Context::new();
        let cmds = frame(&mut ui, Input::default(), |ui| {
            ui.label("orphan");
        });
        assert!(!cmds.is_empty());
    }

    #[test]
    fn nested_panels_keep_their_clips_balanced() {
        let mut ui = Context::new();
        let cmds = frame(&mut ui, Input::default(), |ui| {
            ui.panel("Outer", 0.0, 0.0, 300.0);
            ui.label("outer");
            ui.panel("Inner", 20.0, 100.0, 200.0);
            ui.label("inner");
            ui.end_panel();
            ui.end_panel();
        });
        let pushes = cmds.iter().filter(|c| matches!(c, DrawCommand::PushClip(_))).count();
        let pops = cmds.iter().filter(|c| matches!(c, DrawCommand::PopClip)).count();
        assert_eq!(pushes, 2);
        assert_eq!(pops, 2);
    }

    #[test]
    fn a_stat_row_right_aligns_its_value_by_real_measurement() {
        let mut ui = Context::new();
        let cmds = frame(&mut ui, Input::default(), |ui| {
            ui.panel("P", 0.0, 0.0, 260.0);
            ui.stat("draw calls", "1284");
            ui.stat("triangles", "9");
            ui.end_panel();
        });
        let xs: Vec<f32> = cmds
            .iter()
            .filter_map(|c| match c {
                DrawCommand::Text { x, text, .. } if text == "1284" || text == "9" => Some(*x),
                _ => None,
            })
            .collect();
        assert_eq!(xs.len(), 2);
        // A longer value starts further left, because both end at the same
        // right edge. With the old 0.6-em estimate the two drifted apart.
        assert!(xs[0] < xs[1], "right alignment is wrong: {xs:?}");
    }

    #[test]
    fn a_long_stat_key_is_truncated_rather_than_overlapping_its_value() {
        let mut ui = Context::new();
        let cmds = frame(&mut ui, Input::default(), |ui| {
            ui.panel("P", 0.0, 0.0, 120.0);
            ui.stat("an extremely long statistic name that cannot fit", "12345");
            ui.end_panel();
        });
        let key = cmds.iter().find_map(|c| match c {
            DrawCommand::Text { text, .. } if text.contains("extremely") || text.ends_with('…') => {
                Some(text.clone())
            }
            _ => None,
        });
        let key = key.expect("the key should still be drawn");
        assert!(key.ends_with('…'), "it should have been truncated: '{key}'");
    }

    #[test]
    fn frames_do_not_leak_into_each_other() {
        let mut ui = Context::new();
        let first = frame(&mut ui, Input::default(), |ui| {
            ui.panel("P", 0.0, 0.0, 200.0);
            ui.label("a");
            ui.end_panel();
        });
        let second = frame(&mut ui, Input::default(), |ui| {
            ui.panel("P", 0.0, 0.0, 200.0);
            ui.label("a");
            ui.end_panel();
        });
        assert_eq!(first.len(), second.len(), "the draw list was not cleared");
    }
    #[test]
    fn the_pointer_is_the_uis_when_it_is_over_a_panel() {
        // The question a host with a viewport behind the UI has to ask before
        // acting on a click.
        let mut gui = Context::new();
        gui.begin_frame(800, 600, Input { mouse_x: 20.0, mouse_y: 20.0, ..Input::default() });
        gui.panel("TOOLS", 8.0, 8.0, 200.0);
        gui.label("something");
        gui.end_panel();
        gui.end_frame();
        assert!(gui.wants_pointer());
    }

    #[test]
    fn the_pointer_is_not_the_uis_out_in_the_open() {
        let mut gui = Context::new();
        gui.begin_frame(800, 600, Input { mouse_x: 600.0, mouse_y: 400.0, ..Input::default() });
        gui.panel("TOOLS", 8.0, 8.0, 200.0);
        gui.label("something");
        gui.end_panel();
        gui.end_frame();
        assert!(!gui.wants_pointer());
    }

    #[test]
    fn a_panels_padding_counts_as_the_ui() {
        // Below the last widget but inside the panel. Hit-testing widgets
        // rather than the panel would call this empty space and let the click
        // through.
        let mut gui = Context::new();
        gui.begin_frame(800, 600, Input { mouse_x: 100.0, mouse_y: 8.0, ..Input::default() });
        gui.panel("TOOLS", 8.0, 8.0, 200.0);
        gui.label("one");
        gui.label("two");
        gui.end_panel();
        gui.end_frame();
        assert!(gui.wants_pointer(), "the title bar is the panel too");
    }

    #[test]
    fn a_panel_that_grew_last_frame_does_not_answer_for_this_one() {
        // The rects are cleared per frame; a stale one would capture clicks
        // over a panel that is no longer there.
        let mut gui = Context::new();
        gui.begin_frame(800, 600, Input { mouse_x: 20.0, mouse_y: 20.0, ..Input::default() });
        gui.panel("TOOLS", 8.0, 8.0, 200.0);
        gui.label("something");
        gui.end_panel();
        gui.end_frame();
        assert!(gui.wants_pointer());

        gui.begin_frame(800, 600, Input { mouse_x: 20.0, mouse_y: 20.0, ..Input::default() });
        gui.end_frame();
        assert!(!gui.wants_pointer(), "no panel this frame, no capture");
    }
}
