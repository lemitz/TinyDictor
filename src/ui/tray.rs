use crate::clipboard::paste::copy_text_to_clipboard;
use crate::storage::history::HistoryItem;
use crate::ui::WM_APP_TRAY_CALLBACK;
use crate::ui::icon::{IconState, create_status_icon};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CopyIcon, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, HICON, HMENU,
    MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, TrackPopupMenu, WM_NULL,
};
use windows::core::PCWSTR;

pub const CMD_OPEN_SETTINGS: usize = 1001;
pub const CMD_TOGGLE_PAUSE: usize = 1002;
pub const CMD_EXIT: usize = 1003;
const CMD_OPEN_RECORDINGS: usize = 1004;
const CMD_RECOVER_RECORDING: usize = 1005;
const CMD_IMPORT_AUDIO: usize = 1006;
const CMD_TOGGLE_PARAGRAPHS: usize = 1007;
const CMD_COPY_LAST_ALT: usize = 1008;
const CMD_CHECK_UPDATES: usize = 1009;
const CMD_INSTALL_UPDATE: usize = 1010;
pub const CMD_HISTORY_BASE: usize = 2000;

pub enum TrayAction {
    OpenSettings,
    TogglePause,
    ToggleParagraphs,
    CopyLastAlt,
    CopyHistory(usize),
    OpenRecordings,
    RecoverRecording,
    ImportAudio,
    CheckUpdates,
    InstallPendingUpdate,
    Exit,
}

pub struct TrayMenuState<'a> {
    pub paused: bool,
    pub auto_paragraphs: bool,
    pub alt_copy_label: Option<&'a str>,
    pub update_checking: bool,
    pub pending_update_version: Option<&'a str>,
    pub history: &'a [HistoryItem],
}

pub struct TrayController {
    hwnd: HWND,
    icon_idle: HICON,
    icon_listening: HICON,
    icon_paused: HICON,
    current_state: IconState,
    installed: bool,
}

fn copy_wide_slice(dst: &mut [u16], text: &str) {
    dst.fill(0);
    for (i, unit) in text
        .encode_utf16()
        .take(dst.len().saturating_sub(1))
        .enumerate()
    {
        dst[i] = unit;
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    let clean = s.replace(['\r', '\n'], " ");
    let mut chars = clean.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}...")
    } else {
        collected
    }
}

impl TrayController {
    pub fn install(hwnd: HWND) -> Result<Self, String> {
        let icon_idle = unsafe {
            GetModuleHandleW(None)
                .and_then(|instance| CopyIcon(super::icon::app_icon(instance.into())))
        }
        .ok()
        .map_or_else(|| create_status_icon(IconState::Idle), Ok)?;
        let icon_listening = create_status_icon(IconState::Listening)?;
        let icon_paused = create_status_icon(IconState::Paused)?;

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_APP_TRAY_CALLBACK,
            hIcon: icon_idle,
            ..Default::default()
        };
        copy_wide_slice(&mut nid.szTip, "Диктор — Готов к диктовке");

        unsafe {
            if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                let _ = DestroyIcon(icon_idle);
                let _ = DestroyIcon(icon_listening);
                let _ = DestroyIcon(icon_paused);
                return Err("Не удалось добавить иконку в системный трей".into());
            }
        }

        Ok(Self {
            hwnd,
            icon_idle,
            icon_listening,
            icon_paused,
            current_state: IconState::Idle,
            installed: true,
        })
    }

    pub fn set_state(&mut self, state: IconState, hotkey_label: &str) {
        if !self.installed {
            return;
        }
        self.current_state = state;
        let (hicon, tip) = match state {
            IconState::Idle => (self.icon_idle, format!("Диктор — Нажмите {hotkey_label}")),
            IconState::Listening => (self.icon_listening, "Диктор — Идёт запись...".to_string()),
            IconState::Paused => (self.icon_paused, "Диктор — Перехват на паузе".to_string()),
        };
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP,
            hIcon: hicon,
            ..Default::default()
        };
        copy_wide_slice(&mut nid.szTip, &tip);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn show_context_menu(&self, st: &TrayMenuState<'_>) -> Option<TrayAction> {
        unsafe {
            let menu: HMENU = CreatePopupMenu().ok()?;
            let sub_history: HMENU = CreatePopupMenu().ok()?;

            if st.history.is_empty() {
                let empty_w = wide_null("(Пока пусто)");
                let _ = AppendMenuW(
                    sub_history,
                    MF_STRING | MF_GRAYED,
                    0,
                    PCWSTR(empty_w.as_ptr()),
                );
            } else {
                for (idx, item) in st.history.iter().enumerate().take(10) {
                    let preview = truncate_preview(&item.text, 52);
                    let label_w = wide_null(&preview);
                    let _ = AppendMenuW(
                        sub_history,
                        MF_STRING,
                        CMD_HISTORY_BASE + idx,
                        PCWSTR(label_w.as_ptr()),
                    );
                }
            }

            let open_w = wide_null("Настройки...");
            let import_w = wide_null("Распознать аудиофайл…");
            let hist_w = wide_null("Последние фразы (копировать)");
            let para_w = wide_null("Разбивать на абзацы (tinypar)");
            let pause_w = wide_null("Пауза перехвата");
            let recordings_w = wide_null("Открыть папку записей");
            let recovery_w = wide_null("Распознать последнюю незавершённую запись");
            let update_w = wide_null(if st.update_checking {
                "Проверка обновлений…"
            } else {
                "Проверить обновления…"
            });
            let exit_w = wide_null("Выход");

            let _ = AppendMenuW(menu, MF_STRING, CMD_OPEN_SETTINGS, PCWSTR(open_w.as_ptr()));
            let _ = AppendMenuW(menu, MF_STRING, CMD_IMPORT_AUDIO, PCWSTR(import_w.as_ptr()));
            let _ = AppendMenuW(
                menu,
                MF_POPUP,
                sub_history.0 as usize,
                PCWSTR(hist_w.as_ptr()),
            );
            if let Some(alt_label) = st.alt_copy_label {
                let alt_w = wide_null(alt_label);
                let _ = AppendMenuW(menu, MF_STRING, CMD_COPY_LAST_ALT, PCWSTR(alt_w.as_ptr()));
            }
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let para_flag = if st.auto_paragraphs {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            let _ = AppendMenuW(
                menu,
                MF_STRING | para_flag,
                CMD_TOGGLE_PARAGRAPHS,
                PCWSTR(para_w.as_ptr()),
            );
            let pause_flag = if st.paused { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(
                menu,
                MF_STRING | pause_flag,
                CMD_TOGGLE_PAUSE,
                PCWSTR(pause_w.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_OPEN_RECORDINGS,
                PCWSTR(recordings_w.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                CMD_RECOVER_RECORDING,
                PCWSTR(recovery_w.as_ptr()),
            );
            if let Some(ver) = st.pending_update_version {
                let install_w = wide_null(&format!("★ Установить обновление v{ver}…"));
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_INSTALL_UPDATE,
                    PCWSTR(install_w.as_ptr()),
                );
            }
            let upd_flags = if st.update_checking {
                MF_STRING | MF_GRAYED
            } else {
                MF_STRING
            };
            let _ = AppendMenuW(menu, upd_flags, CMD_CHECK_UPDATES, PCWSTR(update_w.as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, PCWSTR(exit_w.as_ptr()));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);

            let cmd = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                pt.x,
                pt.y,
                Some(0),
                self.hwnd,
                None,
            );
            let _ = PostMessageW(
                Some(self.hwnd),
                WM_NULL,
                Default::default(),
                Default::default(),
            );
            let _ = DestroyMenu(menu);

            let chosen = cmd.0 as usize;
            match chosen {
                CMD_OPEN_SETTINGS => Some(TrayAction::OpenSettings),
                CMD_IMPORT_AUDIO => Some(TrayAction::ImportAudio),
                CMD_TOGGLE_PARAGRAPHS => Some(TrayAction::ToggleParagraphs),
                CMD_COPY_LAST_ALT => Some(TrayAction::CopyLastAlt),
                CMD_TOGGLE_PAUSE => Some(TrayAction::TogglePause),
                CMD_OPEN_RECORDINGS => Some(TrayAction::OpenRecordings),
                CMD_RECOVER_RECORDING => Some(TrayAction::RecoverRecording),
                CMD_CHECK_UPDATES => Some(TrayAction::CheckUpdates),
                CMD_INSTALL_UPDATE => Some(TrayAction::InstallPendingUpdate),
                CMD_EXIT => Some(TrayAction::Exit),
                id if id >= CMD_HISTORY_BASE && id < CMD_HISTORY_BASE + st.history.len() => {
                    let idx = id - CMD_HISTORY_BASE;
                    if let Some(item) = st.history.get(idx) {
                        let _ = copy_text_to_clipboard(&item.text);
                    }
                    Some(TrayAction::CopyHistory(idx))
                }
                _ => None,
            }
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        if self.installed {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                ..Default::default()
            };
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
        unsafe {
            let _ = DestroyIcon(self.icon_idle);
            let _ = DestroyIcon(self.icon_listening);
            let _ = DestroyIcon(self.icon_paused);
        }
    }
}
