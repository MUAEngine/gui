// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Maifee Ul Asad
//
// Author: Maifee Ul Asad

//! Immediate-mode UI for MUA Engine.
//!
//! # This crate links no graphics API
//!
//! It produces a list of [`DrawCommand`]s and stops. Something else draws
//! them. Three things follow, and they are the reason for the rule:
//!
//! - The UI is **testable with no GPU**, which is most of why these tests
//!   exist at all.
//! - It **retargets to any backend** without modification.
//! - It can be **embedded in a host** that already owns the device.
//!
//! Taken from Nuklear, and generalized: every subsystem here communicates by
//! command stream rather than by direct call (invariant I2).
//!
//! # Immediate mode
//!
//! There is no widget tree and no retained state beyond interaction state. A
//! frame is built by calling functions; what you called is what you see. A
//! button that is not called does not exist, so showing and hiding UI needs no
//! bookkeeping.
//!
//! ```
//! use mua_gui::{Context, Input};
//!
//! let mut ui = Context::new();
//! ui.begin_frame(1280, 720, Input::default());
//!
//! ui.panel("Profiler", 16.0, 16.0, 260.0);
//! ui.label("frame  8.9 ms");
//! ui.bar("gpu", 0.42);
//! if ui.button("reset") {
//!     // pressed this frame
//! }
//! ui.end_panel();
//!
//! let commands = ui.end_frame();
//! assert!(!commands.is_empty());
//! ```

mod command;
mod context;
mod text;
mod theme;

pub use command::{Color, DrawCommand, Rect};
pub use context::{Context, Input, MouseButton};
pub use text::{MonospaceMetrics, TextMeasure};
pub use theme::Theme;
