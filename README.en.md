# Morph 0.3.0 · Windows 11 x64

**[Download Morph · Setup](https://github.com/BlackKernyx/Morph/releases/download/v0.3.0/Morph-Setup.exe)** · [Portable](https://github.com/BlackKernyx/Morph/releases/download/v0.3.0/Morph-Portable.zip) · [Source](https://github.com/BlackKernyx/Morph/releases/download/v0.3.0/Morph-0.3.0-source.zip) · [SHA-256](https://github.com/BlackKernyx/Morph/releases/download/v0.3.0/SHA256SUMS.txt)

**[Development news and updates — @blackkernyx on Telegram](https://t.me/blackkernyx)**

![Morph 0.3 · Themes](https://github.com/BlackKernyx/Morph/releases/download/v0.3.0/Morph-Themes.png)

**Morph 0.3.0** · Free modular Windows shell. Back up your settings and consider testing in Windows Sandbox first. Run `Morph-Setup.exe` or extract Portable and run `morph.exe`. Enable the panel and desktop independently. Open Morph Studio from the capsule logo or the Morph shortcut.

- **Spaces** manages the selected desktop and shortcut assignments. **Shortcuts** is the shared library for search, labels, icons, covers, tile size and shape. The original files stay in place.
- **Widgets** contains the gallery and your templates. In **Live Canvas**, add text, shape, image and data layers. Move, resize, reorder, lock or hide layers and adjust opacity. An image layer is separate from the card background. Both reference local files; a missing file won't render.
- **Settings** separates Morph and Studio preferences, including modules and configurable space shortcuts. The panel designer is in Themes. Notifications can be expanded and collapsed.
- **Save** commits the draft. Dragging a shortcut or widget directly from Studio to the desktop commits the entire draft and closes Studio.

### Themes: choose the right export

| Actions | Contents |
|---|---|
| Backup / Restore | All spaces and nine settings sections, excluding AI and feeds. Contains personal paths, not the files. Keep this copy private. |
| Layout / Import layout | Geometry and element types only. Import adds a new space without transferring shortcut targets, images or text. |
| Style only / Export with background | Appearance only, or an explicitly included resized group background. Check the image before sharing. |

Restore replaces spaces **in the draft**. Review before selecting Save, or Cancel to discard. Back up the original files separately.

Use Settings → Morph Studio → Modules to select taskbar replacement. If a previous version saved an opt-out, choose replacement once and save. A temporary shell failure no longer revokes consent. Ctrl/Shift or checkboxes select multiple shortcuts. Click a mixed space to add missing links. Local named themes and filtered widget cards are available in Studio.

Unsigned. Guest testing does not establish a pixel-perfect match, physical multi-monitor support or mixed-DPI behavior. Three tests were skipped; see [release notes](RELEASE_NOTES.md). Portable and `--safe` can write preferences and restore shell elements.

For per-user upgrades, leave Launch selected. If startup fails or exits before readiness, Setup attempts to restore the previous binary and shortcuts. A hung process, machine-wide install, deferred launch or file conflict requires manual recovery. Back up your data before upgrading. Binary rollback does not revert profiles.

The [roadmap](ROADMAP.md) lists plans after 0.3. Those modules are outside this build.

### Studio and setup

Click the logo in the top capsule for Morph Studio. The same menu opens Settings. Spaces edits the active composition. Shortcuts opens a drawer with search (Ctrl+F), filters and sorting. Select a row to edit the local display name, icon and membership in multiple spaces. Appearance supports HSV and HEX/RGB for four targets. Themes do not contain the local library. Widgets opens the gallery and Live Canvas.

For a per-user install, type or browse to a folder. Setup adds a Morph subfolder. The existing location is retained unless you explicitly choose to relocate into a separate empty directory. Machine-wide installation stays under Program Files. The installer never silently switches scope.

## Updates and recovery

Back up your settings before updating. Quit Morph and use `morph.exe --restore` if you need to restore Windows shell elements. Previous release: [0.2 RC2](https://github.com/BlackKernyx/Morph/releases/tag/v0.2.0-rc.2). Morph is an independent fork of [Smooth 0.6.0](https://github.com/fursonek/smooth/tree/v0.6.0).

## Build


Install Visual Studio C++ Build Tools, Windows 11 SDK and Rust MSVC x64. In the source directory run

    rustup toolchain install 1.90.0-x86_64-pc-windows-msvc
    cargo +1.90.0-x86_64-pc-windows-msvc test --workspace --locked
    $env:RUSTFLAGS="-C target-feature=+crt-static"
    cargo +1.90.0-x86_64-pc-windows-msvc build --release --locked --target x86_64-pc-windows-msvc -p smooth-shell

For packaging in a Git checkout with Python 3.11 or newer, run `python scripts/package.py target/x86_64-pc-windows-msvc/release/morph.exe`. Check both archives and the SHA-256 manifests in out. See PROJECT_STATE.md for the release checklist.

GPL-3.0-only. Copyright Smooth and Morph contributors. Preserve the corresponding source code, LICENSE, NOTICE.md, MODIFIED.txt and dependency licenses. This is an independent project.


[Русский](README.md) · [Test status](PROJECT_STATE.md) · [Changes](CHANGELOG.md) · [Feedback](https://github.com/BlackKernyx/Morph/issues) · [Optional support](https://boosty.to/blackkernyx/donate) · [GPL-3.0](LICENSE) · [Credits](NOTICE.md)
