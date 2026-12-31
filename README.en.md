# Morph 0.2.0-rc.2 · Windows 11 x64

**RC2** adds a high-contrast clock face and two-line shortcut captions.

Switch from a project desk with notes and a timer to a grid of large game tiles. Each profile keeps its own layout while files stay in place. Morph is an independent Rust fork of [Smooth 0.6.0](https://github.com/fursonek/smooth/tree/v0.6.0) with a native taskbar, search, tray and window switcher.

**[Download Morph · Setup](https://github.com/BlackKernyx/Morph/releases/download/v0.2.0-rc.2/Morph-Setup.exe)** · [Portable](https://github.com/BlackKernyx/Morph/releases/download/v0.2.0-rc.2/Morph-Portable.zip) · [Source](https://github.com/BlackKernyx/Morph/releases/download/v0.2.0-rc.2/Morph-0.2.0-rc.2-source.zip) · [SHA-256](https://github.com/BlackKernyx/Morph/releases/download/v0.2.0-rc.2/SHA256SUMS.txt)

**[Development news and updates — @blackkernyx on Telegram](https://t.me/blackkernyx)**

Unsigned candidate for a disposable Windows Sandbox only. Even `--safe` can write preferences and restore shell elements. In the guest, keep the exact name **Morph-Setup.exe** for offline installation. For portable use extract **Morph-Portable.zip** and run **Morph/morph.exe**. Both use the Windows user's settings. Choose unified or island layout under Bar.

![Morph 0.2 RC2 · Windows Sandbox](https://github.com/BlackKernyx/Morph/releases/download/v0.2.0-rc.2/Morph-RC2.png)

In a disposable Windows Sandbox, upgrading from 0.1.0-rc.1 preserved the test profile and settings. Windows icons and the taskbar returned on exit. Manual rollback restored the original executable but the older version placed cards differently. Motion smoothness, dual displays, mixed DPI, hardware GPU and live online updates remain unverified.

Use **＋** in the top strip to create, copy, rename or remove a profile. Enter saves text and Esc cancels. **Catalog** toggles references without touching files. Right-click a shortcut to move it between profiles. **Widget Studio** offers groups, clocks, calendar, notes, timer, quick settings and live metrics. Right-click a header for sizing and colour. Drag the header or any part of a widget. Templates do not run scripts.

Under About, choose Check now or enable six-hour checks. Pre-releases require separate opt-in. After consent Morph checks size and SHA-256 against GitHub metadata and SHA256SUMS. Integrity checks cannot authenticate the publisher. Quit Morph and run the verified installer manually from the folder that opens. Registered upgrades retain the prior installer in `%LOCALAPPDATA%\Programs\Morph\rollback-<time>`. Quit and run that copy to revert the binary. Back up guest settings separately. Use `morph.exe --restore` inside the guest if necessary. Uninstall via Installed apps.

## Build


Install Visual Studio C++ Build Tools, Windows 11 SDK and Rust MSVC x64. In the source directory run

    rustup toolchain install 1.90.0-x86_64-pc-windows-msvc
    cargo +1.90.0-x86_64-pc-windows-msvc test --workspace --locked
    cargo +1.90.0-x86_64-pc-windows-msvc build --release --locked -p smooth-shell

For packaging in a Git checkout with Python 3.11 or newer, run `python scripts/package.py target/release/morph.exe`. Check both archives and the SHA-256 manifests in out. See PROJECT_STATE.md for the release checklist.

GPL-3.0-only. Copyright Smooth and Morph contributors. Preserve the corresponding source code, LICENSE, NOTICE.md, MODIFIED.txt and dependency licenses. This is an independent project.


[Русский](README.md) · [Test status](PROJECT_STATE.md) · [Changes](CHANGELOG.md) · [Feedback](https://github.com/BlackKernyx/Morph/issues) · [Optional support](https://boosty.to/blackkernyx/donate) · [GPL-3.0](LICENSE) · [Credits](NOTICE.md)
