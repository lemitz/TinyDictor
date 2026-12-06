use std::borrow::Cow;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use flate2::read::GzDecoder;

use crate::storage::paths;

const EN_RU_UK_TZF_GZ: &[u8] = include_bytes!("../../assets/models/en-ru-uk.tzf.gz");
const SILERO_VAD_ONNX_GZ: &[u8] = include_bytes!("../../assets/models/silero_vad.onnx.gz");
const TINYPAR_TPAR_GZ: &[u8] = include_bytes!("../../assets/models/tinypar.tpar.gz");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelKind {
    Asr,
    Vad,
    Para,
}

impl ModelKind {
    pub const ALL: [ModelKind; 3] = [ModelKind::Asr, ModelKind::Vad, ModelKind::Para];

    pub fn file_name(self) -> &'static str {
        match self {
            ModelKind::Asr => "en-ru-uk.tzf.gz",
            ModelKind::Vad => "silero_vad.onnx.gz",
            ModelKind::Para => "tinypar.tpar.gz",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelSource {
    Embedded,
    Override,
}

pub struct EmbeddedModelBytes {
    pub asr: Vec<u8>,
    pub vad: Vec<u8>,
    pub para: Vec<u8>,
}

/// Возвращает встроенные в `.exe` сжатые байты модели.
pub fn embedded_gz(kind: ModelKind) -> &'static [u8] {
    match kind {
        ModelKind::Asr => EN_RU_UK_TZF_GZ,
        ModelKind::Vad => SILERO_VAD_ONNX_GZ,
        ModelKind::Para => TINYPAR_TPAR_GZ,
    }
}

/// Путь к обновлённому файлу модели в каталоге данных приложения.
pub fn override_path(kind: ModelKind) -> io::Result<PathBuf> {
    Ok(paths::models_dir()?.join(kind.file_name()))
}

/// Возвращает актуальные сжатые байты модели: внешний override из `models/`, если он есть
/// и не пуст, иначе встроенную копию.
pub fn active_gz_bytes(kind: ModelKind) -> (Cow<'static, [u8]>, ModelSource) {
    if let Ok(path) = override_path(kind)
        && let Ok(bytes) = fs::read(&path)
        && !bytes.is_empty()
    {
        return (Cow::Owned(bytes), ModelSource::Override);
    }
    (Cow::Borrowed(embedded_gz(kind)), ModelSource::Embedded)
}

/// Распаковывает встроенные `.gz` модели в память (полностью офлайн).
pub fn decompress_embedded_models() -> Result<EmbeddedModelBytes, String> {
    decompress_model_triple(EN_RU_UK_TZF_GZ, SILERO_VAD_ONNX_GZ, TINYPAR_TPAR_GZ)
}

/// Распаковывает произвольную тройку сжатых `.gz` моделей (`en-ru-uk`, `silero_vad`, `tinypar`).
pub fn decompress_model_triple(
    asr_gz: &[u8],
    vad_gz: &[u8],
    para_gz: &[u8],
) -> Result<EmbeddedModelBytes, String> {
    let asr = gunzip(asr_gz, ModelKind::Asr.file_name())?;
    let vad = gunzip(vad_gz, ModelKind::Vad.file_name())?;
    let para = gunzip(para_gz, ModelKind::Para.file_name())?;
    Ok(EmbeddedModelBytes { asr, vad, para })
}

fn gunzip(compressed: &[u8], label: &str) -> Result<Vec<u8>, String> {
    let mut decoder = GzDecoder::new(compressed);
    let mut out = Vec::with_capacity(compressed.len().saturating_mul(2));
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("Ошибка распаковки модели {label}: {e}"))?;
    Ok(out)
}
