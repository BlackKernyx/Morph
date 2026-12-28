# Security and privacy

**Только для изолированной Windows 11 в виртуальной машине или Sandbox.** `--safe` блокирует включение замены, но может сохранять настройки. В коде есть пути восстановления штатной панели и значков Windows. Это не режим только для чтения. Не запускайте RC1 для просмотра на основном ПК. Для проверки интерфейса в гостевой системе без запуска оболочки используйте `morph.exe --render settings-bar demo.png ru synthetic` в новой пустой папке.

**Use only in an isolated Windows 11 guest or Sandbox.** `--safe` locks replacement off but can save preferences. Windows taskbar and icon recovery paths exist in the shell. Preview is not read-only. Do not try RC1 on your main PC. For a synthetic settings image inside the guest run `morph.exe --render settings-bar demo.png en synthetic` in an empty test folder.

Only the latest candidate is under review. No supported stable release yet.
Enable GitHub private vulnerability reporting under Settings → Code security before making the repository public. Use Security → Report a vulnerability. If unavailable, ask for a private channel without disclosing the issue. Include version, OS build, impact and minimal reproduction with invented paths. Never attach live configs, logs, account data, notification contents or desktop captures.

Test unsigned builds in a disposable Windows 11 session. Check both ZIP hashes against a trusted copy. Checksums alone do not establish publisher identity. Never bypass endpoint protection. Keep Explorer running. In a replacement test, run morph.exe --restore from Task Manager if needed. Verify the original shell returns before removing Morph. Preview still reads local state and can save preferences. External features inherited from Smooth require separate review before enabling them with real accounts.
