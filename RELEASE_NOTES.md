# Morph 0.1.0-rc.1 · Windows 11 x64 · Pre-release

**Только для изолированной Windows 11 в виртуальной машине или Sandbox.** `--safe` блокирует включение замены, но может сохранять настройки. В коде есть пути восстановления штатной панели и значков Windows. Это не режим только для чтения. Не запускайте RC1 для просмотра на основном ПК. Для проверки интерфейса в гостевой системе без запуска оболочки используйте `morph.exe --render settings-bar demo.png ru synthetic` в новой пустой папке.

**Use only in an isolated Windows 11 guest or Sandbox.** `--safe` locks replacement off but can save preferences. Windows taskbar and icon recovery paths exist in the shell. Preview is not read-only. Do not try RC1 on your main PC. For a synthetic settings image inside the guest run `morph.exe --render settings-bar demo.png en synthetic` in an empty test folder.

## Известная проблема и планы на 0.2

При перетаскивании группы или виджета за указателем иногда следует только текст. Подложка перемещается после отпускания. В RC1 это не исправлено. В 0.2 планируется перемещать карточку целиком с сохранением точки захвата. Также в планах верхнее меню создания и редактирования режимов, общий каталог ярлыков со скрытием и возвратом без удаления файлов, выбор существующих приложений и ярлыков для профиля или группы и индивидуальное оформление групп.

## Known issue and 0.2 roadmap

During a group or widget drag, only the text may follow the pointer until release. Moving the whole card is planned for 0.2 alongside a top profile editor, a shared shortcut catalog with reversible hiding, an existing app and shortcut picker for profiles and groups, and per-group styling. These changes are pending.

Независимый форк Smooth v0.6.0 под GPL-3.0-only. Неподписанный кандидат для испытаний в отдельной Windows. Сохраните копию данных Morph перед обновлением в тестовой системе.

- Выбор значка Пуска и формата памяти. У цельной панели и островков свои порядки модулей, кнопок и закреплений.
- Виджеты времени, даты, ЦП, памяти и нагрузки самого занятого движка GPU при наличии счётчиков PDH. Группы с настраиваемыми плитками и локальными обложками.
- Перенос группы внутри страницы использует текущие слои композиции. Сохранение по отпусканию. Нужна проверка плавности на реальных мониторах.
- В архиве win64 находятся portable morph.exe, Morph-Setup.exe и исходники. Перед установкой изучите README.md и PROJECT_STATE.md.

Independent GPL-3.0-only fork of Smooth v0.6.0. Unsigned test build. Adds per-style layout controls, desktop widgets, custom tile sizes and in-place group repositioning. For isolated Windows testing only. See README.en.md for startup and recovery. Shell replacement, installer lifecycle and multi-monitor behavior need manual acceptance.
