use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));

    if target_os == "windows" {
        windows_resources(&manifest_dir);
    }

    // Репозиторий для автообновления приложения (в GitHub Actions подставляется автоматически).
    println!("cargo:rerun-if-env-changed=DICTOR_UPDATE_REPO");
    println!("cargo:rerun-if-env-changed=GITHUB_REPOSITORY");
    let update_repo = env::var("DICTOR_UPDATE_REPO")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            env::var("GITHUB_REPOSITORY")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_default();
    println!("cargo:rustc-env=DICTOR_UPDATE_REPO={}", update_repo.trim());

    // Фиксируем короткий SHA upstream tinyasr для отображения в окне настроек.
    let commit_file = manifest_dir
        .join("vendor")
        .join("tinyasr")
        .join(".upstream-commit");
    println!("cargo:rerun-if-changed={}", commit_file.display());
    let upstream_commit = fs::read_to_string(&commit_file)
        .ok()
        .map(|s| s.trim().chars().take(8).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=TINYASR_UPSTREAM_COMMIT={upstream_commit}");

    // Проверяем наличие сжатых моделей до этапа компиляции include_bytes!.
    let models_dir = manifest_dir.join("assets").join("models");
    let required = ["en-ru-uk.tzf.gz", "silero_vad.onnx.gz", "tinypar.tpar.gz"];
    for file in required {
        let path = models_dir.join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        if !path.is_file() {
            panic!(
                "Отсутствует файл модели {}. Запустите: powershell -NoProfile -ExecutionPolicy Bypass -File .\\scripts\\fetch-models.ps1 (или bash scripts/fetch-models.sh)",
                path.display()
            );
        }
    }
}

#[cfg(target_os = "windows")]
fn windows_resources(manifest_dir: &std::path::Path) {
    println!("cargo:rerun-if-changed=assets/dictor.rc");
    println!("cargo:rerun-if-changed=assets/dictor.ico");
    embed_resource::compile("assets/dictor.rc", embed_resource::NONE)
        .manifest_required()
        .expect("compile Dictor icon and version resource");

    // Встраиваем Windows-манифест (Common Controls v6 + PerMonitorV2 DPI).
    let manifest = manifest_dir.join("assets").join("app.manifest");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}",
        manifest.display()
    );
}

#[cfg(not(target_os = "windows"))]
fn windows_resources(_manifest_dir: &std::path::Path) {}
