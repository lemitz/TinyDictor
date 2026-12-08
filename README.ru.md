<h1 align="center">Диктор · Dictor</h1>

<p align="center">
  Нативная офлайн-диктовка для Windows 10/11 x64 и macOS 13+ на Apple Silicon.<br>
  На базе <a href="https://github.com/dkaraush/tinyasr">tinyasr</a>; распознавание работает на вашем устройстве.
</p>

<p align="center">
  <a href="https://github.com/lemitz/TinyDictor/releases"><img src="https://img.shields.io/github/v/release/lemitz/TinyDictor?label=release&color=8b8cff" alt="Последний релиз"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%20arm64-0078d4" alt="Windows 10/11 и macOS Apple Silicon">
  <img src="https://img.shields.io/badge/built%20with-Rust-000000?logo=rust" alt="Сделано на Rust">
  <img src="https://img.shields.io/badge/speech%20recognition-on--device-2ea043" alt="Распознавание на устройстве">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-2ea043" alt="GPL-3.0-or-later"></a>
  <a href="https://github.com/lemitz/TinyDictor/actions/workflows/ci.yml"><img src="https://github.com/lemitz/TinyDictor/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Русский</b>
</p>

---

Диктор преобразует речь в текст прямо на компьютере. Для распознавания используются локальные модели `tinyasr`: звук с микрофона и расшифровки не отправляются в облачный сервис. Приложение может обращаться к GitHub за обновлениями моделей и программы; автоматические проверки можно отключить в настройках. Подробности — в разделе [безопасность и приватность](SECURITY.ru.md).

## Возможности

**Диктовка в любом приложении**
- Глобальное сочетание клавиш запускает диктовку в активном приложении: по умолчанию **Ctrl + Win** в Windows и **Option + Command** в macOS.
- Удерживайте сочетание для режима push-to-talk или коротко нажмите для переключения режима «свободные руки». **Esc** отменяет текущую запись.
- Небольшая плавающая панель показывает уровень микрофона и, по желанию, промежуточный текст — без перехвата фокуса.
- Готовый текст вставляется в предыдущее приложение. Перед вставкой Диктор временно сохраняет буфер обмена и восстанавливает его после.

**Локальное распознавание и импорт аудио**
- Распознавание на устройстве: `tinyasr` (Zipformer2/Zapformer, `en-ru-uk`), Silero VAD и дополнительная модель разбивки на абзацы `tinypar`.
- Можно выбрать автоопределение русского/английского, русский или английский. Разбивку на абзацы можно переключать без перезагрузки моделей.
- Расшифровывайте аудиофайлы в отдельном потоке, продолжая диктовать: MP3, Opus, M4A, WAV, FLAC, AAC, OGG, AIFF, CAF, MP4, WebM и MKV.
- WAV-чекпоинты позволяют восстановить прерванную запись и запустить распознавание повторно.

**Нативное приложение для компьютера**
- Нативные интерфейсы для Windows и macOS, управление из системного трея/строки меню, настраиваемые горячая клавиша и микрофон, опциональный запуск при входе в систему, история и восстановление черновиков.
- Обновления моделей проверяются по upstream-репозиторию `tinyasr`. В Windows Диктор также проверяет и устанавливает обновления приложения из GitHub Releases; в macOS открывает страницу релиза для ручного обновления.

## Скачать и запустить

Последние сборки находятся в разделе [GitHub Releases](https://github.com/lemitz/TinyDictor/releases/latest):

- **Windows 10/11 x64:** `dictor.exe` — портативный файл со встроенными моделями распознавания.
- **macOS 13+ (Apple Silicon):** `Dictor-macos-arm64.dmg` или `Dictor-macos-arm64.zip`.
- **`SHA256SUMS.txt`** содержит контрольные суммы бинарников релиза. Лицензия и уведомления о сторонних компонентах также прилагаются.

В macOS выдайте разрешение на микрофон и включите Диктор в разделе «Универсальный доступ», чтобы работала глобальная горячая клавиша. Релиз не подписан доверенным сертификатом Developer ID и не нотариально заверен, поэтому macOS может показать предупреждение Gatekeeper; Windows-сборки не подписаны Authenticode и могут вызвать предупреждение SmartScreen. См. [политику безопасности](SECURITY.ru.md).

## Сборка из исходников

Сжатые веса моделей намеренно не хранятся в Git. Перед сборкой скачайте модели из закреплённого upstream-коммита, указанного в [`vendor/tinyasr/.upstream-commit`](vendor/tinyasr/.upstream-commit).

### Windows 10/11 x64

Нужны стабильный Rust с MSVC toolchain, Visual Studio Build Tools и Windows SDK.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1 -ModelsOnly
cargo check --all-targets --locked
cargo clippy --no-deps --all-targets --locked -- -D warnings
cargo test --release --locked
cargo build --release --locked
```

Готовый файл: `target\release\dictor.exe`.

### macOS Apple Silicon

Нужны стабильный Rust и Xcode Command Line Tools.

```bash
bash scripts/fetch-models.sh --models-only
cargo check --all-targets --locked
cargo clippy --no-deps --all-targets -- -D warnings
cargo test --release --locked
bash scripts/build-macos-app.sh --target aarch64-apple-darwin --package
```

Приложение и архивы появятся в `dist/`.

## Данные и приватность

Диктовка и расшифровка файлов выполняются локально. Диктор не загружает звук с микрофона и распознанный текст. Проверка обновлений отправляет HTTPS-запросы к GitHub за метаданными и файлами моделей, а в Windows — также за сведениями о релизах и бинарником приложения. Выключите **автоматическую проверку обновлений** в настройках, чтобы остановить фоновые запросы; ручная проверка останется доступна.

Данные приложения хранятся отдельно от исполняемого файла:

- Windows: `%APPDATA%\TinyASR Desktop\`
- macOS: `~/Library/Application Support/TinyASR Desktop/`

Там могут находиться `config.json`, последние десять фраз в `history.json`, данные восстановления в `draft.json`, технический журнал `app.log`, а также `Recordings/` с WAV-записями и распознанными `.txt`-файлами. Записи хранятся, пока вы их не удалите; отключение истории не отключает сохранение файлов записей. Диктор не шифрует эти данные. Перед работой с чувствительной информацией прочитайте [политику безопасности](SECURITY.ru.md).

## Лицензия и благодарности

Диктор распространяется по лицензии **GNU GPL-3.0-or-later**; текст лицензии — в [`LICENSE`](LICENSE). Атрибуция upstream-проектов и моделей находится в [`NOTICE`](NOTICE), список зависимостей и тексты сторонних лицензий — в [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).

- Исходный проект Dictor: [`sefga/dictor-tinyasr`](https://github.com/sefga/dictor-tinyasr).
- Движок распознавания и модели: [`dkaraush/tinyasr`](https://github.com/dkaraush/tinyasr), закреплённый коммит `5ee3fa3c24119d34ef9789da3b27111e1c1d40c8`.
- Определение голосовой активности: [`snakers4/silero-vad`](https://github.com/snakers4/silero-vad).

Также см. [историю изменений](CHANGELOG.md), [руководство для участников](CONTRIBUTING.md) и [политику безопасности на русском](SECURITY.ru.md).