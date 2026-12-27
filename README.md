<!--
  SPDX-License-Identifier: MIT
  Copyright (c) 2026 Maifee Ul Asad
-->

# MUA Engine — gui

> Author: **Maifee Ul Asad** · License: **MIT**

Immediate-mode UI for debug overlays, inspectors and the editor.

**Layer L4.** Depends on `core`. See the
[architecture overview](https://github.com/MUAEngine/docs/blob/main/analysis/04-architecture-overview.md).

---

## The one rule that defines this repository

**`gui` links no graphics API and no UI toolkit.** It produces a
backend-agnostic draw-command list; [`render`](https://github.com/MUAEngine/render)
consumes it.

Three things follow from that, and they are the reason for the rule:

- The UI is testable with no GPU present.
- It retargets to any backend without modification.
- It can be embedded in a host application that already owns the device.

Taken from Nuklear — see the
[teardown](https://github.com/MUAEngine/study/blob/main/teardowns/nuklear.md).
It is also the model for how every subsystem communicates here (invariant I2).

## Planned crates

| Crate | Layer | What |
|-------|-------|------|
| `mua-gui` | L4 | Immediate-mode core, layout, widgets, draw-command emission |
| `mua-gui-theme` | L4 | Design tokens — colour, type, spacing, motion |
| `mua-editor` | L5 | The editor, built **strictly on public API** |

## The editor rule

The editor is a *sample application* that uses only public API. If the editor
needs something the public API cannot express, **the API is wrong** — and we
find that out early rather than by growing a private back channel.

This keeps ash-engine's legibility while leaving Flax's path open. Both
[teardowns](https://github.com/MUAEngine/study/blob/main/teardowns/) explain why.

## Design system

Colour, typography, spacing and motion tokens are defined once, here, and
consumed everywhere. **No literal colour or pixel value appears in a widget.**

Non-negotiable:

- Every interactive control has default, hover, active, focus-visible and
  disabled states. A missing focus style is a bug, not a polish item.
- Fully keyboard navigable — the editor must be usable without a mouse.
- **Colour never carries meaning alone.** Every status colour pairs with an icon
  or label.
- Numeric columns use tabular mono figures. A profiler table in a proportional
  font is unreadable, and that is a correctness problem, not an aesthetic one.

Full specification: [design system](https://github.com/MUAEngine/docs/blob/main/design/design-system.md).

## Build

```bash
make          # debug build
make test     # runs with no GPU — that is the point
make ci
```

## Status

**The immediate-mode core works.** 27 tests, zero clippy warnings, `make ci`
passing, and `unsafe_code = "forbid"` — this crate has no reason to touch raw
memory.

Widgets: `panel`, `label`, `caption`, `button`, `bar`, `separator`, `stat`.
Everything emits [`DrawCommand`]s; nothing links a graphics API.

### The design system is executable here

Contrast ratios are **tested**, not eyeballed. That immediately found a real
bug: the light theme's `fg.muted` was `#636C76`, which measures **2.18:1**
against its panel background and fails the 3:1 floor for secondary text. The
design system document has been corrected to `#414951`.

A design system whose contrast rules are not executable is a design system
whose contrast rules are wrong somewhere.

Other rules that are tests rather than notes:

- A hovered control **must** emit a focus ring — a control with no visible
  focus state is unusable without a mouse.
- A bar **must** print its percentage as text — colour alone is not a signal
  roughly one in twelve people can read.
- A theme switch must not move anything; geometry is shared between themes.

### A bug the tests caught

Clearing the active-widget state at the *start* of a frame destroys the state
the mouse release needs, so a button never reports a click. It is now cleared
at the end of the frame. Dragging off a button still cancels, which is what
every other UI does.

### Text measurement

`TextMeasure` is a trait the host implements, with `MonospaceMetrics` built in
for the fixed-advance case the engine's own tooling uses. A host with a real
font system supplies exact widths; one without still gets a usable profiler.

It is a trait rather than a font library because this crate links no graphics
API and so cannot own a glyph atlas. The first version instead estimated
0.6 em per character everywhere, which made right-aligned numeric columns
drift — and in a profiler, a column you cannot scan is a correctness problem.

Two things the tests pin down:

- **Measurement counts characters, not bytes.** Measuring `"日本"` by `len()`
  makes it three times too wide.
- **Truncation includes the ellipsis in its own measurement**, so the result
  genuinely fits. Truncating to the limit and *then* appending `…` overflows
  by the ellipsis's width, which is the usual way this is got wrong.

`fit` binary-searches over **character boundaries**, never byte offsets —
slicing through the middle of a multi-byte character panics.

**Not yet written:** scrolling, text input, and the editor.

A full scene editor is [non-goal N5](https://github.com/MUAEngine/docs/blob/main/analysis/01-goals-and-non-goals.md) for
now — judging by Flax's repository, editor plumbing is a large fraction of an
engine's total engineering, which makes deferring it the single largest scope
saving available to this project.

## Documentation

[Design system](https://github.com/MUAEngine/docs/blob/main/design/design-system.md) ·
[Architecture](https://github.com/MUAEngine/docs/blob/main/analysis/04-architecture-overview.md) ·
[Requirements](https://github.com/MUAEngine/docs/blob/main/analysis/03-requirements.md)
