# Диктор (Dictor) v0.3.0 — офлайн-диктовка для Windows на `tinyasr` v9

Форк [`sefga/dictor-tinyasr`](https://github.com/sefga/dictor-tinyasr) под лицензией **GPL-3.0-or-later** с обновлённым движком **`tinyasr` v9**, нейросетевой разбивкой на абзацы **`tinypar`** и **двухуровневым автообновлением** (модели + релизы `.exe`) без единого стороннего сетевого или крипто-крейта.

## Что умеет
- **Полностью локально и без зависимостей:** один портативный `dictor.exe` (~38 МиБ, статический CRT `+crt-static`), без Python, Electron, FFmpeg и видеокарты (`0 ГБ VRAM`).
- **Диктовка «как в Telegram» в любом окне Windows** (Chrome / Arena / Telegram Desktop / VS Code / Obsidian / блокнот):
  - **`Ctrl + Win` (удержание)** — Push-to-Talk;
  - **`Ctrl + Win` (короткое нажатие)** — режим «свободные руки» (как свайп к замку, до 15 минут);
  - **`Esc`** — отмена записи;
  - Плавающая мини-панель (`WS_EX_NOACTIVATE`) на Direct2D с уровнем микрофона и живым текстом без перехвата фокуса;
  - Безопасная вставка `Ctrl+V` с полным сохранением и восстановлением буфера обмена (скриншоты, файлы, HTML/RTF).
- **Абзацы и сплошной текст (`tinypar` ~700 КБ):**
  - Встроена новая модель `tinypar.tpar.gz` (`TPAR4`, 4-слойный int4-трансформер, zero unsafe);
  - Переключатель **«Разбивать на абзацы (tinypar)»** в меню трея и в «Настройках» работает **мгновенно без перезагрузки моделей** (также применяется к импорту аудиофайлов и аварийному восстановлению WAV);
  - После любой длинной диктовки (`≥ 300` символов, где `tinypar` расставил переносы) в меню трея автоматически появляется пункт **«Скопировать прошлую (без абзацев)»** *(или **«с абзацами»**, если режим был выключен)* — перенаговаривать ничего не нужно.
- **Двухуровневый автоапдейтер (чистый Rust + нативный Windows `WinHTTP`):**
  1. **Модели (`en-ru-uk.tzf.gz`, `silero_vad.onnx.gz`, `tinypar.tpar.gz`)** напрямую из `dkaraush/tinyasr/models/`:
     - Запрос с `ETag` (`304 Not Modified` не тратит лимит GitHub API);
     - Строгая проверка **git blob SHA-1** скачанного файла;
     - **Пробная загрузка (`dry-load`)** в `tinyasr::Models` **до** записи в `%APPDATA%\TinyASR Desktop\models\` — если upstream выпустит несовместимый формат (`TZF10` и т. п.), старая рабочая модель останется нетронутой;
     - **Горячая перезагрузка (`ReloadModels`)** без перезапуска приложения (если идёт диктовка — дожидается её завершения).
     - На старте при любой ошибке override-файла автоматический откат на встроенные в `.exe` веса.
  2. **Приложение / движок (`dictor.exe`)** из GitHub Releases твоего репозитория:
     - При сборке в GitHub Actions `DICTOR_UPDATE_REPO` автоматически зашивается из `github.repository` *(также можно задать вручную в `%APPDATA%\TinyASR Desktop\config.json` → `"update_repo": "owner/repo"`)*.
     - Проверяет `releases/latest` (с `ETag`), скачивает `SHA256SUMS.txt` и `dictor.exe`, строго сверяет **SHA-256** и заголовок `MZ`, подменяет бинарь скрытым скриптом с откатом при ошибке.
     - Фоновая проверка (раз в 24 часа, через ~12 с после старта) **никогда не перехватывает фокус** модальным окном — показывает только тихую пилюлю и пункт `★ Установить обновление vX.Y.Z…` в трее. Можно полностью выключить галочкой для 100% air-gapped офлайна.
- **Автосинхронизация с upstream в GitHub Actions (`.github/workflows/sync-tinyasr.yml`):**
  - Каждое воскресенье в `06:00 UTC` (или вручную через *Actions → Run workflow*) проверяет свежий коммит `dkaraush/tinyasr`, подтягивает `vendor/tinyasr`, прогоняет `cargo check` + `clippy -- -D warnings` + `cargo test --release` + `cargo build --release` на `windows-latest` и открывает PR *(либо сразу поднимает версию и ставит тег `vX.Y.Z`, если включить `auto_release: true`)*.
- **Офлайн-расшифровка аудиофайлов** (MP3, Opus, M4A, WAV, FLAC, AAC, OGG, AIFF, CAF, MP4, WebM, MKV) в отдельном фоновом потоке параллельно с живой диктовкой + WAV-чекпоинты и crash recovery.

## Быстрый старт через GitHub Actions (без установки Rust)

Модели (`~35 МиБ`) намеренно **не** хранятся в git — CI сам скачивает их по пину `vendor/tinyasr/.upstream-commit` и кэширует.

1. Создай новый репозиторий на GitHub *(публичный или приватный; при публичном распространении сохраняй лицензию `GPL-3.0-or-later`)*.
2. Запушь папку проекта и поставь первый тег:
   ```bash
   git init -b main
   git add .
   git commit -m "feat: dictor v0.3.0 with tinyasr v9, tinypar paragraphs, and auto-updater"
   git remote add origin https://github.com/<ТВОЙ_НИК>/<РЕПО>.git
   git push -u origin main
   git tag v0.3.0
   git push origin v0.3.0
   ```
3. Через ~4–6 минут в разделе **Releases** появится готовый **`dictor.exe`** + **`SHA256SUMS.txt`** (со встроенными `en-ru-uk`, `silero_vad`, `tinypar` и уже зашитым адресом твоего репозитория для автообновлений).

## Локальная сборка на Windows 10/11 x64

Требуются **Rust (MSVC toolchain)** и **Visual Studio Build Tools + Windows SDK**:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1 -ModelsOnly
cargo check --all-targets --locked
cargo clippy --no-deps --all-targets --locked -- -D warnings
cargo test --release --locked
cargo build --release --locked
```

Готовый файл: `target\release\dictor.exe`.  
*(Чтобы зашить репозиторий автообновления при локальной сборке: `$env:DICTOR_UPDATE_REPO = "owner/repo"` перед `cargo build`.)*

## Где лежат данные приложения
Рядом с `dictor.exe` ничего не создаётся. Всё хранится в `%APPDATA%\TinyASR Desktop\`:
- `config.json` — настройки (`auto_paragraphs`, `auto_check_updates`, `update_repo`, хоткей и т. д.)
- `models/` — обновлённые модели (`en-ru-uk.tzf.gz`, `silero_vad.onnx.gz`, `tinypar.tpar.gz`)
- `updates/` — временный каталог скачанных обновлений `.exe`
- `updater_state.json` — `ETag` и время последней проверки (24h cooldown)
- `history.json`, `draft.json`, `Recordings/`, `app.log` (лог без текста речи)

## Лицензия и благодарности
**GNU GPL v3.0 or later** (`LICENSE`). Подробная атрибуция исходников и моделей — в [`NOTICE`](NOTICE) и [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md):
- Основа: [`sefga/dictor-tinyasr`](https://github.com/sefga/dictor-tinyasr) (Mikhail Sokolskii & contributors)
- Движок и модели: [`dkaraush/tinyasr`](https://github.com/dkaraush/tinyasr) (commit `5ee3fa3c`, engine v9, `en-ru-uk`, `tinypar`)
- VAD: [`snakers4/silero-vad`](https://github.com/snakers4/silero-vad) (MIT)
