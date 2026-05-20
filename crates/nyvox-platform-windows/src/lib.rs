//! Windows platform adapter boundary.
//!
//! This crate owns Windows-specific readiness and text insertion behavior. The
//! Tauri shell selects it through a small facade so core stays platform-neutral.

use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait};
use nyvox_core::insertion::{
    InsertionRequest, InsertionResult, InsertionStatus, OutputMode, TextInsertionAdapter,
};
use nyvox_core::session::{ReadinessReport, SessionReadinessProbe};
use nyvox_core::types::StableErrorCode;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardIsolationDiagnostics {
    pub snapshots_saved: u64,
    pub restores_completed: u64,
    pub restores_after_paste_failure: u64,
    pub restore_failures: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowsNativeInsertionDiagnostics {
    pub available: bool,
    pub backend: &'static str,
    pub clipboard_free_auto_insert: bool,
    pub remediation: &'static str,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsReadinessProbe;

impl SessionReadinessProbe for WindowsReadinessProbe {
    fn check_readiness(&self) -> ReadinessReport {
        platform::check_readiness()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsInsertionAdapter;

impl WindowsInsertionAdapter {
    pub fn clipboard_diagnostics(&self) -> ClipboardIsolationDiagnostics {
        platform::clipboard_diagnostics()
    }

    pub fn reset_clipboard_diagnostics(&self) {
        platform::reset_clipboard_diagnostics();
    }

    pub fn native_insertion_diagnostics(&self) -> WindowsNativeInsertionDiagnostics {
        platform::native_insertion_diagnostics()
    }

    pub fn clipboard_fallback_user_initiated(&self, text: impl Into<String>) -> InsertionResult {
        let text = text.into();
        let started = Instant::now();
        if text.is_empty() {
            return InsertionResult {
                status: InsertionStatus::SkippedEmpty,
                preserved_text: text,
                elapsed: started.elapsed(),
            };
        }

        let status = match platform::clipboard_paste_insert(&text) {
            Ok(()) => InsertionStatus::Inserted,
            Err(error) => InsertionStatus::Failed(error),
        };

        InsertionResult {
            status,
            preserved_text: text,
            elapsed: started.elapsed(),
        }
    }
}

impl TextInsertionAdapter for WindowsInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult {
        let started = Instant::now();
        if request.text.is_empty() {
            return InsertionResult {
                status: InsertionStatus::SkippedEmpty,
                preserved_text: request.text,
                elapsed: started.elapsed(),
            };
        }

        let status = match request.output_mode {
            OutputMode::ClipboardOnly => match platform::copy_to_clipboard(&request.text) {
                Ok(()) => InsertionStatus::CopiedToClipboard,
                Err(error) => InsertionStatus::Failed(error),
            },
            OutputMode::AutoInsert => match platform::text_input_insert(&request.text) {
                Ok(()) => InsertionStatus::Inserted,
                Err(error) => InsertionStatus::Failed(error),
            },
            OutputMode::PreviewFirst => {
                InsertionStatus::Failed(StableErrorCode::PlatformNotSupportedYet)
            }
        };

        InsertionResult {
            status,
            preserved_text: request.text,
            elapsed: started.elapsed(),
        }
    }
}

fn check_input_device() -> Result<(), StableErrorCode> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or(StableErrorCode::DeviceUnavailable)?;

    device
        .default_input_config()
        .map(|_| ())
        .map_err(|_| StableErrorCode::DeviceUnavailable)
}

#[cfg(target_os = "windows")]
mod platform {
    use std::ptr::copy_nonoverlapping;
    use std::sync::{Mutex, OnceLock};
    use std::thread;

    use nyvox_core::session::ReadinessReport;
    use nyvox_core::types::StableErrorCode;
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
        OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
        VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_RETURN, VK_TAB, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    use super::{check_input_device, ClipboardIsolationDiagnostics};

    const CLIPBOARD_RESTORE_WINDOW: std::time::Duration = std::time::Duration::from_millis(500);
    const CF_UNICODETEXT: u32 = 13;
    static CLIPBOARD_DIAGNOSTICS: OnceLock<Mutex<ClipboardIsolationDiagnostics>> = OnceLock::new();

    pub(super) fn check_readiness() -> ReadinessReport {
        let input_device = check_input_device();
        ReadinessReport {
            microphone_permission: input_device,
            accessibility_permission: check_foreground_insertion_target(),
            input_monitoring_permission: Ok(()),
            input_device,
        }
    }

    pub(super) fn clipboard_paste_insert(text: &str) -> Result<(), StableErrorCode> {
        check_foreground_insertion_target()?;

        let snapshot = read_clipboard_text().ok();
        if snapshot.is_some() {
            record_clipboard_snapshot_saved();
        }

        if let Err(error) = copy_to_clipboard(text).and_then(|()| synthesize_ctrl_v()) {
            if let Some(snapshot) = snapshot {
                if copy_to_clipboard(&snapshot).is_ok() {
                    record_clipboard_restore_after_paste_failure();
                } else {
                    record_clipboard_restore_failure();
                }
            }
            return Err(error);
        }

        if let Some(snapshot) = snapshot {
            thread::sleep(CLIPBOARD_RESTORE_WINDOW);
            match copy_to_clipboard(&snapshot) {
                Ok(()) => record_clipboard_restore_completed(),
                Err(error) => {
                    record_clipboard_restore_failure();
                    return Err(error);
                }
            }
        }

        Ok(())
    }

    pub(super) fn text_input_insert(text: &str) -> Result<(), StableErrorCode> {
        check_foreground_insertion_target()?;
        send_text_like_autohotkey(text)
    }

    pub(super) fn native_insertion_diagnostics() -> super::WindowsNativeInsertionDiagnostics {
        super::WindowsNativeInsertionDiagnostics {
            available: check_foreground_insertion_target().is_ok(),
            backend: "sendinput-unicode",
            clipboard_free_auto_insert: true,
            remediation: "focus-writable-text-target",
        }
    }

    pub(super) fn copy_to_clipboard(text: &str) -> Result<(), StableErrorCode> {
        let _clipboard = ClipboardGuard::open()?;
        unsafe {
            EmptyClipboard().map_err(|_| StableErrorCode::Internal)?;

            let mut utf16 = text.encode_utf16().collect::<Vec<_>>();
            utf16.push(0);
            let bytes = utf16.len() * std::mem::size_of::<u16>();
            let handle =
                GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|_| StableErrorCode::Internal)?;
            let ptr = GlobalLock(handle);
            if ptr.is_null() {
                return Err(StableErrorCode::Internal);
            }
            copy_nonoverlapping(utf16.as_ptr().cast::<u8>(), ptr.cast::<u8>(), bytes);
            let _ = GlobalUnlock(handle);

            match SetClipboardData(CF_UNICODETEXT, Some(HANDLE(handle.0))) {
                Ok(_) => Ok(()),
                Err(_) => Err(StableErrorCode::Internal),
            }
        }
    }

    pub(super) fn clipboard_diagnostics() -> ClipboardIsolationDiagnostics {
        clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock")
            .clone()
    }

    pub(super) fn reset_clipboard_diagnostics() {
        *clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock") = ClipboardIsolationDiagnostics::default();
    }

    fn check_foreground_insertion_target() -> Result<(), StableErrorCode> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd == HWND::default() {
            Err(StableErrorCode::InsertionTargetMissing)
        } else {
            Ok(())
        }
    }

    fn read_clipboard_text() -> Result<String, StableErrorCode> {
        if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }.is_err() {
            return Ok(String::new());
        }
        let _clipboard = ClipboardGuard::open()?;
        unsafe {
            let handle = GetClipboardData(CF_UNICODETEXT).map_err(|_| StableErrorCode::Internal)?;
            let hglobal = HGLOBAL(handle.0);
            let size = GlobalSize(hglobal);
            if size == 0 {
                return Ok(String::new());
            }
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return Err(StableErrorCode::Internal);
            }
            let len = size / std::mem::size_of::<u16>();
            let slice = std::slice::from_raw_parts(ptr, len);
            let nul = slice.iter().position(|c| *c == 0).unwrap_or(slice.len());
            let value = String::from_utf16_lossy(&slice[..nul]);
            let _ = GlobalUnlock(hglobal);
            Ok(value)
        }
    }

    fn synthesize_ctrl_v() -> Result<(), StableErrorCode> {
        let mut inputs = [
            key_input(VK_CONTROL, false),
            key_input(VK_V, false),
            key_input(VK_V, true),
            key_input(VK_CONTROL, true),
        ];
        let sent = unsafe { SendInput(&mut inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent == inputs.len() as u32 {
            Ok(())
        } else {
            Err(StableErrorCode::InsertionTargetLost)
        }
    }

    fn send_text_like_autohotkey(text: &str) -> Result<(), StableErrorCode> {
        const MAX_INPUTS_PER_SEND: usize = 4000;
        let mut inputs = Vec::new();
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        let _ = chars.next();
                    }
                    push_key_inputs(&mut inputs, VK_RETURN);
                }
                '\n' => push_key_inputs(&mut inputs, VK_RETURN),
                '\t' => push_key_inputs(&mut inputs, VK_TAB),
                '\u{8}' => push_key_inputs(&mut inputs, VK_BACK),
                _ => {
                    let mut utf16 = [0u16; 2];
                    for unit in ch.encode_utf16(&mut utf16) {
                        push_unicode_inputs(&mut inputs, *unit);
                    }
                }
            }

            if inputs.len() >= MAX_INPUTS_PER_SEND {
                send_input_batch(&mut inputs)?;
            }
        }
        send_input_batch(&mut inputs)
    }

    fn push_unicode_inputs(inputs: &mut Vec<INPUT>, unit: u16) {
        inputs.push(unicode_input(unit, false));
        inputs.push(unicode_input(unit, true));
    }

    fn push_key_inputs(inputs: &mut Vec<INPUT>, key: VIRTUAL_KEY) {
        inputs.push(key_input(key, false));
        inputs.push(key_input(key, true));
    }

    fn send_input_batch(inputs: &mut Vec<INPUT>) -> Result<(), StableErrorCode> {
        if inputs.is_empty() {
            return Ok(());
        }
        let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
        let expected = inputs.len() as u32;
        inputs.clear();
        if sent == expected {
            Ok(())
        } else {
            Err(StableErrorCode::InsertionTargetLost)
        }
    }

    fn key_input(key: VIRTUAL_KEY, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    wScan: 0,
                    dwFlags: if key_up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn unicode_input(unit: u16, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(0),
                    wScan: unit,
                    dwFlags: if key_up {
                        KEYEVENTF_UNICODE | KEYEVENTF_KEYUP
                    } else {
                        KEYEVENTF_UNICODE
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn clipboard_diagnostics_cell() -> &'static Mutex<ClipboardIsolationDiagnostics> {
        CLIPBOARD_DIAGNOSTICS.get_or_init(|| Mutex::new(ClipboardIsolationDiagnostics::default()))
    }

    fn record_clipboard_snapshot_saved() {
        clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock")
            .snapshots_saved += 1;
    }

    fn record_clipboard_restore_completed() {
        clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock")
            .restores_completed += 1;
    }

    fn record_clipboard_restore_after_paste_failure() {
        clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock")
            .restores_after_paste_failure += 1;
    }

    fn record_clipboard_restore_failure() {
        clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock")
            .restore_failures += 1;
    }

    struct ClipboardGuard;

    impl ClipboardGuard {
        fn open() -> Result<Self, StableErrorCode> {
            let opened = unsafe { OpenClipboard(Some(HWND::default())) };
            if opened.is_ok() {
                Ok(Self)
            } else {
                Err(StableErrorCode::Internal)
            }
        }
    }

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            let _ = unsafe { CloseClipboard() };
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use std::sync::{Mutex, OnceLock};

    use nyvox_core::session::ReadinessReport;
    use nyvox_core::types::StableErrorCode;

    use super::{check_input_device, ClipboardIsolationDiagnostics};

    static CLIPBOARD_DIAGNOSTICS: OnceLock<Mutex<ClipboardIsolationDiagnostics>> = OnceLock::new();

    pub(super) fn check_readiness() -> ReadinessReport {
        ReadinessReport {
            microphone_permission: check_input_device(),
            accessibility_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_monitoring_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_device: check_input_device(),
        }
    }

    pub(super) fn clipboard_paste_insert(_text: &str) -> Result<(), StableErrorCode> {
        Err(StableErrorCode::PlatformNotSupportedYet)
    }

    pub(super) fn text_input_insert(_text: &str) -> Result<(), StableErrorCode> {
        Err(StableErrorCode::PlatformNotSupportedYet)
    }

    pub(super) fn native_insertion_diagnostics() -> super::WindowsNativeInsertionDiagnostics {
        super::WindowsNativeInsertionDiagnostics {
            backend: "unsupported-platform",
            remediation: "unsupported-platform",
            ..super::WindowsNativeInsertionDiagnostics::default()
        }
    }

    pub(super) fn copy_to_clipboard(_text: &str) -> Result<(), StableErrorCode> {
        Err(StableErrorCode::PlatformNotSupportedYet)
    }

    pub(super) fn clipboard_diagnostics() -> ClipboardIsolationDiagnostics {
        clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock")
            .clone()
    }

    pub(super) fn reset_clipboard_diagnostics() {
        *clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock") = ClipboardIsolationDiagnostics::default();
    }

    fn clipboard_diagnostics_cell() -> &'static Mutex<ClipboardIsolationDiagnostics> {
        CLIPBOARD_DIAGNOSTICS.get_or_init(|| Mutex::new(ClipboardIsolationDiagnostics::default()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_is_skipped_and_preserved() {
        let adapter = WindowsInsertionAdapter;

        let result = adapter.insert_text(InsertionRequest {
            text: String::new(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(result.status, InsertionStatus::SkippedEmpty);
        assert_eq!(result.preserved_text, "");
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn non_windows_stub_preserves_text_with_stable_error() {
        let adapter = WindowsInsertionAdapter;

        let result = adapter.insert_text(InsertionRequest {
            text: "final text".to_owned(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(
            result.status,
            InsertionStatus::Failed(StableErrorCode::PlatformNotSupportedYet)
        );
        assert_eq!(result.preserved_text, "final text");
    }

    #[test]
    fn clipboard_diagnostics_start_empty_and_reset() {
        let adapter = WindowsInsertionAdapter;
        adapter.reset_clipboard_diagnostics();
        assert_eq!(
            adapter.clipboard_diagnostics(),
            ClipboardIsolationDiagnostics::default()
        );
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn non_windows_auto_insert_does_not_touch_clipboard_diagnostics() {
        let adapter = WindowsInsertionAdapter;
        adapter.reset_clipboard_diagnostics();

        let result = adapter.insert_text(InsertionRequest {
            text: "final text".to_owned(),
            output_mode: OutputMode::AutoInsert,
        });

        assert_eq!(
            result.status,
            InsertionStatus::Failed(StableErrorCode::PlatformNotSupportedYet)
        );
        assert_eq!(
            adapter.clipboard_diagnostics(),
            ClipboardIsolationDiagnostics::default()
        );
    }

    // Asserts the Windows native backend's behavior; the non-Windows stub reports
    // an unsupported backend, so only run this on Windows.
    #[cfg(target_os = "windows")]
    #[test]
    fn native_insertion_diagnostics_declares_auto_insert_clipboard_free() {
        let adapter = WindowsInsertionAdapter;
        assert!(
            adapter
                .native_insertion_diagnostics()
                .clipboard_free_auto_insert
        );
    }
}
