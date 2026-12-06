# История изменений (Changelog)

## [0.3.0] - 2026-12-06

### Добавлено
- Обновлён встроенный движок `vendor/tinyasr` (`074a3276` → `5ee3fa3c`, API v9): поддержка архитектуры **Zapformer** и модели разбивки на абзацы **`tinypar`** (`tinypar.tpar.gz`, ~700 КБ, `TPAR4`).
- Переключатель **«Разбивать на абзацы (tinypar)»** (`auto_paragraphs`, по умолчанию включён) в контекстном меню трея и окне настроек — работает мгновенно без перезагрузки моделей, применяется к живой диктовке и импорту аудиофайлов.
- Сохранение альтернативного варианта последней длинной диктовки (`Event::Commit` vs `Event::Replace`): в меню трея появляется пункт **«Скопировать прошлую (без абзацев)»** или **«Скопировать прошлую (с абзацами)»** без повторной записи.
- Встроенный **двухуровневый автоапдейтер** (`src/updater/`, без сторонних сетевых/крипто-крейтов — нативный Windows `WinHTTP` + чистый Rust SHA-1/SHA-256):
  - обновление моделей (`en-ru-uk.tzf.gz`, `silero_vad.onnx.gz`, `tinypar.tpar.gz`) из `dkaraush/tinyasr/models/` с `ETag`, проверкой git blob SHA-1, **пробной загрузкой** перед записью в `%APPDATA%\TinyASR Desktop\models\` и **горячей перезагрузкой** (`ReloadModels`) без перезапуска программы;
  - обновление `dictor.exe` из GitHub Releases репозитория форка (`DICTOR_UPDATE_REPO` / `config.json`) со строгой проверкой `SHA256SUMS.txt` и безопасной заменой с откатом;
  - автоматический фоновый чек раз в 24 часа (~12 с после старта) **без модальных окон и перехвата фокуса** + ручной пункт «Проверить обновления…» в трее и настройках.
- Workflow `.github/workflows/sync-tinyasr.yml` для еженедельной (и ручной) синхронизации `vendor/tinyasr` с `dkaraush/tinyasr`, прогона проверок на `windows-latest` и автоматического создания PR (или тега релиза при `auto_release: true`).
- Кроссплатформенный `scripts/fetch-models.sh` и кэширование моделей в CI/Release (бинарные `.gz` больше не раздувают git-историю).

### Исправлено
- Устранено предупреждение Clippy Rust 1.100 (`chunks_exact_to_as_chunks`) в `src/ui/icon.rs`.

## [0.2.0] - 2026-12-06

### Добавлено
- Нативный порт **Dictor** для **macOS (Apple Silicon / `aarch64-apple-darwin`)** на чистом Rust + AppKit (`objc2`), `CGEventTap`, `CoreAudio` (`cpal`) и `NSPasteboard` (PR #1 от `dumatel42`).
- Параллельное выполнение живой диктовки и офлайн-распознавания аудиофайлов на двух отдельных ASR-потоках (`tinyasr-dictation` и фоновый `tinyasr-import` поверх общей модели `Arc<Models>`) для **Windows** и **macOS**.
- Автоматическая сборка и публикация релизов для **Windows x64** (`dictor.exe`) и **macOS Apple Silicon** (`Dictor-macos-arm64.dmg`, `Dictor-macos-arm64.zip`) через GitHub Actions (`.github/workflows/ci.yml`, `.github/workflows/release.yml`) и опция `--package` в `scripts/build-macos-app.sh`.

### Исправлено
- Восстановлен строгий белый список переносимых форматов при снимке буфера обмена Windows (`src/clipboard/paste.rs`).
- Добавлена немедленная отправка ошибки `AsrUiEvent::FileFinished(Err(...))` и сброс `import_busy` при сбое отправки команды в поток импорта (`src/asr/worker.rs`).
- Расширен тест параллельности в `tests/asr_smoke.rs` для проверки обоих порядков запуска (диктовка во время импорта и импорт во время открытой диктовки).
- Пересобран и обновлён портативный Windows-бинарник `dist/dictor.exe` под версию `0.2.0`.

## [0.1.0] - 2026-12-03

### Добавлено
- Первый публичный релиз **Dictor** для Windows 10/11 x64 (`dictor.exe`, `tinyasr` Zipformer2 `en-ru-uk`, Silero VAD, WASAPI, оверлей Direct2D, восстановление черновиков и офлайн-импорт аудиофайлов).
