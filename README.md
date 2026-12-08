<h1 align="center">Dictor</h1>

<p align="center">
  Native offline speech-to-text for Windows 10/11 x64 and macOS 13+ on Apple Silicon.<br>
  Powered by <a href="https://github.com/dkaraush/tinyasr">tinyasr</a>; recognition runs on your device.
</p>

<p align="center">
  <a href="https://github.com/lemitz/TinyDictor/releases"><img src="https://img.shields.io/github/v/release/lemitz/TinyDictor?label=release&color=8b8cff" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%20arm64-0078d4" alt="Windows 10/11 and macOS Apple Silicon">
  <img src="https://img.shields.io/badge/built%20with-Rust-000000?logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/speech%20recognition-on--device-2ea043" alt="On-device speech recognition">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/lemitz/TinyDictor?color=2ea043" alt="GPL-3.0-or-later"></a>
  <a href="https://github.com/lemitz/TinyDictor/actions/workflows/ci.yml"><img src="https://github.com/lemitz/TinyDictor/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
</p>

<p align="center">
  <b>English</b> · <a href="README.ru.md">Русский</a>
</p>

---

Dictor turns speech into text directly on your computer. It uses local `tinyasr` models for recognition, so microphone audio and transcripts are not sent to a speech service. The app can contact GitHub to check for model and application updates; automatic checks can be disabled in Settings. See [Security and privacy](SECURITY.md) for exactly what is stored and what reaches the network.

## Features

**Dictation anywhere**
- A global shortcut starts dictation in the app you are using: **Ctrl + Win** by default on Windows and **Option + Command** on macOS.
- Hold the shortcut for push-to-talk, or tap it to toggle hands-free dictation. **Esc** cancels the current recording.
- A small floating overlay shows the microphone level and optional live text without taking focus.
- The recognized text is pasted into the previous app; Dictor snapshots and restores the clipboard around the paste.

**Local recognition and audio import**
- On-device speech recognition with `tinyasr` (Zipformer2/Zapformer, `en-ru-uk`), Silero VAD and the optional `tinypar` paragraph formatter.
- Choose automatic Russian/English detection, Russian or English. Paragraph formatting can be toggled without reloading the models.
- Transcribe audio files in a separate worker while continuing to dictate: MP3, Opus, M4A, WAV, FLAC, AAC, OGG, AIFF, CAF, MP4, WebM and MKV.
- WAV checkpoints let Dictor recover an interrupted recording and retry recognition.

**Native desktop app**
- Native Windows and macOS interfaces, tray/menu-bar controls, configurable shortcut and microphone, optional launch at login, history and draft recovery.
- Model updates are checked against the `tinyasr` upstream. On Windows, Dictor can also check for and install app updates from GitHub Releases; on macOS, it opens the release page for a manual update.

## Download and run

Download the latest build from [GitHub Releases](https://github.com/lemitz/TinyDictor/releases/latest):

- **Windows 10/11 x64:** `dictor.exe` — portable, with the recognition models embedded.
- **macOS 13+ (Apple Silicon):** `Dictor-macos-arm64.dmg` or `Dictor-macos-arm64.zip`.
- **`SHA256SUMS.txt`** lists checksums for the release binaries. License and third-party notices are included with each release.

On macOS, allow microphone access and grant Accessibility permission for the global shortcut. Release builds are not signed with a trusted Developer ID or notarized, so macOS may show a Gatekeeper warning; Windows builds are not Authenticode-signed and may prompt SmartScreen. See [SECURITY.md](SECURITY.md).

## Build from source

The compressed model weights are intentionally not stored in Git. Fetch the pinned models before building; the pin is recorded in [`vendor/tinyasr/.upstream-commit`](vendor/tinyasr/.upstream-commit).

### Windows 10/11 x64

Requires Rust stable with the MSVC toolchain, Visual Studio Build Tools and the Windows SDK.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1 -ModelsOnly
cargo check --all-targets --locked
cargo clippy --no-deps --all-targets --locked -- -D warnings
cargo test --release --locked
cargo build --release --locked
```

The executable is `target\release\dictor.exe`.

### macOS Apple Silicon

Requires Rust stable and the Xcode command-line tools.

```bash
bash scripts/fetch-models.sh --models-only
cargo check --all-targets --locked
cargo clippy --no-deps --all-targets -- -D warnings
cargo test --release --locked
bash scripts/build-macos-app.sh --target aarch64-apple-darwin --package
```

The packaged app and release archives are written to `dist/`.

## Data and privacy

Dictation and file transcription run locally. Dictor does not upload microphone audio or transcripts. Its update checker makes HTTPS requests to GitHub for model metadata and downloads, plus application-release information; on Windows it can also download the app binary for installation. Turn off **automatic update checks** in Settings to stop background checks; a manual check remains available.

App data is stored outside the install directory:

- Windows: `%APPDATA%\TinyASR Desktop\`
- macOS: `~/Library/Application Support/TinyASR Desktop/`

This can contain `config.json`, the last ten items in `history.json`, recovery data in `draft.json`, technical diagnostics in `app.log`, and `Recordings/` with WAV audio plus recognized `.txt` files. Recordings are kept until you delete them; disabling history does not disable recording files. These files are not encrypted by Dictor. See [SECURITY.md](SECURITY.md) before using it with sensitive material.

## License and acknowledgements

Dictor is distributed under **GNU GPL-3.0-or-later**; see [`LICENSE`](LICENSE). Upstream and model attribution is in [`NOTICE`](NOTICE), and the dependency inventory and third-party license texts are in [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).

- Original Dictor project: [`sefga/dictor-tinyasr`](https://github.com/sefga/dictor-tinyasr).
- Recognition engine and models: [`dkaraush/tinyasr`](https://github.com/dkaraush/tinyasr), pinned to commit `5ee3fa3c24119d34ef9789da3b27111e1c1d40c8`.
- Voice activity detection: [`snakers4/silero-vad`](https://github.com/snakers4/silero-vad).

See the [changelog](CHANGELOG.md), [contribution guide](CONTRIBUTING.md) and [security policy](SECURITY.md).