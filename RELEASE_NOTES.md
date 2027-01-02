# Morph 0.3.0 · Windows 11 x64

Утверждённая сборка. Сохраните копию настроек перед установкой и по возможности сначала проверьте её в Windows Sandbox.

## Что изменилось

- **Morph Studio.** «Пространства» управляют составом рабочего стола, «Ярлыки» — общей библиотекой и оформлением плиток. Размер свободного ярлыка сохраняется после переноса и перезапуска.
- **Виджеты.** В галерее есть поиск, календарь и таймер с прогрессом всего сеанса. Live Canvas позволяет сохранять шаблоны с текстом, фигурами, данными и отдельными слоями локальных изображений. Файлы изображений остаются на диске.
- **Панель и рабочий стол.** Их можно включать независимо. «Показать рабочий стол» при активном столе Morph сохраняет виджеты и ярлыки. Меню открываются поверх обычных окон. Настраиваются сочетания переключения пространств. Уведомления можно раскрывать и сворачивать.

## Перед восстановлением

В «Темах» выберите нужную пару действий:

- **Копия → Восстановить** заменяет в черновике все пространства и девять разделов настроек. AI и ленты (`feeds`) не входят в копию. Личные пути сохранены, сами файлы не вложены. Не передавайте копию другим людям.
- **Схема → Импорт схемы** добавляет новое пространство. Переносятся геометрия и типы элементов, но не локальные ярлыки, изображения или текст. Слой изображения без файла сохраняет геометрию, но не показывает картинку.

Проверьте черновик и выберите «Сохранить» или «Отмена». Отдельный «Экспорт с фоном» по явному выбору включает уменьшенное изображение фона группы.

## Что проверено

До смены версии в Windows Sandbox подтверждены восстановление с отменой и сохранением, импорт пятого пространства без изменения четырёх исходных, сохранение положения плитки 2×2 и отображение изображения после перезапуска. В ходе проверок ветки также прошли установка, обновление с 0.2 RC2 и принудительный откат. Откат программы не заменяет резервную копию профиля.

Последний прогон **до смены версии** с `-Dwarnings`: 371 тест прошёл. Три теста не запускались: `games_windows_has_seen_are_listed`, `show_desktop_minimizes_and_restores_a_window`, `the_run_window_comes_to_the_front`. Ручная проверка «Показать рабочий стол» не заменяет пропущенный тест.

Несколько физических мониторов и смешанный DPI не проверены. Попиксельное совпадение с макетами не подтверждено. В госте работали переназначенные сочетания; для Ctrl+Alt+Right через RDP событие не поступило, физический ввод не проверен. Новые бинарники и архивы 0.3.0 требуют отдельной проверки.

История предварительных сборок сохранена в [CHANGELOG.md](CHANGELOG.md).

## Final candidate verification — 2 January 2027

SHA-256 `BBF314ED11DE5C2AA6CA825914740862A1F00303607D2C924D501E608EEC3500`; 6,234,624 bytes. 371 tests passed, 3 ignored, 0 failed. Exact 0.3.0 binary tested in Windows Sandbox: forced RC2 upgrade failure restored the previous binary, config, desktop and version; normal retry preserved the custom space and marked the app 0.3.0. All four desktop/taskbar combinations, creation of a three-layer live widget and 2x2 shortcut were verified. Physical multi-monitor/DPI testing remains outstanding. This was the earlier unsigned morning candidate.

## Corrected candidate verification - 2 January 2027, 16:30 MSK

Supersedes the morning candidate: SHA-256 `D3550558DC1384B5767C33DC75DE5FD152C0F43AEF0C6F597C9C3F99B69CEA45`, 6,277,632 bytes. Release compilation with -Dwarnings succeeded. Exact candidate: 380 tests passed, 3 ignored, 0 failed in Windows Sandbox. Themes now has four collection cards, a live multi-mode preview with image loading, a vertical appearance inspector, numeric sliders and a separate advanced section. The palette and Save theme action worked together; a named theme was created and the light preset and background image were tested. In the shared desktop configuration, native shortcuts no longer overlapped Morph mirror groups; the live clock remained available and moved as a unit. All four desktop/taskbar modes were retested and restored. Native multi-monitor and mixed DPI remain unverified; RC2 upgrade and rollback were tested on the earlier morning candidate. The maintainer approved the corrected build for release.
## Publication build verification

SHA-256 4DF71CE8070ACF081285A1257F335EC796304C1898BCED3B81725E33086F189A; 6276608 bytes. Sanitized the synthetic render fixtures only. Locked release build and check with warnings denied passed. 380 passed, 3 ignored, 0 failed in the isolated Windows Sandbox. Verified actual shell, Spaces, Widgets, Themes with loaded background, Live Canvas, and synthetic settings render (exit 0). The preceding 16:30 corrected candidate's full UI and shell regression tests remain applicable to unchanged production code. Physical multi-monitor/DPI testing remains outstanding.
