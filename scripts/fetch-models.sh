#!/usr/bin/env bash
set -euo pipefail

FORCE=0
MODELS_ONLY=0
COMMIT=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --force) FORCE=1; shift ;;
    --models-only) MODELS_ONLY=1; shift ;;
    --commit) COMMIT="$2"; shift 2 ;;
    *) echo "Unknown arg: $1" >&2; exit 2 ;;
  esac
done

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODELS_DIR="$REPO_ROOT/assets/models"
VENDOR_DIR="$REPO_ROOT/vendor/tinyasr"
COMMIT_FILE="$VENDOR_DIR/.upstream-commit"

if [[ -z "$COMMIT" ]]; then
  if [[ -f "$COMMIT_FILE" ]]; then
    COMMIT="$(tr -d '[:space:]' < "$COMMIT_FILE")"
  else
    COMMIT="5ee3fa3c24119d34ef9789da3b27111e1c1d40c8"
  fi
fi

BASE_URL="https://raw.githubusercontent.com/dkaraush/tinyasr/$COMMIT"
mkdir -p "$MODELS_DIR" "$VENDOR_DIR/src"

fetch() {
  local rel="$1"
  local dst="$2"
  local min_bytes="${3:-100}"

  if [[ "$FORCE" -eq 0 && -f "$dst" ]]; then
    local size
    size="$(wc -c < "$dst" | tr -d '[:space:]')"
    if [[ "$size" -ge "$min_bytes" ]]; then
      echo "[skip] $dst ($size bytes)"
      return 0
    fi
  fi

  local tmp="${dst}.tmp"
  echo "[fetch] $BASE_URL/$rel -> $dst"
  curl -fsSL --retry 3 --proto '=https' --proto-redir '=https' -o "$tmp" "$BASE_URL/$rel"
  local size
  size="$(wc -c < "$tmp" | tr -d '[:space:]')"
  if [[ "$size" -lt "$min_bytes" ]]; then
    rm -f "$tmp"
    echo "Downloaded file too small ($size bytes): $rel" >&2
    exit 1
  fi
  mv -f "$tmp" "$dst"
}

fetch "models/en-ru-uk.tzf.gz" "$MODELS_DIR/en-ru-uk.tzf.gz" 25000000
fetch "models/silero_vad.onnx.gz" "$MODELS_DIR/silero_vad.onnx.gz" 500000
fetch "models/tinypar.tpar.gz" "$MODELS_DIR/tinypar.tpar.gz" 300000

if [[ "$MODELS_ONLY" -eq 0 ]]; then
  fetch "Cargo.toml" "$VENDOR_DIR/Cargo.toml" 100
  fetch "LICENSE" "$VENDOR_DIR/LICENSE" 1000
  for f in compat.rs fbank.rs ffi.rs file.rs kernels.rs lib.rs model.rs no_std_runtime.rs onnx.rs par.rs pool.rs session.rs text.rs tinypar.rs vad.rs zapformer.rs; do
    fetch "src/$f" "$VENDOR_DIR/src/$f" 100
  done
  printf '%s\n' "$COMMIT" > "$COMMIT_FILE"
fi

echo "Done: tinyasr ($COMMIT) models ready."
