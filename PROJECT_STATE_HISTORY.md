## Morph 0.3.0-alpha.14 · 31 декабря 2026

Ветка develop/0.3. Код fe437268feeb5cabe55d50d0c6c3f39dd2c33d5b от a73a688. Неподписанная сборка для Windows Sandbox. Публичной остаётся 0.2.0-rc.2.

- Настройки → Дизайнер панели. Раздельное оформление цельной панели и островков в каждом пространстве. Ползунки и пошаговые кнопки меняют радиус, шаг приложений, промежутки, поля центра, прозрачность и оттенок. Настраиваются контур, разделители, тень, сегменты и отметки приложений. Один жест отменяется за один шаг. В превью показана геометрия, за состав отвечает раздел панели. Сброс возвращает штатные параметры активного стиля.
- Ярлыки → Размер и обложка. Формы от прямоугольника до капсулы, размещение целиком либо заполнение с девятью привязками кадра, размеры до 6 × 4 с адаптацией к монитору. Сетка группы ограничивает фактический размер. В инспекторе групп можно изменить число столбцов. Права на обложки остаются у авторов.
- Темы → Только стиль / Экспорт с фоном. JSON v2 содержит оформление обеих панелей и по явному выбору уменьшенный фон группы. Изображение видно получателю. В файл не попадают путь, метаданные, ярлыки и команды. Прежние темы v1 читаются. Импортированные пиксели записываются в папку Morph при сохранении. Отмена не меняет конфигурацию. Используйте новое имя файла.

Облачные тесты ядра прошли 189/189, после доработки плиток также повторно пройден целевой тест размеров, перестановки и загрузки. Проверки интерфейса этой сборки идут отдельным протоколом QA. Для стабильной версии нужны повторные проверки панели, уведомлений, восстановления, установщика и обновления, позднего Explorer, физических дисплеев, DPI и ресурсов. Следующий этап после приёмки 0.3 объединяет функции 0.4 и прежней 0.5, Hub остаётся финальным этапом.

## Morph 0.3.0-alpha.13 · 31 декабря 2026

Windows x64, код 6fe15915c0a939a00db46b14ccbe5a0d088a062b, develop/0.3 от 20b2eb9. Локальная альфа для отдельной Windows Sandbox. Нижняя панель сохраняет прежний дизайн.

5c9f48a меняет порядок окон, отпускание мыши при вызове меню Windows и проверку границ карточек. bf219a5 встраивает исходные разделы настроек в окно Studio, разделяет назначение и оформление ярлыков. 18a1b59 добавляет сетку галереи, перетаскивание на рабочий стол, выбор значков из набора или файла и фон групп. Локальные ссылки на изображения не экспортируются. bf6378a исправляет аварийное завершение меню при отрисовке дополнительных команд таймера и быстрых настроек, найденное в Sandbox. 6fe1591 передаёт активацию потоку рабочего стола перед WM_CONTEXTMENU и усиливает контраст в редакторе. Настройки при выключенном столе доступны старым способом.

В облаке прошли 185 из 186 проверок ядра с устаревшим номером в тесте версии. После актуализации теста прошли все 9 проверок обновлений, включая исправленную. Отдельно прошли 4 проверки капсулы и 4 проверки путей.

В промежуточной версии 18a1b59 на гостевой Windows подтверждён возврат панели и значков при сбое без перезапуска Explorer. Не использовать эту ревизию. В bf6378a меню перестало падать, но осталось окно XAML поверх Studio. Проверены в госте добавление часов, перенос графика на стол, смена размеров часов, отображение встроенных настроек и обычный выход. Следующая приёмка в Sandbox через morph.exe из корня Portable. Меню Windows → Studio → создать → повторить → проверить обычное окно. Назначение и оформление, перетаскивание виджета, встроенные настройки, сохранение после перезапуска, выход и возврат панели. Результаты гостя в отдельном QA. До выпуска обязательны ранее не закрытые проверки из истории, включая вход в Windows, масштабирование, второй монитор, обновление и откат. Публикация только с разрешения.

## Morph 0.3.0-alpha.12 · 30 декабря 2026

Код Windows x64 aaf22b66a5b1a07f7d1d623c18650d2325285eb6. Базовая проверка 786a0fa от 1b5406a. Исправлена запись временного сбоя скрытия Windows в постоянные настройки. Поздний запуск Explorer ждём без расходования попыток. Запрос сохранения исходной панели повторяется после её появления. Запуск защиты перекрывается по времени с подготовкой интерфейса. Завершение регистрации защиты обязательно до замены. Перечисление окон и чтение истории отложены до первого кадра.

В Studio доступны массовая видимость ярлыков в пространствах, общие модули, перестановка быстрых действий, фильтры виджетов и сохранение локальных именованных тем. Сокращена капсула. Обновлены проверки переноса пользовательской установки. Нижняя панель сохраняет прежний вид.

Проверка в облаке прошла для 184 тестов ядра, ещё одного теста темы, четырёх тестов путей и трёх тестов капсулы.

В Sandbox на 786a0fa проверены запуск Portable, оба состояния замены после рестарта, выход и watchdog, три состояния видимости ярлыков, общий перенос, создание и переименование пространств, сохранение шаблона часов, темы и порядка плиток. Проверены перенос alpha.10 → alpha.12, пути регистрации и ярлыка, совпадение хешей настроек и профилей. При отказе запуска в отдельном переносе alpha.12 → alpha.12 восстановлены прежние пути, запуск вручную. Удаление после выхода сохранило данные. Первые кадры после рестарта за 125–146 мс от старта процесса в госте.

В aaf22b6 устранена запись статуса таймера в слой индикатора пространства. Подтверждение удаления поверх активного рабочего стола по умолчанию предлагает отказ. Проверить оба исправления в чистой Sandbox и приложить отдельный протокол. Дальше проверить обе схемы панели с последовательными уведомлениями, завершить объединение расширенных настроек и перенос изображений темы. Проверку обновления по сети, реального входа, двух мониторов и смешанного DPI ещё предстоит выполнить. Не выпускать как стабильную версию.

[Предыдущие этапы и матрица функций](PROJECT_STATE_HISTORY.md)


## 0.3.0-alpha.11 · 30 декабря 2026 · тестовая версия

Перенос пользовательской установки через мастер, проверка папки, регистрация и возврат прежней версии при отказе запуска из мастера. В Studio разделены состав режима и общая библиотека, добавлены локальные подписи и значки, прокрутка, поиск и меню. Редактор темы поддерживает ввод HSV, HEX/RGB и четыре роли цвета. Верхняя капсула получила меню логотипа, отдельные действия и подсказки. Внешний вид панели задач по умолчанию сохранён.

Неподписанная сборка для Windows Sandbox. Ограничения автоматического отката и инструкции указаны в README. В Linux прошли 180 тестов ядра и 6 автономных тестов установщика и капсулы. Результаты Windows фиксируются отдельно по хешу сборки.

## 0.3.0-alpha.10 · 2026-12-30 · локальная сборка Windows x64

В Sandbox при переходе с RC2 на alpha.9 повторился тур. Alpha.10 учитывает ранее подтверждённый выбор активного режима при наличии сохранённых настроек.

Live Canvas получил выбор источника, шрифта и действия из меню, изменение размера мышью, локальное фото для проверки контраста и подтверждение перезаписи шаблона. Уточнены адаптер Frame Rust, фокус строк при перестановке кнопок и позиция тостов. Внешний вид панели по умолчанию сохранён.

Перед запуском обновления повторно проверяется установщик. Для текущего пользователя при запуске из мастера предусмотрено восстановление прежней программы при отказе старта или раннем завершении. Таймаут живого процесса, общая установка и отложенный старт требуют ручного восстановления. Миграция данных назад не выполняется. Не подписано. Только для одноразовой Windows Sandbox. На Linux пройдено 178 тестов ядра. Фактическая приёмка Windows документируется отдельно в отчёте QA по хешу сборки.

## 0.3.0-alpha.8 · 2026-12-30 · private test only

Follow-up from the alpha.7 Sandbox session. Reposition the desktop window after activation, reserve a larger grid cell for poster groups and adjust Studio glass. Alpha.7 passed root Portable start, reverse marquee, Shift/Ctrl, group move, space creation, duplicate rejection, Escape, successive renames, direct placement from catalog, blank canvas to four layers, template, desktop, same layout hash after restart, cover crop, group move and clean exit. It could rise over an open window after clicking empty space. Prefer alpha.8 for isolated testing. See separate QA for actual retest scope. No public release.

## 0.3.0-alpha.7 · 2026-12-30 · private evaluation

New Studio navigation, compact catalog, drop to desktop, per-space glass and accent settings, Live Canvas layers and private templates. Desktop selection uses a composition rectangle. Name edits moved out of the clipped capsule. Cover positioning uses a per-space focal point. Portable now starts from morph.exe at the archive root. No new code in the taskbar. This build is unsigned.

Acceptance refers to the separate alpha.7 QA record only. Tests below belong to earlier builds. Known boundaries include single-monitor marquee, grid fitting on smaller displays, local-only image references and glass / light / dark canvas backdrops. Title-based template saving replaces a draft of the same name. There is no arbitrary code or web binding. Verify shell recovery, changes across multiple monitors and DPI, real media, signing, upgrades and rollback before release.

## 0.3.0-alpha.6 · 2026-12-29 · private test build

Follow-up to alpha.5. Studio shows four larger previews per page, including group grid spans, the system clock beside telemetry, and a clearer primary action. The desktop resolves group collisions at render time. Personal and public desktop shortcuts with the same name, target, arguments and working directory are presented as one reference. Original files stay in place. The bottom taskbar artwork remains unchanged.

### Sandbox findings from the preceding alpha.5 build (5af3fd2)

Windows Sandbox, 2032 × 1111, offline, vGPU disabled. Verified a custom per-user path, a desktop shortcut without a Start shortcut, setup launch and onboarding with both shell modules enabled. The catalog showed 39 Start entries, including programs without a desktop link. Tested reverse sort, search, images, documents and folders, shared visibility in two spaces, independent hiding and several widgets. The live guest showed a horizontal 2×1, portrait 1×2 and square 1×1 tile together. The inspector resized by mouse to 2×2. Verified byte-identical layout after normal quit/restart and after discarding a draft. All seven original guest files retained their hashes. Explorer and the stock desktop were visible again after normal exit. The guest had no playing media session. Two five-second process snapshots are insufficient for resource claims.

The guest also reproduced identical Edge links in two desktop folders and a collision after moving a group. These motivated alpha.6. Fourteen desktop regression tests cover placements, aliases, spans and persistence. Confirm behaviour interactively in the exact alpha.6 package. Test guest reports and captures are kept outside the source tree.

## 0.3.0-alpha.5 · 2026-12-29 · private test build

Studio now uses a more transparent backdrop, keyboard focus and short transitions. Desktop and Start apps are separate catalog tabs. Group tiles use per-space spans with a corner handle, keyboard steps and local covers. The built-in System and Media templates use Windows measurements and media transport controls. A narrow data-only Frame format adapter is experimental. The default lower taskbar design is unchanged. Unsigned. Test only in a disposable Windows Sandbox.

### Acceptance gates

- Linux core tests cover mixed spans, paging, reordering, serialization, desktop filters, tour combinations and strict widget parsing. They cannot verify Windows composition or input.
- In an isolated guest test the setup entry point, custom current-user path, independent shortcut choices, onboarding, original file hashes, both catalog tabs, filters, moving into a group, drag/keyboard sizing, switching and reopening. Verify actual PNGs. Record outcomes separately against the exact build hash.
- Still require targeted tests of all-user scope with consent, online update, upgrade and recovery, notifications in Islands, DPI and multiple monitors, measured idle load, media controls with an active player and physical GPU telemetry. Rollback is manual. No benchmark or claim of complete Frame compatibility.

## 0.3.0-alpha.4 · 2026-12-29 · local test build

Compact active workspace pill, anchored workspace picker, widget contrast, telemetry tracks, Studio labels and icon loading. The lower bar artwork and defaults are unchanged. Native five-step setup and separate first-run tour. All four opt-in combinations round-trip through TOML. Updating uses the registered path and scope. The all-users path is fixed to Program Files and requires Windows elevation. Per-user configuration remains separate. No automatic rollback. Review the external QA report for actual Sandbox coverage. Unsigned and unpublished.

## 0.3.0-alpha.3 · 2026-12-29 · local test only

Native workspace switcher and Studio with shared catalog, draft edits across spaces, widget templates and style-only JSON. Stable status keys, arrow and drag controls in settings. Update progress, hide, explicit install after verification. No visual redesign of the lower taskbar. Unsigned. Test only in disposable Windows Sandbox. Manual rollback via previous saved installer. Automatic rollback, hardware DPI, GPU, mixed monitors and public network update are unverified. See ROADMAP.md.

# 0.3.0-alpha.2 · 2026-12-29 · local test build

Parent 63ce3b1, alpha.1. Two disconnected Windows Sandbox guests with vGPU disabled. In the first, installed via Setup, launched via its button, saw preview before activation and one active taskbar afterwards. Selected synthetic A+B for Development and C for Games, switched back, exited and relaunched. Checked JSON, screenshots and each shortcut hash. Moved Apps before CPU with Ctrl in unified and CPU before memory in islands. Verified both orders on disk after restarting. Explorer remained alive. Normal exit and a separate forced exit of the guest shell with watchdog running both restored Windows icons and taskbar. Captured 150 real guest frames in 15 s. No host capture.
In a fresh guest installed public RC2 (SHA-256 c059a36a9f2ddef9ce5f5cac22004203a090942813a90c7833a707fdbb1660fe), selected Games and islands. Updated from the running version to alpha.1, saw temporary Windows, confirmed no repeated consent dialog. Started the manual rollback setup from its verified backup. Both launches preserved desktop.json and config.toml byte-for-byte and shortcut hashes. No automatic rollback, dual physical monitor, mixed hardware DPI, GPU, login or network update acceptance.

Alpha.2 changes toast surface identity, local transition, monitor selection and work-area clamp. Profile style checkboxes use push-button rendering for contrast. New geometry test covers upper and lower taskbars, negative and positive monitor coordinates, four scale factors and multiple toast sizes. Eight release tests passed. Alpha.1 Windows results above do not certify the new binary. No publication.

# Morph 0.3.0-alpha.1 · develop/0.3 · 2026-12-29

Private local work from public 9af060c. No tag, push or release. GNU Windows x64 cross-build on Linux. Core tests passed (157 unit and 6 malformed-input tests). The order test writes and reloads TOML. The A+B / C selection test serializes and reloads JSON in memory. Neither test controls Windows. No current Windows run, real 0.3 screenshot or recording. Bufonidae offline.

### Implemented

- Stable island identity and snapshot of visible drop targets. The preview moves the block with the original grip and reserves its rail slot. Commit order on release. Separate order per style. A single desktop target translates the entire captured visual subtree on a single display. Multiple monitors retain the cross-window route.
- Modeless per-profile catalog and draft. User and public desktop entries (excluding hidden/system files), shell virtual objects, indexed applications, remembered paths, explicit local paths. An app still being indexed may require reopening. Save checks that the original mode has not changed. Configured groups retain selected members. Removing a selection does not modify disk objects.
- Desktop Studio presets and a small style sample. Copy/paste JSON in Advanced. Scale 70–120, gap 0–24, opacity 25–95, radius 4–26, RGB accent as decimal, compact, snap and light booleans. Theme syntax rejects unknown fields and invalid ranges. Control Center uses nine fixed action IDs, zero hides a slot. No script, URL or command input from a theme.
- Control Center optional in top strip. Display, sound, Wi-Fi, Bluetooth, night light and power open OS settings pages. Temporary keep-awake uses a thread execution request. Profile switch and catalog stay in Morph. Existing taskbar controls remain. New games groups use two columns. Reviewed both approved concepts privately. Work reference emphasizes compact left icons and separate project groups. Gaming reference emphasizes large covers and right-side metrics. No artwork shipped, no visual parity claim.
- First-run choice after a visible preview bar. A remembered preview or existing activation avoids a repeated question. Some feeds deferred by 1.2 s. MORPH_TIMING=1 enables startup.txt with initialization timings, process CPU time and working set, not sign-in latency. Light reduces desktop motion only.
- Recognize both checksum filenames with exact GitHub URLs, explicit consent and a second installer digest check. Setup is a separate process. It stages in the install directory, compares bytes, preserves the previous executable under rollback-<version>-<time>, asks Morph to quit and checks restoration before renaming the staged file. Shows actual stages and launch choice. The Windows desktop may be visible. A failed switch leaves Windows available. No claim of seamless handoff, automatic rollback or transactional registry updates.

### Windows gate before any distribution

Use fresh, offline Sandbox guests only. Keep the host unchanged. Start with a read-only input mapping, copy to a guest-local directory. No host desktop capture. Do not run verify-safe.ps1 on the host.
1. Clean Setup, preview, close, restart, apply explicitly from settings. Check visible prompt sequence and no second shell owner. Test both styles and Ctrl-drag Apps across CPU and Status, one app without Ctrl, disabled modules and order after restart.
2. Create three synthetic desktop shortcuts A, B, C. Record hashes and paths. New profile with A+B, second with C, first again, cancel changes, save changes, restart, disable Morph, compare all paths and hashes. Record editor and real group movement including cancellation and multi-selection. Check clock, calendar, CPU/RAM, GPU only if available, note, timer and local covers.
3. Exercise center enable/disable, tile order, size, keep-awake release, reset, undo, JSON rejection and global versus local theme. Measure startup and idle load. Check graceful exit, crash recovery, restore and uninstall separately.
4. In another guest install the actual verified public RC2, configure modes, pins, startup choice and settings. Quit and back up guest settings. Restart RC2 and run this Setup offline. Observe progress, refusal, restoration, timing and profile integrity. Test locked-file failure. For manual rollback quit Morph, verify Windows is visible, use the backed-up Morph-Setup.exe and restore the guest settings snapshot if necessary. Old builds can drop newer fields. Recheck after restart. No update or rollback acceptance yet.
5. Remaining scope includes full custom button/menu artwork, broader theme editing, visual checks of dialogs, direct device controls beyond supported settings links, versioned activation and readiness rollback. Mixed DPI, two physical displays and GPU require separate hardware checks. No production recommendation.

# 0.2.0-rc.2 · 2026-12-29

Based on d9ad790. Only clock contrast and desktop shortcut captions changed in the UI. RC1 Sandbox follow-up confirmed interactive setup, both bar styles, group and clock placement, mode switching, offline feedback, same-version update, crash recovery and uninstall with preserved settings. Rollback installers remain on disk. This evidence applies to 0.2 RC1 only. Recheck the published 0.1 RC1 upgrade, rollback, labels and clock on RC2. Release is gated on owner approval.

# 0.2.0-rc.1 · 2026-12-28 · develop/0.2

Base v0.1.0-rc.1 (aaada88610ead011fbce0e7aa4aaeea3a983cf2b). Candidate only. No changes to the published release.
Drag now hands the full glass composition subtree to the transient window during capture. Drop uses the original logical anchor and a bounded free position. Profile links survive hiding in desktop.json. Widget templates are typed choices with no script host. Launch and setup share a native command-link prompt with the Morph icon and foreground handling.

Windows acceptance pending. In a fresh disposable Windows Sandbox check both EXE entry points, dialog visibility, install and uninstall, unified and island settings after restart, group drag at intermediate frames and release, profile and note persistence, catalog hide/restore, timer and GPU fallback. Verify taskbar and icon recovery after exit, --restore and a guest-only crash. Capture guest-only synthetic screenshots. Mixed DPI and physical dual monitors require separate checks. Never run shell tests on the host.

## Evidence and operational limits

The earlier 0.2 binary passed Sandbox startup, synthetic RU/EN rendering, both configured styles in preview, profile file creation, quit and setup cancellation. Window capture returned black frames. This does not verify visual quality or the new updater binary. Local Linux smooth-core tests passed including release channel, hash mismatch and refusal tests. Release metadata comes from the public GitHub API. The user launches the installer manually. Rollback copies remain in the installation directory for manual recovery. No automatic data downgrade.

## Roadmap after 0.2 acceptance

0.3 — Optional Control Center button and Samsung-inspired editable shade without replacing existing indicators. Order, size and visibility, display timer, keep awake, brightness, volume, power, supported Wi-Fi, Bluetooth and night light, modes and safe shortcuts. Morph Studio inside settings with basic and advanced modes, local icons, sizing, spacing, radii, opacity, colour, motion, placement and behaviour globally or per profile, preview, undo, reset and validated theme import/export. Optional delayed-work startup using a current-user Task Scheduler logon trigger with no artificial delay. Show desktop and taskbar first, defer heavy widgets, measure startup time, CPU and RAM and provide a lightweight mode. Preserve Explorer and check for flashes.

0.4+ — Morph System for display, audio, power, startup, storage and personalisation. Launcher / Command Palette and Smart Workspaces for opt-in app launch and window/monitor restoration. Each module independently configurable. No arbitrary code or changes to original shortcuts.

## Historical 0.1 notes

# Morph 0.1.0-rc.1 · 2026-12-28

**Только для изолированной Windows 11 в виртуальной машине или Sandbox.** `--safe` блокирует включение замены, но может сохранять настройки. В коде есть пути восстановления штатной панели и значков Windows. Это не режим только для чтения. Не запускайте RC1 для просмотра на основном ПК. Для проверки интерфейса в гостевой системе без запуска оболочки используйте `morph.exe --render settings-bar demo.png ru synthetic` в новой пустой папке.

## Известная проблема и планы на 0.2

При перетаскивании группы или виджета за указателем иногда следует только текст. Подложка перемещается после отпускания. В RC1 это не исправлено. В 0.2 планируется перемещать карточку целиком с сохранением точки захвата. Также в планах верхнее меню создания и редактирования режимов, общий каталог ярлыков со скрытием и возвратом без удаления файлов, выбор существующих приложений и ярлыков для профиля или группы и индивидуальное оформление групп.

2026-12-28 · В Windows выполнены --version и автономный рендер settings-bar на русском и английском. Пользователь проверил часть интерфейса RC1. Установка, удаление, восстановление и аварийный выход в изолированной Windows пока не подтверждены. Ниже сохранена история этапов.

Кандидат для тестирования. Восстановленная база alpha.7 (8fa454b по истории проекта), SHA256 исходного архива bcea1823b4a6c97db80c119fce7ff95ca9016f8f328897138e185043a7315874. После сброса облачного диска правки RC восстановлены по описанию. Для проверки доступны два локальных снимка Git. Полной прежней истории нет. Публиковать только проверенное дерево исходного ZIP.

| Функция | Реализация и проверка до публикации |
|---|---|
| Панель | Исправлен принудительный порядок цельной панели. Перетащить модули, приложения и кнопки статуса. Ctrl перемещает блок. Проверить стрелки и выключатели, обе темы, закрепления, возврат в профиль и перезапуск. Пуск и поиск связаны, основные контейнеры обязательны. Значок «Окна» нарисован геометрией. RAM в процентах либо десятичных GB. |
| Профили | При уходе из профиля сохраняется Bar. Первое посещение наследует текущие параметры. При смене стиля отдельно сохраняются последовательность модулей, системные кнопки и закрепления приложений. Пины трея и формат RAM общие между стилями одного профиля. |
| Виджеты | Дата с часами, CPU, RAM, GPU (PDH, максимум суммарной загрузки по движкам). Проверить отсутствие данных и смену драйвера, группы с обложками, шаблоны и ручной ввод размеров. Перевод RU/EN новых настроек, часть прежних диалогов остаётся русской. |
| Перенос | Проверить порог, Ctrl-выделение, замену мест, переход 100→150% и отрицательную координату дисплея. При MORPH_TIMING=1 last-drop.txt измеряет обработку обычного переноса с записью. На одной странице используются готовые слои. Смена монитора или состава страницы может потребовать перестройки. Плавность и задержка первого кадра не измерены. |
| Установка | Проверить отказ и отмену, занятый путь, обновление поверх тестовой версии, восстановление и удаление с сохранением данных. Регистрация пути проверяется перед заменой. Скрытая автоустановка отключена. |
| Проверка | В Linux пройдено 150 core, 7 motion и 2 morph. Rust 1.90.0, cargo build --profile fast --locked --target x86_64-pc-windows-gnu с strip и remap, тестовый EXE shell собран с --no-run. Это не проверка Windows. CI MSVC и рендер синтетических экранов требуют Windows. Проверить интерфейс, watchdog, реальное восстановление, приложения, уведомления, обои и условия ниже. |

Обычный --safe не является песочницей для настроек. Для автономного рендера в новой пустой папке используйте morph.exe --render settings-bar demo.png ru synthetic. При этом не запускается оболочка и не загружаются значки приложений. Черновик релиза и действия владельца описаны в PUBLISH.md.

## История предыдущего этапа

# Morph · 0.1.0-alpha.7 · 27 декабря 2026

Ветка morph-shell восстановлена из архива alpha.6 (75f25c9) на основе точного тега. Старый макет eframe в поставку не включён. База нового приложения — актуальный при проверке стабильный Smooth v0.6.0, f8599a83c7216d11eca02cb884f4af203839281f, GPL-3.0-only. В v0.5.0 раздел Recent читал ссылки Windows, отдельного журнала запусков из поиска не было. PR https://github.com/fursonek/smooth/pull/696 и https://github.com/fursonek/smooth/pull/710 изучены, исходники PR не переносились.

## Alpha.7 · панель и всплывающие окна

Сверены нижние части свежего частного снимка и обоих концептов. На снимке alpha.6 три независимые подложки. На игровом концепте одна широкая поверхность с тонкой рамкой, бликом, внутренними капсулами, разделителями и бирюзовыми индикаторами. Рабочий концепт показывает привязку поиска к левой части. Эти изображения отсутствуют в поставке. Собственный кадр Windows для сравнения пока недоступен.

| Проверяемая часть | Изменения и ограничения |
|---|---|
| Цельная | По умолчанию один Glass на дисплей, общий радиус 21, высота 54. Внутренние капсулы, блик и разделители отрисовываются при смене геометрии или стиля. Ширина зависит от состава и экрана. Три прежние подложки удалены. Игры, обои и личные файлы не включены. |
| Островки | Сверены layout.rs, bar.rs и config.rs с тегом Smooth v0.6.0. Вернулись приветствие и точка на Pill, Пуск в Apps, исходная последовательность Disk, Memory, Cpu, Status, Pill, Apps, Ai при первом выборе. Настраиваемые элементы сохраняют перестановку, общие закрепления, ширины Smooth и отдельные стеклянные поверхности. Дополнительные кнопки Morph и расширенные миниатюры сохранены. |
| Настройки | Выбор «Цельная» или «Островки» вызывает Bar::set_unified. Активная последовательность в bar.order, вторая в bar.alternate_order. При первом переходе восстанавливается предустановка, при возврате собственная последовательность. Снято принудительное изменение стиля, края, автоскрытия и списка при активации. |
| Первый кадр | Alpha.6 показывала пустые HWND, затем прятала содержимое перед волной входа, повторно вызывала refresh. Теперь сначала подготовлены стили, поверхности и области ввода. RequestCommitAsync имеет предел ожидания две секунды. Показ без активации, DwmFlush и проверка видимости предшествуют takeover. Проверки готовности, watchdog и штатное восстановление остаются. Отсутствие вспышек и совместимость с драйверами требуют живой проверки. |
| Источник клика | Ранее Home разворачивалась из Pill независимо от места клика. Кнопки панели передают локальный прямоугольник, системные панели и Пуск открываются поверх панели в обоих стилях. Колокол выбирает вкладку уведомлений. Сеть и звук открывают собственные страницы. Раскладка показывает локальное меню с текущим языком, подсказкой Win+Space и ссылкой на параметры Windows. Положение учитывает rcWork, масштаб, отрицательные координаты и верхний край. Уведомления без клика и центральные настройки сохраняют отдельную логику. |
| Движение | Изменены коэффициенты пружин и длительность появления. При отключённых эффектах Windows переходы мгновенные, спокойный стиль без перелёта. Нового постоянного таймера нет. Нагрузка не измерялась. |

На Linux выполнены 158 тестов, включая сохранение двух порядков, размещение у кнопки и ограничения рабочей области при 100%, 125%, 150% и 200%. Windows-код скомпилирован отдельно. Скрипт PowerShell, реальный ввод, открытие окон, восстановление и первый запуск на Windows не проверены.

В одноразовой Windows 11 без запущенного Morph выполнить из распакованного каталога .\source\scripts\verify-safe.ps1 -InteractivePreview -PanelCheck и выбрать «Нет». После ручного переключения каждого режима скрипт проверяет config.toml, перезапускает --safe и запрашивает визуальное подтверждение. Проверить клики на двух мониторах с разными DPI, границы при боковом расположении второго дисплея, новый запуск при наличии закреплений и без них, вход и выход из полноэкранной игры, уменьшение движения. Сравнить видеозапись холодного старта с alpha.6. Отдельно в тестовой системе после согласия проверить активную замену, аварийный возврат и --restore. До успешной проверки выпуск на GitHub закрыт.

## История alpha.6 · проверка жестов и настроек

На присланном снимке alpha.5 второй панели нет. Виден длинный общий фон с крупными пустыми участками. В alpha.6 три отдельных фона Glass высотой 52 с радиусом 20 охватывают реальные элементы, между соседними сегментами до 12 единиц. Центрируется вся композиция. Внешний вид на Windows и исчезновение мерцания не подтверждены. Частный снимок и оба концепта в поставку не включены.

В alpha.5 нажатие заменяло регион окна на весь экран, при отпускании регион перестраивался, после перемещения пересоздавались HWND и цели композиции. Новая реализация оставляет регион при нажатии, использует подписанные координаты сообщения, ClientToScreen, порог Windows по DPI и фиксированную точку захвата. При движении отдельное неактивируемое окно показывает копии отрисованных значков. Потеря захвата отменяет жест. В обычном переносе отдельных плиток на первой странице того же дисплея обновляются позиции существующих визуальных объектов и единожды меняется регион. Группы и смена экрана требуют новой сцены на существующей цели. При перекрытии зоны или нехватке места возможна автоукладка. Мультивыделение объектов из групп и страниц переполнения при переносе на свободное место собирается в сетку. На другом DPI копия при перемещении сохраняет исходный размер до отпускания. Системный курсор код жестов не перемещает.

### Статический аудит страниц настроек

Обычная цепочка проходит через views/settings.rs, Act::Set, App::set, отложенное сохранение через 400 мс или выход, Config::load и repair. Новый тест меняет все логические поля конфигурации, сохраняет с закреплениями, языком, масштабом и интервалом, читает с диска и сравнивает структуру. Он не проверяет UI, системные действия и приоритеты запуска. Для всех строк нужна проверка изменения в интерфейсе и повторного запуска Windows.

| Страница | Путь и ограничения |
|---|---|
| Общие | Язык, имя, размер, формат часов и календарь через look, state и i18n. Новые строки Morph частично только по-русски. Модули через take_over, take_keys, open, desktop_refresh. Автозапуск отдельным действием установщика. Для замены нужны разрешение и watchdog. Режим просмотра не управляет системными клавишами. |
| Вид | Тема, оттенок, фон, шрифт, масштаб анимаций, бегущие строки и цвет альбома через restyle, motion и поверхности. У плиток собственная плотность стекла, просмотр принудительно затемнён. |
| Панель | Край, экраны, видимость, резерв места и всплывающие панели через overlay, layout и app. Исправлен игнор bar.order в едином режиме. Порядок внутри левого сегмента берётся из настроек. Перетаскивание виджетов для изменения порядка доступно в раздельном режиме. Размер, увеличение, подписи, средняя кнопка, скрытие, pins, start_pins и tray_pins через bar, input, acts, windows и поиск. Пустой трей и недоступные значки не занимают место. |
| Домашняя | Календарь, фокус, задачи, медиа, буфер и вкладки через home. Колокол открывает Tab::Notes и скрывается при отключении вкладки. Счётчик зависит от доступа Windows. |
| Пуск и поиск | Движок, файлы, все приложения и недавние файлы через search и start. Журнал приложений отдельно, после подтверждения запуска. Скрыт пустой ряд при отсутствии приложений из журнала. Раскладка через Tick::Layout и HKL. Нажатие индикатора открывает параметры ввода Windows. |
| Уведомления | Длительность, коды, баннеры, исключения, агенты, снимки через alerts, notify, clips и pill. Изменение посторонней настройки больше не сбрасывает снимок при выключенном буфере. Текстовый toast без вложения остаётся текстовым. |
| Клавиши | Win, Alt+Tab, громкость, Win+V через take_keys и keys. Win+A и Win+Ctrl+V учитывают отключение быстрых настроек. Список сокращений отфильтрован по модулям. |
| Лимиты ИИ | Источники, аккаунты, режим чисел, кольца, пороги и предупреждения через usage, limits и widgets. Зависит от доступных локальных данных или указанных источников. Внешние аккаунты не подключались. |
| Погода и аккаунты | Город, единицы, календари и имя GitHub через feeds и jobs. Если есть данные, погода доступна теперь и в едином режиме. Сетевые функции не испытывались. |
| Приватность | Буфер через feeds.clipboard и clips. Исправлено ошибочное указание проверки обновлений через GitHub. Обновления недоступны. |
| О программе | Версия, GPL, выход. Возврат Explorer и watchdog требуют Windows. |

В тестовой VM запустить из распакованного каталога Morph скрипт .\source\scripts\verify-safe.ps1 -InteractivePreview -DragCheck и выбрать «Нет». Он использует обычный morph.exe с временным профилем, двумя пробными PNG и без привязки. Щёлкнуть первый, с Ctrl второй, потянуть за край второго вправо на свободное место, затем Enter в PowerShell. Скрипт проверяет HWND, разницу координат и ссылки. Отдельно проверить отсутствие вспышек, одиночное выделение, двойной запуск, отмену Esc, отрицательные координаты, масштаб 100/125/150%, перенос между двумя экранами и перезапуск. В активном режиме повторить с работающей защитой и проверить восстановление. Скрипт и UI в Linux не запускались.

## История проверки alpha.5

По частному снимку alpha.4 видны две панели, два набора ярлыков, белое меню и старый порядок модулей. По одному кадру нельзя установить, было ли ранее дано согласие на замену. Код alpha.4 разрешал запуск полноэкранного слоя в режиме просмотра и мигрировал только один точный набор модулей. В alpha.5 эти случаи обработаны отдельно.

- Обычный запуск без live-v4.flag запрашивает выбор. Активный режим включает видимую панель снизу на всех дисплеях и запрашивает замену значков. Проверяются watchdog и показ слоя, затем проверяется фактическая видимость окон Explorer. После четырёх неуспешных проверок панели происходит откат к просмотру. Старое состояние панели и исходно скрытые окна запоминаются. Поиск SysListView32 учитывает вложенные WorkerW. Если скрытие значков подтвердить не удалось, полноэкранный слой закрывается.
- Просмотр ограничен отдельной областью. Панель поднята на 58 логических единиц, её зона клика не тянется к краю экрана. Установщик после согласия запускает обычную точку входа. При сохранённом согласии alpha.4 выбор может не появиться. Для чистого испытания нужен новый тестовый профиль.
- Нижняя панель имеет общий слой Glass с закруглением 21 и высотой 54. Слева Пуск, поиск, показатели ЦП и ОЗУ с графиками, по центру приложения, справа закреплённый трей, РУС/ENG, сеть, звук, часы и уведомления. При нехватке места дополнительные показатели сворачиваются. Порядок пользовательской панели сохраняется под отключаемым режимом «Единая панель Morph». В рабочем столе заменены системные всплывающие меню на собственную отрисовку Windows Composition с клавиатурой и прокруткой. Системными остались подтверждения установки, режима и удаления.
- Пресет «Компактно» включает сетку, масштаб 80% и зазор 2. Компактные группы имеют до трёх колонок и двух рядов на страницу. Контейнеры учитывают число видимых объектов. Сохранены позиции Morph. Позиции Explorer не импортируются. Тест геометрии использует 96 ссылок на четырёх размерах экрана. Визуальное соответствие обоим концептам не подтверждено на Windows.
- В тестовой Windows запустить scripts/verify-safe.ps1, затем scripts/verify-safe.ps1 -InteractivePreview. Во втором запуске выбрать «Нет» в окне обычного запуска. После проверки просмотра отдельно запустить morph.exe в VM и выбрать «Да». Проверить одну панель и один набор ярлыков, Ctrl, переключение профиля во время воспроизведения, выход из игры, повторное включение, остановку watchdog, завершение основного процесса и возврат после удаления. Проверить также исходно скрытые значки и автоскрытие панели. Новый тест геометрии панели для Windows только скомпилирован. Реальные уведомления, графика, профили, установка и восстановление не запускались.

## Реализовано в исходниках

- Сохранены модули полной оболочки Smooth, включая DirectComposition, пружины, оконные миниатюры, системные значки, панель и закрепление, Пуск, трей, быстрые настройки, уведомления, переключатель окон и настройки. Изменены название, графика, пути данных и установки, класс окна и межпроцессные имена. Русский язык выбран по умолчанию. Новые строки рабочего стола пока только на русском.
- Индикатор языка в статусе и поиске опрашивает HKL активного потока каждые 300 мс. Клавиатурный перехват для индикатора не используется. Опциональный журнал launches.json хранит до шести идентификаторов каталога после успешного ShellExecute из обычной выдачи приложений. Идентификатор может содержать путь. В журнал не передаются запросы, произвольный ввод и результаты веб-поиска. Повышенные запуски и прямые клики на ярлыки не учитываются. Отключение или очистка инвалидирует ожидающие ответы.
- Отдельное окно на рабочую область монитора, Windows Composition, Direct2D, GlassStyle, HostBackdropBrush, тема, пружины smooth-motion. Фон сохраняется. Слой принимает ввод в пределах плиток, групп и плашек. При редактировании доступна вся рабочая область. Системные значки в текущем импорте — «Этот ПК» и «Корзина». Другие виртуальные объекты пространства имён Windows не перечисляются. Контекстное меню Morph содержит базовые операции, расширения контекстного меню Explorer не подключены.
- Позиции в логических пикселях, необязательная привязка, перенос по Ctrl-выделению, отдельные страницы при переполнении. Общие настройки масштаба карточек и плиток, интервала и плотности стекла. При обновлении существующей базы один раз разворачиваются группы с точным названием «Приложения», включая одноимённые пользовательские. Сохраните копию desktop.json перед тестом. Содержимое файлов не меняется.
- Оба согласованных концепта просмотрены. Ориентиры рабочего профиля — отдельные плитки со светлым контуром и подписью снизу, группы, компактный выбор профиля. Для игрового — панель снизу, плавающее уведомление с изображением и тремя областями управления на панели. Настройки порядка сохраняются, кроме типового старого порядка. В единой панели поиск и Пуск остаются слева при активности динамической плашки. Карточки фокуса и медиаплеера доступны по выбору. Галерея обложек и отдельные игровые часы с GPU не реализованы. Сравнение выполнено по коду и геометрии, фактических кадров Windows нет.
- При первой инициализации пустой раскладки четыре режима получают ссылки на реальные объекты Desktop и PublicDesktop. Наполнение совпадает, зоны расположены в разном порядке. Набор ссылок затем редактируется отдельно. Имеющиеся непустые профили сохранены. Редактор поддерживает перенос между сетками и дисплеями, обмен зон, вставку в заданное место и постраничную навигацию. Данные хранятся в desktop.json по имени дисплея и координатам в логических пикселях. Если Windows переименует монитор, может понадобиться переназначение. Импорт выполняется по запросу или при первом создании, постоянной синхронизации каталога нет.
- В v0.6.0 feeds.clipboard по умолчанию был включён. В alpha.2 он выключен для приватности, при этом Ev::Clipboard и App::copied блокировали путь показа снимка. В alpha.3 при выключенной истории только для распознанных программ захвата или системного помощника после команды захвата читаются PNG/DIB. Учитываются запреты мониторинга. Уменьшенное изображение живёт в памяти уведомления. При включённой истории сохранён исходный механизм Smooth с перетаскиванием снимка.
- Для сохранённых картинок рассматриваются явные inline/hero-вложения Windows Toast. В фоне WIC читает локальные файлы до 32 МиБ, проверяются имя диска, атрибуты и ID уведомления. URL, сетевые пути, недоступные файлы и облачные заполнители пропускаются. Содержимое чужих текстовых сообщений не интерпретируется как путь. При отсутствии доступа к XML или отсутствии вложения текстовый вариант остаётся. Для проверки вывода в --render pill-toast добавлен image= с абсолютным путём.
- В «Общие» переключаются панель, Пуск, быстрые настройки, группы и карточки. Базовые параметры уведомлений, горячих клавиш, трея и внешнего вида остались в соответствующих разделах. Некоторые переключатели отключают точки входа в панель, фоновые службы общей оболочки остаются загруженными.
- При обычном запуске без согласия запрашивается выбор режима. В alpha.3 процесс при запуске без параметров навсегда оставался trial, хотя переключатель менял конфигурацию. В alpha.4 при включении в обычном процессе проверяются отрисовка, видимость, отсутствие другого Smooth и сигнал защитного процесса, затем применяется замена. --safe и --try сохраняют запрет. live-v4.flag отмечает согласие для последующих запусков. Контроль существования события watchdog каждые 300 мс при активной оболочке. Сбой главного процесса отслеживается отдельно, зависание без завершения не детектируется. Полный запуск требует подтверждения готовности процесса-наблюдателя и начальной отрисовки перед передачей панели. Восстановление панели использует исходный механизм Smooth. Для системных значков отдельный маркер desktop-visible.flag и восстановление при выходе, аварии, отключении и удалении. Код перезапуска Explorer удалён. Winlogon Shell и системные файлы не подменяются. Между двумя оболочками проверяется наличие окна SmoothShellHost, гарантий совместной работы нет.
- Установка и удаление встроены в morph.exe. Стандартный HKCU Run по выбору пользователя, без искусственной задержки. Task Scheduler не включён. При MORPH_TIMING=1 в startup.txt выводится длительность инициализации до takeover. Время от входа до первого показанного кадра пока не измерено. Проверки обновлений Smooth отключены. Новые сетевые сервисы, токены, Frame Rust и OpenCode не подключены. Часть исходных сетевых функций Smooth доступна по настройкам, например поиск в интернете. Автозапуск не активировался.

## Сопоставление с Smooth v0.6.0

Сверены перечисления What, Quick, Menu, Page из crates/shell/src/state.rs, Island из crates/core/src/config.rs, маршруты views/mod.rs, экраны views и изменения относительно тега. Статус таблицы относится к исходникам. Все строки требуют проверки на настоящей Windows.

| Экран или модуль | Реализация в Morph | Критерий приёмки |
|---|---|---|
| Island Apps, Windows, Carried | bar, widgets, overlay, thumbs, play | Закрепить, перетащить, увидеть живую миниатюру, активировать и закрыть окно |
| Pill, Status, Tray, ShowDesktop | bar, tray, layout, часы, язык, уведомления, управление звуком и сетью | Проверить Пуск, пиктограммы, вторичный клик, индикатор, Win+D |
| Start, Search | start, search, приложения, файлы, веб, недавние ссылки и отдельная история Morph | Проверить запуск, очистку и запрет истории |
| Home | home, календарь, задачи, заметки, уведомления, фокус, мультимедиа | Создать задачу, поставить таймер, сменить трек |
| Code, Clips, Shot | clips, clipboard, stash, распознавание кодов, снимки с историей и без неё | Получить и перетащить снимок при включённой истории, исключить запись при выключенной |
| Уведомления | notify, toast, app, bar | Реальные PNG/DIB и локальные inline/hero, текстовый вариант без данных |
| Switcher | switcher, wins, DWM, Alt+Tab | Переключить и закрыть выбранное окно |
| Quick Main, Tray, Wifi, Bluetooth, Sound, Power | quick, audio, net, power, tray | Реальные устройства, питание и восстановление трея |
| Widget Cpu, Memory, Disk, Network | widgets, stats | Значения и процессы меняются под нагрузкой |
| Widget Ai, Github, ScreenTime, Wallpaper, Weather | widgets, feeds, usage, screen, wallpaper | Проверить доступность по настройке, не включать внешние сервисы без согласия |
| Menu App, StartApp, Uninstall, File, Bar, Power, Language, Stash, Tray, Tip | menu, input, acts, uia | Проверить контекстные действия, подтверждения и подсказки |
| Welcome и Settings General, Look, Bar, Home | welcome, settings, config | Переключение модулей, тема, анимации, масштаб, порядок, автозапуск |
| Settings Search, Alerts, Keys, Ai, Feeds, Privacy, About | settings, config | Доступность всех семи страниц, изменение и сохранение |
| Update | экран исходного проекта сохранён, автоматическая загрузка Smooth отключена | Исключить замену Morph бинарником Smooth. Собственный канал отложен |
| Установка, восстановление | install, guard, taskbar, desktop | Установка в профиль пользователя, выход, отказ watchdog, удаление, восстановление без завершения Explorer |
| Desktop Morph | desktop в core и shell | Два дисплея, переключение четырёх профилей и копии, Ctrl, перемещение, сохранность файлов |

## Сборка

В Windows 11 x64 нужны Visual Studio Build Tools с C++, SDK Windows 11 и Rust 1.90.0 MSVC. Из каталога source с Cargo.toml выполните в PowerShell

    rustup toolchain install 1.90.0-x86_64-pc-windows-msvc
    cargo +1.90.0-x86_64-pc-windows-msvc test --workspace --locked
    cargo +1.90.0-x86_64-pc-windows-msvc build --locked --release -p smooth-shell
    .\target\release\morph.exe --safe

Рабочая копия восстановлена из проверенного архива alpha.6 (SHA-256 207da926b3530afaaa764d295d2876f6ecfc97edea97d39993411ae6cb1f180b) поверх того же тега, поскольку облачная папка оказалась пустой. Текущий бинарник собран в облачном Linux с Rust 1.90.0, GCC MinGW-w64 14-posix, binutils 2.44 и заголовками MinGW-w64 12.0.0. Для кросс-сборки нужны целевая стандартная библиотека Rust и x86_64-w64-mingw32-gcc, windres и ar в PATH.

    CARGO_PROFILE_FAST_STRIP=symbols cargo build --locked --profile fast --target x86_64-pc-windows-gnu

## Проверки и точный блокер

В Linux прошли 149 тестов smooth-core, 7 тестов smooth-motion, 2 теста morph.rs, включая тесты локальных путей изображений, сетки, обмена зонами и переноса ссылок. Выполнены cargo fmt --all --check, кросс-сборка основного EXE и компиляция тестового EXE smooth-shell через cargo test --no-run для x86_64-pc-windows-gnu. Проверены PE x64, строка версии и контрольные суммы. Тестовый EXE Windows не исполнялся.

В source/scripts/verify-safe.ps1 подготовлены проверки через morph.exe --render pill-toast с локальным PNG и без него, сравнение пикселей, запуск --safe с отдельной тестовой папкой и подсчёт окон MorphWorkspaceV3 по мониторам. Скрипт не запускался. Он не проверяет живую доставку уведомлений. Отдельно проверить Win+Shift+S с выключенной историей, отсутствие записи в stash, захват с включённой историей и сохранение изображения в приложениях с разным содержимым уведомления.

Доступен только облачный Linux. Нет Windows 11, работающего Explorer, реальных дисплеев и Frame Rust. Приложение, встроенный установщик, восстановление и автозапуск не запускались. Блокер приёмки — нужен тестовый сеанс Windows 11 x64. Следующий шаг — запустить приложенный morph.exe --safe на чистой тестовой машине. Не включать замену оболочки до проверки пробного режима.

1. Проверить панель, установленные Win32 и Store-приложения, закрепление, фокус, закрытие, реальные иконки и DWM-миниатюры. Проверить РУС/ENG при Win+Space и смене окна, журнал при запуске и очистке, отсутствие тестового запроса в файле.
2. На двух дисплеях с 100% и 150% создать режим и группы. Добавить каталог, файл и .lnk. Проверить явное открытие, сохранение при перезапуске, переподключение мониторов, сон и сочетание с Frame Rust. Проверить видимость и порядок окон после Win+D, отсутствие перекрытия других приложений и зависаний при чтении ярлыков.
3. В отдельной VM со снимком проверить --shell, Alt+Tab, клавишу Windows, быстрые настройки, уведомления, трей и переключатели. Проверить, что до готовности интерфейса панель не исчезает. Отключить панель и группы, проверить исходную видимость. Повторить после обычного выхода, завершения только основного процесса Morph, --restore и перезагрузки с ранее скрытыми системными значками.
4. Проверить --install, включение и снятие автозапуска, вход пользователя, --uninstall с обоими вариантами сохранения данных. Убедиться, что файлы Smooth и настройки Explorer не менялись. Замерить холодный запуск, CPU и память в простое и при работе, медиану и p95 на серии входов.

До публичной версии нужны завершение этой матрицы, устранение найденных дефектов, проверка зависимостей и лицензий, фиксация версии SDK и проверка воспроизводимости MSVC. Windows CI подготовлен в .github/workflows/ci.yml, не запускался. Публикация отключена. План релиза включает исходный архив, установщик, SHA-256, проверяемые обновления по подписанному манифесту только с согласием пользователя и откатом к предыдущей версии.


## Процесс выпуска

Версия пакета smooth-shell следует SemVer. Обновлять crates/shell/Cargo.toml, Cargo.lock, CHANGELOG и документацию вместе. Библиотеки основы сохраняют свою версию. Закреплены версия Rust и зависимости. В последней GNU-сборке использованы --remap-path-prefix для корня окружения и -C link-arg=-Wl,--no-insert-timestamp. Windows CI использует MSVC с /Brepro. Побайтовая воспроизводимость самого EXE не доказана. Для её проверки нужны две чистые сборки с одним SDK и компоновщиком.

Исходный ZIP формируется по списку разрешённых файлов scripts/package.py. Публиковать только проверенное дерево исходного ZIP, без старой истории, рекламных материалов, тестовых данных профилей и графики upstream. В архиве приложения исходники вместе с лицензиями лежат в source. Проверка типовых ключей и путей автоматизирована. Пути в removal.rs и адрес example.com в search.rs — синтетические примеры тестов. Нужны повторное независимое ревью прав и проверка секретов перед публикацией.

В чистом Git checkout запустить python scripts/package.py target/release/morph.exe с Python 3.11+. Проверить out, соответствие хешей, распаковку и запуск. Сначала выполнить проверки Windows из этого документа. Затем с разрешения владельца подключить репозиторий GitHub, защитить environment release-review, создать тег v с номером версии и вручную вызвать draft.yml на этом теге. Workflow проверяет версию, собирает и тестирует, готовит только черновик с двумя ZIP и SHA-256. Для публичной версии нужен отдельный просмотр черновика и решение владельца. Доступ к аккаунту для выпуска не проверялся. Автопубликации нет.
