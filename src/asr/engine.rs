use std::sync::Arc;
use std::thread;

use tinyasr::{Files, Models};

use crate::asr::assets::{self, ModelKind, ModelSource};
use crate::storage::logger::{LogLevel, log_event};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AsrCpuProfile {
    pub logical_cores: usize,
    pub threads: usize,
    pub low_cpu: bool,
}

impl AsrCpuProfile {
    /// Использует до четырёх потоков и резервирует ядро, когда доступно больше одного.
    pub fn for_logical_cores(cores: usize) -> Self {
        let logical_cores = cores.max(1);
        let threads = logical_cores.saturating_sub(1).clamp(1, 4);
        let low_cpu = logical_cores <= 4;
        Self {
            logical_cores,
            threads,
            low_cpu,
        }
    }

    pub fn detect() -> Self {
        #[allow(unused_mut)]
        let mut cores = thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        #[cfg(target_os = "windows")]
        {
            use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessAffinityMask};
            let mut process_mask = 0;
            let mut system_mask = 0;
            if unsafe {
                GetProcessAffinityMask(GetCurrentProcess(), &mut process_mask, &mut system_mask)
            }
            .is_ok()
                && process_mask != 0
            {
                cores = cores.min(process_mask.count_ones() as usize);
            }
        }
        Self::for_logical_cores(cores)
    }
}

#[derive(Clone)]
pub struct AsrEngine {
    models: Arc<Models>,
    cpu_profile: AsrCpuProfile,
}

impl AsrEngine {
    /// Собирает `Arc<Models>` из сжатых `.gz` байт (`en-ru-uk`, `silero_vad`, `tinypar`).
    /// Используется и при старте, и для пробной валидации обновлённых моделей перед записью на диск.
    pub fn build_models_from_gz(
        asr_gz: &[u8],
        vad_gz: &[u8],
        para_gz: &[u8],
        threads: usize,
    ) -> Result<Arc<Models>, String> {
        let bytes = assets::decompress_model_triple(asr_gz, vad_gz, para_gz)?;
        let mut models = Models::load(Files {
            asr: &bytes.asr,
            vad: &bytes.vad,
        })
        .map_err(|e| format!("Ошибка инициализации tinyasr: {e}"))?;
        models
            .set_para(Some(&bytes.para))
            .map_err(|e| format!("Ошибка инициализации tinypar: {e}"))?;
        models.set_threads(threads);
        Ok(Arc::new(models))
    }

    /// Загружает встроенные в `.exe` модели `en-ru-uk`, `Silero VAD` и `tinypar` в память.
    pub fn load_embedded() -> Result<Self, String> {
        let cpu_profile = AsrCpuProfile::detect();
        let models = Self::build_models_from_gz(
            assets::embedded_gz(ModelKind::Asr),
            assets::embedded_gz(ModelKind::Vad),
            assets::embedded_gz(ModelKind::Para),
            cpu_profile.threads,
        )?;
        Ok(Self {
            models,
            cpu_profile,
        })
    }

    /// Загружает обновлённые модели из каталога `models/`, если они есть и совместимы
    /// с текущим движком `tinyasr`; при любой ошибке безопасно откатывается на встроенные.
    pub fn load_with_overrides() -> Result<Self, String> {
        let cpu_profile = AsrCpuProfile::detect();
        let (asr_bytes, asr_src) = assets::active_gz_bytes(ModelKind::Asr);
        let (vad_bytes, vad_src) = assets::active_gz_bytes(ModelKind::Vad);
        let (para_bytes, para_src) = assets::active_gz_bytes(ModelKind::Para);

        let any_override =
            matches!(asr_src, ModelSource::Override)
                || matches!(vad_src, ModelSource::Override)
                || matches!(para_src, ModelSource::Override);

        if any_override {
            match Self::build_models_from_gz(
                &asr_bytes,
                &vad_bytes,
                &para_bytes,
                cpu_profile.threads,
            ) {
                Ok(models) => {
                    log_event(LogLevel::Info, "asr", "Loaded overridden model files");
                    return Ok(Self {
                        models,
                        cpu_profile,
                    });
                }
                Err(err) => {
                    log_event(
                        LogLevel::Warn,
                        "asr",
                        format!("Overridden model incompatible, falling back to embedded: {err}"),
                    );
                }
            }
        }

        Self::load_embedded()
    }

    pub fn models(&self) -> &Arc<Models> {
        &self.models
    }

    pub fn cpu_profile(&self) -> AsrCpuProfile {
        self.cpu_profile
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_profile_reserves_core_and_enables_low_cpu_on_weak_machines() {
        let p1 = AsrCpuProfile::for_logical_cores(1);
        assert_eq!(p1.threads, 1);
        assert!(p1.low_cpu);

        let p2 = AsrCpuProfile::for_logical_cores(2);
        assert_eq!(p2.threads, 1);
        assert!(p2.low_cpu);

        let p4 = AsrCpuProfile::for_logical_cores(4);
        assert_eq!(p4.threads, 3);
        assert!(p4.low_cpu);

        let p5 = AsrCpuProfile::for_logical_cores(5);
        assert_eq!(p5.threads, 4);
        assert!(!p5.low_cpu);

        let p20 = AsrCpuProfile::for_logical_cores(20);
        assert_eq!(p20.threads, 4);
        assert!(!p20.low_cpu);
    }
}
