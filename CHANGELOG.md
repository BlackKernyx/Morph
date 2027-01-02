## Morph 0.3.0 · 2 января 2027

- В Studio разделены состав пространства и общая библиотека ярлыков. Свободные плитки учитывают размер и форму при размещении и перетаскивании. Переключение пространств поддерживает настраиваемые сочетания клавиш.
- Галерея показывает календарь текущего месяца и прогресс полного сеанса таймера. В Live Canvas можно создавать шаблоны с отдельными слоями изображений, текста, фигур и данных.
- Меню рабочего стола и мини-галерея открываются поверх обычных окон. При активном столе Morph команда «Показать рабочий стол» оставляет виджеты, ярлыки, капсулу и панель на экране. Уведомления раскрываются без запуска отправителя.
- В «Темах» добавлены личная копия и восстановление всех пространств с девятью разделами настроек, без AI и лент. Личная копия содержит пути. Обезличенная схема создаёт новое пространство только с геометрией и типами элементов, без локальных ссылок, изображений и текста. Оба импорта сначала меняют черновик. Экспорт стиля с фоном остаётся отдельной операцией.
- До смены версии в Sandbox проверены установка, обновление с 0.2 RC2, принудительный откат и удаление с сохранением профиля. Утверждённая сборка прошла 380 тестов в Sandbox, 3 пропущены. Проверены обновлённые темы, сохранение, все четыре режима панели и рабочего стола, перемещение виджета и общий режим без наложения ярлыков. Физические мониторы и смешанный DPI пока не проверены.

### История предварительных сборок

## Morph 0.3.0-alpha.14.1 · 31 декабря 2026

Код 434e96e09f896402a92292eb185b43e97d11592c, ветка develop/0.3. Проверять только в Windows Sandbox. Изменения относительно fe43726 основаны на результатах проверки alpha.14.

1. Область уведомлений отделена от постоянного блока панели. До исправления ширина островков менялась с 1155 до 877 пикселей при появлении сообщения. Добавлена проверка координат всех остальных элементов для двух последовательных событий на трёх ширинах в каждом стиле.
2. Кнопка добавления карточки с нуля явно предлагает включить виджеты, если они выключены. Сохранение шаблона само по себе модуль не включает.
3. Инспектор плиток рассчитывает размеры с учётом ещё не сохранённой сетки. В первой проверке он показывал 84 × 202 для будущей карточки 100 × 234.

На fe43726 в изолированном госте подтверждены запуск Portable, настройка двух панелей и смена стиля, сохранение HEX и ползунков, собственный шаблон Pulse из четырёх слоёв, перенос и повторное открытие с зазором в 1 пиксель, групповое перемещение трёх демоярлыков, формы и масштабирование обложек, экспорт темы с фоном, штатный выход и аварийный возврат Windows. Все четыре хэша исходных ссылок совпали. Время внутри первого запуска до панели 250 мс, после перезапуска 164 мс. Это измерения в госте, без входа в Windows. Сеть и виртуальный GPU отключены.

Следующий шаг — независимая проверка этой ревизии, включая перенос темы между гостями, отсутствие сдвига панели и поведение при отказе от виджетов. Отдельный QA в комплекте уточняет результаты после сборки. Физические экраны, смешанный DPI, GPU, сетевое обновление, поздний Explorer и длительную нагрузку проверить до выпуска. Проект остаётся локальной альфой.

## Morph 0.3.0-alpha.14 · 31 декабря 2026

Ветка develop/0.3. Код fe437268feeb5cabe55d50d0c6c3f39dd2c33d5b от a73a688. Неподписанная сборка для Windows Sandbox. Публичной остаётся 0.2.0-rc.2.

- Настройки → Дизайнер панели. Раздельное оформление цельной панели и островков в каждом пространстве. Ползунки и пошаговые кнопки меняют радиус, шаг приложений, промежутки, поля центра, прозрачность и оттенок. Настраиваются контур, разделители, тень, сегменты и отметки приложений. Один жест отменяется за один шаг. В превью показана геометрия, за состав отвечает раздел панели. Сброс возвращает штатные параметры активного стиля.
- Ярлыки → Размер и обложка. Формы от прямоугольника до капсулы, размещение целиком либо заполнение с девятью привязками кадра, размеры до 6 × 4 с адаптацией к монитору. Сетка группы ограничивает фактический размер. В инспекторе групп можно изменить число столбцов. Права на обложки остаются у авторов.
- Темы → Только стиль / Экспорт с фоном. JSON v2 содержит оформление обеих панелей и по явному выбору уменьшенный фон группы. Изображение видно получателю. В файл не попадают путь, метаданные, ярлыки и команды. Прежние темы v1 читаются. Импортированные пиксели записываются в папку Morph при сохранении. Отмена не меняет конфигурацию. Используйте новое имя файла.

Облачные тесты ядра прошли 189/189, после доработки плиток также повторно пройден целевой тест размеров, перестановки и загрузки. Проверки интерфейса этой сборки идут отдельным протоколом QA. Для стабильной версии нужны повторные проверки панели, уведомлений, восстановления, установщика и обновления, позднего Explorer, физических дисплеев, DPI и ресурсов. Следующий этап после приёмки 0.3 объединяет функции 0.4 и прежней 0.5, Hub остаётся финальным этапом.

## Morph 0.3.0-alpha.13 · 31 декабря 2026

Windows x64, код 6fe15915c0a939a00db46b14ccbe5a0d088a062b, develop/0.3 от 20b2eb9. Локальная альфа для отдельной Windows Sandbox. Нижняя панель сохраняет прежний дизайн.

5c9f48a меняет порядок окон, отпускание мыши при вызове меню Windows и проверку границ карточек. bf219a5 встраивает исходные разделы настроек в окно Studio, разделяет назначение и оформление ярлыков. 18a1b59 добавляет сетку галереи, перетаскивание на рабочий стол, выбор значков из набора или файла и фон групп. Локальные ссылки на изображения не экспортируются. bf6378a исправляет аварийное завершение меню при отрисовке дополнительных команд таймера и быстрых настроек, найденное в Sandbox. 6fe1591 передаёт активацию потоку рабочего стола перед WM_CONTEXTMENU и усиливает контраст в редакторе. Настройки при выключенном столе доступны старым способом.

Неподписанная сборка. Тестировать только в одноразовой Windows Sandbox.

## Morph 0.3.0-alpha.12 · 30 декабря 2026

Код Windows x64 в ревизии 786a0fa4de49a1912f675c07718b7cb38b6260be, от 1b5406a. Исправлена запись временного сбоя скрытия Windows в постоянные настройки. Поздний запуск Explorer ждём без расходования попыток. Запрос сохранения исходной панели повторяется после её появления. Запуск защиты перекрывается по времени с подготовкой интерфейса. Завершение регистрации защиты обязательно до замены. Перечисление окон и чтение истории отложены до первого кадра.

В Studio доступны массовая видимость ярлыков в пространствах, общие модули, перестановка быстрых действий, фильтры виджетов и сохранение локальных именованных тем. Сокращена капсула. Обновлены проверки переноса пользовательской установки. Нижняя панель сохраняет прежний вид.

Проверка в облаке прошла для 184 тестов ядра, ещё одного теста темы, четырёх тестов путей и трёх тестов капсулы. Следующий шаг в Windows Sandbox — вход с обоими вариантами панели, перенос A → B с отказом запуска, контроль регистрации и ярлыков, состояние после рестарта и восстановление оболочки. Проверку обновления по сети, реального входа, двух мониторов и смешанного DPI ещё предстоит выполнить. Не выпускать как стабильную версию.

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

## 0.3.0-alpha.5 · 2026-12-29 · private test build

Studio now uses a more transparent backdrop, keyboard focus and short transitions. Desktop and Start apps are separate catalog tabs. Group tiles use per-space spans with a corner handle, keyboard steps and local covers. The built-in System and Media templates use Windows measurements and media transport controls. A narrow data-only Frame format adapter is experimental. The default lower taskbar design is unchanged. Unsigned. Test only in a disposable Windows Sandbox.

## 0.3.0-alpha.4 · 2026-12-29 · local test build

Compact active workspace pill, anchored workspace picker, widget contrast, telemetry tracks, Studio labels and icon loading. The lower bar artwork and defaults are unchanged. Native five-step setup and separate first-run tour. All four opt-in combinations round-trip through TOML. Updating uses the registered path and scope. The all-users path is fixed to Program Files and requires Windows elevation. Per-user configuration remains separate. No automatic rollback. Review the external QA report for actual Sandbox coverage. Unsigned and unpublished.

## 0.3.0-alpha.3 · 2026-12-29 · local test only

Native workspace switcher and Studio with shared catalog, draft edits across spaces, widget templates and style-only JSON. Stable status keys, arrow and drag controls in settings. Update progress, hide, explicit install after verification. No visual redesign of the lower taskbar. Unsigned. Test only in disposable Windows Sandbox. Manual rollback via previous saved installer. Automatic rollback, hardware DPI, GPU, mixed monitors and public network update are unverified. See ROADMAP.md.

## 0.3.0-alpha.2 · unpublished

Detached toast transitions from launcher motion. Added work-area bounds and light mode support, updated Studio control contrast.

## 0.3.0-alpha.1 · 2026-12-29 · unpublished

- Added a profile selection draft, searchable catalog, theme controls and optional Control Center.
- Reworked taskbar drag targeting, desktop group movement and single-display composition.
- Deferred feeds, added startup diagnostics, preview-first welcome, checked staging and installer progress.
- Windows acceptance pending. See PROJECT_STATE.md.

## 0.2.0-rc.2 · 2026-12-29

Часы получили контрастное поле. Длинные имена ярлыков переносятся на вторую строку в группе и на рабочем столе.

2026-12-28 · 0.2.0-rc.1 · Optional update checks, independent preview channel, verified manual setup and standalone distribution.

## 0.2.0-rc.1 · 2026-12-28

Profile catalog, widget templates, glass group drag, native foreground setup and launch prompts. Pending interactive Windows validation.

# Morph 0.1.0-rc.1 · Windows 11 x64 · Pre-release

Независимый форк Smooth v0.6.0 под GPL-3.0-only. Неподписанный кандидат для испытаний в отдельной Windows. Сохраните копию данных Morph перед обновлением в тестовой системе.

- Выбор значка Пуска и формата памяти. У цельной панели и островков свои порядки модулей, кнопок и закреплений.
- Виджеты времени, даты, ЦП, памяти и нагрузки самого занятого движка GPU при наличии счётчиков PDH. Группы с настраиваемыми плитками и локальными обложками.
- Перенос группы внутри страницы использует текущие слои композиции. Сохранение по отпусканию. Нужна проверка плавности на реальных мониторах.
- В архиве win64 находятся portable morph.exe, Morph-Setup.exe и исходники. Перед установкой изучите README.md и PROJECT_STATE.md.

Independent GPL-3.0-only fork of Smooth v0.6.0. Unsigned test build. Adds per-style layout controls, desktop widgets, custom tile sizes and in-place group repositioning. For isolated Windows testing only. See README.en.md for startup and recovery. Shell replacement, installer lifecycle and multi-monitor behavior need manual acceptance.

# Morph

## 0.1.0-alpha.7 · Windows verification pending

- One continuous glass rail with inner capsules and separators, plus independently arranged Smooth islands.
- Restore the upstream greeting, Start icon in Apps and per-style widget preferences.
- Stage the first Composition frame before showing the taskbar and requesting replacement.
- Anchor notifications, search, clock, keyboard, network and volume to actual controls and constrain popups to the monitor work area.
- Adjust spring feedback and popover timing. Add geometry, persistence and interactive restart checks.

## 0.1.0-alpha.6 · Windows verification pending

- Persistent desktop windows, DPI-aware drag threshold and multi-tile positioning.
- Three content-sized dock segments, saved widget visibility and notification navigation.
- Settings persistence test and an interactive drag probe for a disposable Windows session.

## 0.1.0-alpha.5 · Windows verification pending

- Explicit normal startup choice, bounded preview and automatic visibility checks.
- A continuous glass dock with left-hand search, CPU/RAM charts, centred tasks and status controls.
- Glass profile and desktop menus, compact layout preset, adaptive group bounds and smaller scale options.
- Additional desktop recovery checks and a manual normal-start preview test.

## 0.1.0-alpha.4 · Windows verification pending

- Native glass desktop tiles, free positioning, grid snapping, multi-selection and profile navigation.
- Changed default dock layout and image notification placement.
- Separate normal and locked preview startup. Added live replacement checks and watchdog monitoring.
- Visual per-user setup, packaging and release checks.

## 0.1.0-alpha.3

- Per-monitor desktop groups, profile editing, media and focus controls.
- Temporary screenshot previews and local notification attachment loading.

## 0.1.0-alpha.2

- Full shell based on Smooth v0.6.0, independent branding, language indicator, optional app launch history and module switches.

[Upstream release history](https://github.com/fursonek/smooth/releases/tag/v0.6.0)
