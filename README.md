# Ідея (`Idea`)

Спокійний локальний простір для соло-творців: від першої іскри у вільному просторі — через Аспекти, живий діалог, Аналоги, Контур і Дилеми — до втілених витків і релізу, без корпоративного тиску.

## Архітектура

Проєкт побудовано як чистий Rust Workspace (Edition 2024):

- `crates/pm_core` — незалежне доменне ядро (SQLite з FTS5, неруйнівні міграції v1→v6, каталог із 54 питань і «Цеглинок досвіду», евристики ясності, дерево Цілей і Кроків, lossless JSON v2 Round-Trip, Starter Kit `SPEC.md` + `TASKS.md`).
- `crates/pm_ui` — десктопна оболонка на Iced 0.14 (`wgpu` + `tiny-skia`, `smol`, 5-мовна локалізація `UK / EN / PL / DE / ES`, вбудовані шрифти `Manrope` та `Fira Code`, автономний бінарник ~12 MB).

## Можливості

- **Простір бульбашок**: вільне панорамування, зум, перетягування, збереження розкладки, `Fit All`, фільтрація за аспектами й FTS5-пошук.
- **Спокійний діалог**: 7 базових Аспектів + гібриди з розумною дедуплікацією питань, «Цеглинки досвіду» (LEGO) в 1 клік, колода викликів, Живий Паспорт.
- **Витки без провини**: критерій «Ожило!», фокус на 1 кроці (`★`), тепла записка «На чому я зупинився?», кнопка «Я застряг» із 3 виходами та безпечний перехід на наступний виток.
- **Локальність і портативність**: 100% офлайн SQLite, резервні копії JSON v2 без втрат, експорт `SPEC.md` і `TASKS.md`.
- **5 мов інтерфейсу**: Українська, English, Polski, Deutsch, Español (миттєве перемикання у Налаштуваннях).

## Швидкий старт

```bash
# Запуск у режимі розробки
cargo run -p pm_ui

# Тести й статичний аналіз
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Збірка та локальне встановлення на Linux (~/.local/bin/idea-space + .desktop + іконка)
./scripts/install-local.sh
```

## Кросплатформна збірка (Linux + Windows)

```bash
# Linux (бінарник + .deb / .AppImage / Arch / .rpm за наявності інструментів)
./scripts/build-release.sh linux

# Крос-компіляція Windows (.exe + portable .zip) з Linux (Arch/CachyOS):
# sudo pacman -S mingw-w64-gcc && rustup target add x86_64-pc-windows-gnu
./scripts/build-release.sh windows
```

Автоматична збірка інсталяторів Linux (`.deb`, `.rpm`, `.AppImage`, Arch) та Windows (`.exe` NSIS, `.msi`, portable `.zip`) + `SHA256SUMS.txt` і `latest.json` запускається через GitHub Actions ([.github/workflows/release.yml](.github/workflows/release.yml)) при пуші тегу `v*`.
