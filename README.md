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

**Scaffold. No code yet.** The immediate-mode core and the debug overlay are
due with the [`2027.03` milestone](https://github.com/MUAEngine/docs/blob/main/analysis/08-roadmap.md); the inspector
and scene debugger at `2027.12`.

A full scene editor is [non-goal N5](https://github.com/MUAEngine/docs/blob/main/analysis/01-goals-and-non-goals.md) for
now — judging by Flax's repository, editor plumbing is a large fraction of an
engine's total engineering, which makes deferring it the single largest scope
saving available to this project.

## Documentation

[Design system](https://github.com/MUAEngine/docs/blob/main/design/design-system.md) ·
[Architecture](https://github.com/MUAEngine/docs/blob/main/analysis/04-architecture-overview.md) ·
[Requirements](https://github.com/MUAEngine/docs/blob/main/analysis/03-requirements.md)
