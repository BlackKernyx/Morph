# Morph · Credits and licences

Independent modified distribution of Smooth v0.6.0 by Smooth contributors.
Upstream https://github.com/fursonek/smooth/tree/f8599a83c7216d11eca02cb884f4af203839281f
Copyright remains with the respective contributors. This build is not an official release of Smooth.
The combined program is distributed under GPL-3.0-only, see LICENSE. The complete corresponding application source and build files accompany the executable. Preserve applicable notices and provide corresponding source with redistribution. The original permissive licenses in individual crate manifests remain applicable to those components. Third-party dependency notices accompany the binary.

Morph changes on 2026-12-27 include independent branding, settings paths, shell startup and restore safeguards, desktop mode and group editor, file references, media and focus controls, Windows input language display, app-only launch history, module toggles and an opt-in installation path. No code or assets from desktop organizer competitors are included. Source files changed relative to the tag are listed in MODIFIED.txt.

Alpha.3 adds a per-monitor desktop layer with movable zones and app references, transient screenshot thumbnails independent of clipboard history and a local toast attachment loader.
Alpha.4 changes the desktop renderer, profile editor, dock, notification layout, guard, setup and release process. Original contributors retain their rights.

Alpha.5 adds a unified dock, a startup choice, bounded preview, compact desktop placement, glass menus and additional recovery checks. No private screenshots or concept images are included.

Alpha.6 changes mouse capture, desktop composition lifetime, dock geometry, notification actions and shortcut settings. Modified 2026-12-27.

Alpha.7 modifies dock styling, island layout preferences, panel anchoring, motion and startup presentation. The greeting and island defaults are adapted from Smooth v0.6.0 under GPL-3.0-only. Modified 2026-12-27.

2026-12-28 · Morph RC1 changes include per-profile layouts, bar controls, desktop group sizes, widget and GPU sampling, drag handling, installer checks, synthetic render path and release documentation. See MODIFIED.txt.

### Frame Rust widget format

Independent compatibility implementation by Morph contributors. Reference documentation by aliumutidiz and Frame Rust contributors, https://github.com/aliumutidiz/frame-rust/blob/main/docs/widgets/FORMAT.md (blob 01dcfb906ab85e720002a6d2a6f8c1f6a3bb01a1, project 3.7.0, GPL-3.0-only). No Frame Rust engine, code, widget pack, fonts or imagery are distributed here. Imported content retains its own authorship and licence.

Only local widget.json files up to 16 KiB on a fixed drive with one supported element are mapped to a native template. Accepted bindings are a time text {time:HH:mm}, a simple calendar, a graph with cpu.usage, memory.usage or gpu.usage, or a media title {media.title}. The system template displays the available system readings together, even for a single graph. Morph uses its own layout, fonts and colours. Recognized style metadata includes RGB or RGBA hex colours, a font family name, standard weight names and a fit flag on text. A text element may reference one colour setting named text with up to eight simple text-colour palettes. These values are checked and discarded during conversion. Other settings, assets, file paths, actions and expressions are rejected. Name, author and licence fields are retained when provided. Import is optional, with draft preview and cancellation. Users must check rights before sharing any third-party content.
