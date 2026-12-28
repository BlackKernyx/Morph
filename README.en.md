# Morph for Windows 11 x64

**Use only in an isolated Windows 11 guest or Sandbox.** `--safe` locks replacement off but can save preferences. Windows taskbar and icon recovery paths exist in the shell. Preview is not read-only. Do not try RC1 on your main PC. For a synthetic settings image inside the guest run `morph.exe --render settings-bar demo.png en synthetic` in an empty test folder.

[Русский](README.md) · [Project status](PROJECT_STATE.md) · [Changes](CHANGELOG.md)

Morph is an independent Rust fork of [Smooth v0.6.0](https://github.com/fursonek/smooth/tree/v0.6.0). It extends the native shell with desktop compositions across displays. Switch between profiles without moving files or starting applications. Each profile stores references, groups and loose tiles. The desktop uses Windows icons and the same compositor and motion library as the taskbar. The wallpaper stays with its current provider. Low idle cost is a design goal pending measurements. Design images are concepts. No verified runtime screenshots are available.

**0.1.0-rc.1 is an unsigned test build.** Cross-compiled on Linux. Synthetic RU/EN settings rendering passed on Windows. Shell recovery, multi-monitor behaviour and installation require validation. Use a disposable Windows 11 test session with GPU support and a recovery snapshot.

## Try and recover in a disposable guest

Extract the archive and exit any running Morph instance. From PowerShell run `.\morph.exe --safe` for a locked preview. Run `.\morph.exe --quit` to exit. Double-click morph.exe for normal startup. Without saved consent, choose No for a framed preview, Yes for protected replacement or Cancel to exit. An existing alpha.4 opt-in can carry over. Compact mode sets 80% scale and a 2-unit gap. Settings → Bar → Стиль панели switches between a continuous dock (Цельная) and independently draggable Smooth islands (Островки). Each style remembers its own widget order. Each style inherits pins on first switch and remembers subsequent changes. Select Panes or Morph for Start, and percent, used/total or free GB for RAM. Drag apps or modules, drop a status button on another or use arrows. Ctrl-drag moves an entire block. Start and Search share a block.

Select ••• → Add widget for date/time, CPU, memory, GPU or groups. Drop your own shortcuts into a group. Right-click its header for Large or Custom sizes. Enter icon, tile, spacing, columns and rows separated by spaces, e.g. 92 104 12 3 2. Click outside the field on the profile strip. Available space limits the grid. Right-click an item for a local cover. Preview can still save preferences. Use an isolated Windows VM. See [publication guide (RU)](PUBLISH.md) and [security](SECURITY.md).

 Close Smooth before testing replacement. In General enable the Morph panel and desktop, then enable taskbar replacement. This also requests icon replacement if the desktop is enabled. You can independently restore Windows icons. Run `.\morph.exe --restore` to exit, clear the opt-in and request recovery. Leave Explorer running.

Choose a profile at the top, use the ellipsis menu to duplicate or import items, then edit the layout. Click empty space in edit mode to add a group. Drag its header to move it. Click to select, Ctrl-click to extend selection, double-click to open. Right-click for Morph actions. Scroll over the profile control or a group to change pages. File import is manual after initial setup. Search launch history is optional and local. Screenshot previews require accessible local image data. Settings are stored under `%LOCALAPPDATA%\Morph`. Never include that folder in reports.

Morph-Setup.exe runs the same executable in visual setup mode, also available via `morph.exe --install`. Setup asks before installing to the current user account. Startup at login is optional. Uninstall via Installed apps or `morph.exe --uninstall`. Removal of local data requires separate confirmation. Some dialogs are still in Russian.

## Build

Install Visual Studio C++ Build Tools, Windows 11 SDK and Rust MSVC x64. In the source directory run

    rustup toolchain install 1.90.0-x86_64-pc-windows-msvc
    cargo +1.90.0-x86_64-pc-windows-msvc test --workspace --locked
    cargo +1.90.0-x86_64-pc-windows-msvc build --release --locked -p smooth-shell
    .\target\release\morph.exe --safe

For packaging in a Git checkout with Python 3.11 or newer, run `python scripts/package.py target/release/morph.exe`. Check both archives and the SHA-256 manifests in out. See PROJECT_STATE.md for the release checklist.

GPL-3.0-only. Copyright Smooth and Morph contributors. Preserve the corresponding source code, LICENSE, NOTICE.md, MODIFIED.txt and dependency licenses. This is an independent project.

## Known issue and 0.2 roadmap

During a group or widget drag, only the text may follow the pointer until release. Moving the whole card is planned for 0.2 alongside a top profile editor, a shared shortcut catalog with reversible hiding, an existing app and shortcut picker for profiles and groups, and per-group styling. These changes are pending.
