# Contributing / Участие

Use Issues for reproducible bugs and small feature proposals. For setup help and design questions use Discussions. Maintainers can enable it via Settings → General → Features → Discussions, then create Q&A, Ideas and Announcements. Publish moderation and privacy rules before inviting reports.

Ветку создайте от main. Один pull request решает одну задачу. Приложите тесты, версию Windows, DPI, результат проверки возврата панели и описание рисков. Для UI используйте вымышленные данные. Сохраните авторство, дату изменения и GPL-3.0-only. Не коммитьте сборки, конфиги, личные снимки или сторонние обложки. Уязвимости отправляйте приватно по SECURITY.md.

Use Rust 1.90.0, x64 MSVC and Windows SDK. Run cargo fmt --all --check, cargo test --workspace --locked and cargo build --release --locked -p smooth-shell. Review PROJECT_STATE.md on a disposable test machine. Follow PUBLISH.md for release review.
