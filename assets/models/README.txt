Сжатые веса моделей (~35 МиБ) не хранятся в git.

Перед локальной сборкой скачайте их одной командой:
- Windows: powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1 -ModelsOnly
- macOS / Linux: bash scripts/fetch-models.sh --models-only

Требуемые файлы (пин коммита — в vendor/tinyasr/.upstream-commit):
- en-ru-uk.tzf.gz
- silero_vad.onnx.gz
- tinypar.tpar.gz

GitHub Actions (ci.yml, release.yml, sync-tinyasr.yml) скачивают и кэшируют их автоматически.
