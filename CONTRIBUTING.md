# Contributing to Dictor

Thanks for helping improve Dictor. For questions or bugs, use the GitHub issue tracker; report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## Development setup

Dictor targets Windows 10/11 x64 and macOS 13+ on Apple Silicon. The compressed model files are intentionally excluded from Git. Fetch the models pinned by `vendor/tinyasr/.upstream-commit` before building:

```bash
# macOS / Linux shell
bash scripts/fetch-models.sh --models-only
```

On Windows, use PowerShell instead:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\fetch-models.ps1 -ModelsOnly
```

Windows builds require Rust stable with the MSVC toolchain, Visual Studio Build Tools and the Windows SDK. macOS builds require Rust stable and the Xcode command-line tools.

## Checks

Run these from the repository root on a supported build host:

```bash
cargo check --all-targets --locked
cargo clippy --no-deps --all-targets --locked -- -D warnings
cargo test --release --locked
```

The CI workflow also builds the Windows executable and the macOS app bundle. To package the macOS release locally, run `bash scripts/build-macos-app.sh --target aarch64-apple-darwin --package` on Apple Silicon.

## Pull requests

- Keep changes focused and explain the user-visible impact.
- Add or update tests for behavior changes; keep `Cargo.lock` in sync when dependencies change.
- Update `CHANGELOG.md` for notable changes and keep version metadata consistent when preparing a release.
- Update `NOTICE` and `THIRD_PARTY_LICENSES.md` when adding or changing third-party code, models or dependencies.
- Do not commit downloaded model weights, build output, personal recordings, transcripts, secrets or credentials. Check `git status` before submitting.
- Never include private recordings or transcripts in tests, issues or pull requests.