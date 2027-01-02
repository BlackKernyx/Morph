# Morph 0.3.0

Approved Windows 11 x64 release, unsigned.

- Spaces organize desktop membership and layouts. Shortcuts controls appearance; Widgets and Live Canvas provide the library and custom widget editing. Themes provides saved themes, live preview, palette, independent panel designer and separate backup controls.
- Morph Studio and Morph settings are in one window. Desktop and taskbar replacement are independent. Configurable hotkeys, grouped context menus, grid overrides, animations and notifications are available.
- Release executable SHA-256: 4DF71CE8070ACF081285A1257F335EC796304C1898BCED3B81725E33086F189A (6276608 bytes). Locked, offline x64 MSVC static CRT release build; warnings denied. In Windows Sandbox, 380 tests passed, 3 ignored, 0 failed.
- Corrected release verified in Sandbox: named theme, light preset, background load, palette and Save theme together; four desktop/taskbar combinations, shared desktop without mirrored icon overlap, live clock and drag. Earlier 0.3 candidate verified upgrade from public RC2, forced rollback, profile retention and unchanged Explorer process; installer code is unchanged in the corrected candidate.
- Physical multi-monitor, mixed DPI, low-spec performance and live online update require further testing. Three OS integration tests were ignored. Back up settings before installation.
- Personal backup includes local paths, excludes AI and feeds; portable layouts include geometry and element types only. See README, RELEASE_NOTES and CHANGELOG.
- Orbit, Jarvis, Morph Hub and advanced extensions remain future work.

The final publication rebuild removed potentially sensitive synthetic fixture content from the standalone rendering helper. Runtime behavior and approved UI are unchanged; all 380 tests passed again and the actual Studio, Themes/background loading and Live Canvas and synthetic settings rendering were verified in the isolated guest.
