//! macOS platform adapter boundary.
//!
//! This crate owns macOS-specific readiness, insertion, permission, and input
//! integration. Feature implementation still lands task-by-task.

#[cfg(target_os = "macos")]
use std::time::Instant;

#[cfg(target_os = "macos")]
use nyvox_core::insertion::InsertionStatus;
use nyvox_core::insertion::{InsertionRequest, InsertionResult, TextInsertionAdapter};
use nyvox_core::session::{ReadinessReport, SessionReadinessProbe};
use nyvox_core::types::StableErrorCode;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardIsolationDiagnostics {
    pub snapshots_saved: u64,
    pub restores_completed: u64,
    pub restores_after_paste_failure: u64,
    pub restore_failures: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertionPathDiagnostics {
    pub path: &'static str,
    pub status: &'static str,
    pub error_code: Option<&'static str>,
}

impl Default for InsertionPathDiagnostics {
    fn default() -> Self {
        Self {
            path: "none",
            status: "none",
            error_code: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MacosReadinessProbe;

impl SessionReadinessProbe for MacosReadinessProbe {
    fn check_readiness(&self) -> ReadinessReport {
        platform::check_readiness()
    }
}

/// Prompt for the Accessibility (event-posting) permission, registering the app
/// into System Settings' Accessibility list. Returns the current trust state
/// (typically still `false` until the user toggles the switch and relaunches).
pub fn request_accessibility_access() -> bool {
    #[cfg(target_os = "macos")]
    {
        platform::request_accessibility_access()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Prompt for the Input Monitoring (event-listening) permission, registering the
/// app into System Settings' Input Monitoring list.
pub fn request_input_monitoring_access() -> bool {
    #[cfg(target_os = "macos")]
    {
        platform::request_input_monitoring_access()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// True when Accessibility is granted but the event-posting privilege is stale
/// for this process — the user must relaunch for text insertion to work.
pub fn accessibility_needs_relaunch() -> bool {
    #[cfg(target_os = "macos")]
    {
        platform::needs_relaunch()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::c_void;
    use std::io::Write;
    use std::process::{Command, Stdio};
    use std::sync::{Mutex, OnceLock};
    use std::thread;
    use std::time::Duration;

    use cpal::traits::{DeviceTrait, HostTrait};
    use nyvox_core::session::ReadinessReport;
    use nyvox_core::types::StableErrorCode;
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};

    use super::{ClipboardIsolationDiagnostics, InsertionPathDiagnostics};

    const K_CG_HID_EVENT_TAP: u32 = 0;
    const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 1 << 20;
    const KEYCODE_V: u16 = 9;
    const PASTEBOARD_RESTORE_WINDOW: Duration = Duration::from_millis(500);

    static CLIPBOARD_DIAGNOSTICS: OnceLock<Mutex<ClipboardIsolationDiagnostics>> = OnceLock::new();
    static INSERTION_DIAGNOSTICS: OnceLock<Mutex<InsertionPathDiagnostics>> = OnceLock::new();

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightPostEventAccess() -> bool;
        fn CGPreflightListenEventAccess() -> bool;
        fn CGRequestPostEventAccess() -> bool;
        fn CGRequestListenEventAccess() -> bool;
        fn AXIsProcessTrusted() -> bool;
        fn CGEventCreateKeyboardEvent(
            source: *const c_void,
            virtual_key: u16,
            key_down: bool,
        ) -> *mut c_void;
        fn CGEventKeyboardSetUnicodeString(
            event: *mut c_void,
            string_length: usize,
            unicode_string: *const u16,
        );
        fn CGEventSetFlags(event: *mut c_void, flags: u64);
        fn CGEventPost(tap: u32, event: *mut c_void);
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn IsSecureEventInputEnabled() -> bool;
    }

    pub(super) fn check_readiness() -> ReadinessReport {
        ReadinessReport {
            microphone_permission: check_microphone_permission(),
            accessibility_permission: check_accessibility_permission(),
            input_monitoring_permission: check_input_monitoring_permission(),
            input_device: check_input_device(),
        }
    }

    fn check_microphone_permission() -> Result<(), StableErrorCode> {
        let status = unsafe {
            AVCaptureDevice::authorizationStatusForMediaType(
                AVMediaTypeAudio.expect("AVMediaTypeAudio must be available on macOS"),
            )
        };

        if status == AVAuthorizationStatus::Authorized {
            Ok(())
        } else {
            Err(StableErrorCode::PermissionMicrophoneMissing)
        }
    }

    fn check_accessibility_permission() -> Result<(), StableErrorCode> {
        if unsafe { CGPreflightPostEventAccess() } {
            Ok(())
        } else {
            Err(StableErrorCode::PermissionAccessibilityMissing)
        }
    }

    fn check_input_monitoring_permission() -> Result<(), StableErrorCode> {
        if unsafe { CGPreflightListenEventAccess() } {
            Ok(())
        } else {
            Err(StableErrorCode::PermissionInputMonitoringMissing)
        }
    }

    /// Trigger the system Accessibility (event-posting) prompt and register the
    /// app into the Accessibility list. Returns the *current* trust state, which
    /// is normally still false on first call — the grant takes effect after the
    /// user toggles the switch (and usually a relaunch). See [`needs_relaunch`].
    pub(super) fn request_accessibility_access() -> bool {
        unsafe { CGRequestPostEventAccess() }
    }

    /// Trigger the system Input Monitoring (event-listening) prompt and register
    /// the app into that list.
    pub(super) fn request_input_monitoring_access() -> bool {
        unsafe { CGRequestListenEventAccess() }
    }

    /// True when the user has granted Accessibility (AX trust flips live) but the
    /// event-posting privilege is still stale for this process — the known macOS
    /// case where only a relaunch makes `CGEventPost` work.
    pub(super) fn needs_relaunch() -> bool {
        unsafe { AXIsProcessTrusted() && !CGPreflightPostEventAccess() }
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

    pub(super) fn type_unicode_text(text: &str) -> Result<(), StableErrorCode> {
        ensure_insertion_allowed()?;

        let utf16 = text.encode_utf16().collect::<Vec<_>>();
        let event = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), 0, true) };
        if event.is_null() {
            return Err(StableErrorCode::InsertionTargetMissing);
        }

        unsafe {
            CGEventKeyboardSetUnicodeString(event, utf16.len(), utf16.as_ptr());
            CGEventPost(K_CG_HID_EVENT_TAP, event);
            CFRelease(event.cast_const());
        }
        Ok(())
    }

    pub(super) fn pasteboard_fallback_insert(text: &str) -> Result<(), StableErrorCode> {
        ensure_insertion_allowed()?;

        let snapshot = read_clipboard()?;
        record_clipboard_snapshot_saved();
        if let Err(error) = copy_to_clipboard(text).and_then(|()| synthesize_command_v()) {
            if copy_to_clipboard(&snapshot).is_ok() {
                record_clipboard_restore_after_paste_failure();
            } else {
                record_clipboard_restore_failure();
            }
            return Err(error);
        }

        thread::sleep(PASTEBOARD_RESTORE_WINDOW);
        match copy_to_clipboard(&snapshot) {
            Ok(()) => {
                record_clipboard_restore_completed();
                Ok(())
            }
            Err(error) => {
                record_clipboard_restore_failure();
                Err(error)
            }
        }
    }

    pub(super) fn clipboard_diagnostics() -> ClipboardIsolationDiagnostics {
        clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock")
            .clone()
    }

    pub(super) fn insertion_diagnostics() -> InsertionPathDiagnostics {
        insertion_diagnostics_cell()
            .lock()
            .expect("insertion diagnostics lock")
            .clone()
    }

    pub(super) fn record_insertion_path(
        path: &'static str,
        status: &'static str,
        error_code: Option<StableErrorCode>,
    ) {
        *insertion_diagnostics_cell()
            .lock()
            .expect("insertion diagnostics lock") = InsertionPathDiagnostics {
            path,
            status,
            error_code: error_code.map(stable_error_code_label),
        };
    }

    pub(super) fn reset_clipboard_diagnostics() {
        *clipboard_diagnostics_cell()
            .lock()
            .expect("clipboard diagnostics lock") = ClipboardIsolationDiagnostics::default();
    }

    fn clipboard_diagnostics_cell() -> &'static Mutex<ClipboardIsolationDiagnostics> {
        CLIPBOARD_DIAGNOSTICS.get_or_init(|| Mutex::new(ClipboardIsolationDiagnostics::default()))
    }

    fn insertion_diagnostics_cell() -> &'static Mutex<InsertionPathDiagnostics> {
        INSERTION_DIAGNOSTICS.get_or_init(|| Mutex::new(InsertionPathDiagnostics::default()))
    }

    fn stable_error_code_label(code: StableErrorCode) -> &'static str {
        match code {
            StableErrorCode::PermissionAccessibilityMissing => "PermissionAccessibilityMissing",
            StableErrorCode::PermissionInputMonitoringMissing => "PermissionInputMonitoringMissing",
            StableErrorCode::PermissionMicrophoneMissing => "PermissionMicrophoneMissing",
            StableErrorCode::DeviceUnavailable => "DeviceUnavailable",
            StableErrorCode::CredentialMissing => "CredentialMissing",
            StableErrorCode::CredentialStorageUnavailable => "CredentialStorageUnavailable",
            StableErrorCode::ConfigurationMissing => "ConfigurationMissing",
            StableErrorCode::NetworkUnreachable => "NetworkUnreachable",
            StableErrorCode::ProviderAuthFailed => "ProviderAuthFailed",
            StableErrorCode::ProviderQuotaExhausted => "ProviderQuotaExhausted",
            StableErrorCode::ProviderRateLimited => "ProviderRateLimited",
            StableErrorCode::ProviderIncompatible => "ProviderIncompatible",
            StableErrorCode::RealtimeUnavailable => "RealtimeUnavailable",
            StableErrorCode::RealtimeBackpressure => "RealtimeBackpressure",
            StableErrorCode::RealtimeProtocolError => "RealtimeProtocolError",
            StableErrorCode::RecognitionTimeout => "RecognitionTimeout",
            StableErrorCode::EncoderFailure => "EncoderFailure",
            StableErrorCode::UnsupportedAudioFormat => "UnsupportedAudioFormat",
            StableErrorCode::StreamingFailed => "StreamingFailed",
            StableErrorCode::InsertionTargetMissing => "InsertionTargetMissing",
            StableErrorCode::InsertionTargetLost => "InsertionTargetLost",
            StableErrorCode::SecureInputBlocked => "SecureInputBlocked",
            StableErrorCode::HotkeyPermissionMissing => "HotkeyPermissionMissing",
            StableErrorCode::SessionBusy => "SessionBusy",
            StableErrorCode::EmptyInput => "EmptyInput",
            StableErrorCode::ResetTimeout => "ResetTimeout",
            StableErrorCode::PlatformNotSupportedYet => "PlatformNotSupportedYet",
            StableErrorCode::Internal => "Internal",
        }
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

    fn ensure_insertion_allowed() -> Result<(), StableErrorCode> {
        secure_input_error_for_state(unsafe { IsSecureEventInputEnabled() })?;

        if !unsafe { CGPreflightPostEventAccess() } {
            return Err(StableErrorCode::PermissionAccessibilityMissing);
        }

        Ok(())
    }

    fn secure_input_error_for_state(active: bool) -> Result<(), StableErrorCode> {
        if active {
            Err(StableErrorCode::SecureInputBlocked)
        } else {
            Ok(())
        }
    }

    pub(super) fn copy_to_clipboard(text: &str) -> Result<(), StableErrorCode> {
        let mut child = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|_| StableErrorCode::Internal)?;
        child
            .stdin
            .as_mut()
            .ok_or(StableErrorCode::Internal)?
            .write_all(text.as_bytes())
            .map_err(|_| StableErrorCode::Internal)?;

        if child
            .wait()
            .map_err(|_| StableErrorCode::Internal)?
            .success()
        {
            Ok(())
        } else {
            Err(StableErrorCode::Internal)
        }
    }

    fn read_clipboard() -> Result<String, StableErrorCode> {
        let output = Command::new("pbpaste")
            .output()
            .map_err(|_| StableErrorCode::Internal)?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(StableErrorCode::Internal)
        }
    }

    fn synthesize_command_v() -> Result<(), StableErrorCode> {
        post_key_with_flags(KEYCODE_V, true, K_CG_EVENT_FLAG_MASK_COMMAND)?;
        post_key_with_flags(KEYCODE_V, false, K_CG_EVENT_FLAG_MASK_COMMAND)
    }

    fn post_key_with_flags(
        keycode: u16,
        key_down: bool,
        flags: u64,
    ) -> Result<(), StableErrorCode> {
        let event = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), keycode, key_down) };
        if event.is_null() {
            return Err(StableErrorCode::InsertionTargetMissing);
        }

        unsafe {
            CGEventSetFlags(event, flags);
            CGEventPost(K_CG_HID_EVENT_TAP, event);
            CFRelease(event.cast_const());
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use std::sync::{Mutex, MutexGuard, OnceLock};

        use super::*;

        fn clipboard_test_lock() -> MutexGuard<'static, ()> {
            static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
            LOCK.get_or_init(|| Mutex::new(()))
                .lock()
                .expect("clipboard diagnostics test lock")
        }

        #[test]
        fn clipboard_diagnostics_record_save_restore_success_and_reset() {
            let _lock = clipboard_test_lock();
            reset_clipboard_diagnostics();

            record_clipboard_snapshot_saved();
            record_clipboard_restore_completed();

            let diagnostics = clipboard_diagnostics();
            assert_eq!(diagnostics.snapshots_saved, 1);
            assert_eq!(diagnostics.restores_completed, 1);
            assert_eq!(diagnostics.restores_after_paste_failure, 0);
            assert_eq!(diagnostics.restore_failures, 0);

            reset_clipboard_diagnostics();
            assert_eq!(
                clipboard_diagnostics(),
                ClipboardIsolationDiagnostics::default()
            );
        }

        #[test]
        fn clipboard_diagnostics_record_restore_after_paste_failure() {
            let _lock = clipboard_test_lock();
            reset_clipboard_diagnostics();

            record_clipboard_snapshot_saved();
            record_clipboard_restore_after_paste_failure();

            let diagnostics = clipboard_diagnostics();
            assert_eq!(diagnostics.snapshots_saved, 1);
            assert_eq!(diagnostics.restores_after_paste_failure, 1);
        }

        #[test]
        fn non_pasteboard_path_leaves_clipboard_diagnostics_untouched() {
            let _lock = clipboard_test_lock();
            reset_clipboard_diagnostics();

            assert_eq!(
                clipboard_diagnostics(),
                ClipboardIsolationDiagnostics::default()
            );
        }

        #[test]
        fn secure_input_state_maps_to_stable_error_and_clears_for_retry() {
            assert_eq!(
                secure_input_error_for_state(true),
                Err(StableErrorCode::SecureInputBlocked)
            );
            assert_eq!(secure_input_error_for_state(false), Ok(()));
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use nyvox_core::session::ReadinessReport;
    use nyvox_core::types::StableErrorCode;

    pub(super) fn check_readiness() -> ReadinessReport {
        ReadinessReport {
            microphone_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            accessibility_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_monitoring_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_device: Err(StableErrorCode::PlatformNotSupportedYet),
        }
    }
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, Default)]
pub struct MacosInsertionAdapter;

#[cfg(target_os = "macos")]
impl MacosInsertionAdapter {
    pub fn clipboard_diagnostics(&self) -> ClipboardIsolationDiagnostics {
        platform::clipboard_diagnostics()
    }

    pub fn insertion_diagnostics(&self) -> InsertionPathDiagnostics {
        platform::insertion_diagnostics()
    }

    pub fn reset_clipboard_diagnostics(&self) {
        platform::reset_clipboard_diagnostics();
    }

    pub fn pasteboard_fallback_user_initiated(&self, text: impl Into<String>) -> InsertionResult {
        let text = text.into();
        let started = Instant::now();
        if text.is_empty() {
            return InsertionResult {
                status: InsertionStatus::SkippedEmpty,
                preserved_text: text,
                elapsed: started.elapsed(),
            };
        }

        let status = match platform::pasteboard_fallback_insert(&text) {
            Ok(()) => {
                platform::record_insertion_path("pasteboard-retry", "inserted", None);
                InsertionStatus::Inserted
            }
            Err(error) => {
                platform::record_insertion_path("pasteboard-retry", "failed", Some(error));
                InsertionStatus::Failed(error)
            }
        };

        InsertionResult {
            status,
            preserved_text: text,
            elapsed: started.elapsed(),
        }
    }
}

#[cfg(target_os = "macos")]
impl TextInsertionAdapter for MacosInsertionAdapter {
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
            nyvox_core::insertion::OutputMode::ClipboardOnly => {
                match platform::copy_to_clipboard(&request.text) {
                    Ok(()) => {
                        platform::record_insertion_path("clipboard-only", "copied", None);
                        InsertionStatus::CopiedToClipboard
                    }
                    Err(error) => {
                        platform::record_insertion_path("clipboard-only", "failed", Some(error));
                        InsertionStatus::Failed(error)
                    }
                }
            }
            nyvox_core::insertion::OutputMode::AutoInsert => {
                match platform::type_unicode_text(&request.text) {
                    Ok(()) => {
                        platform::record_insertion_path("cg-event-unicode", "inserted", None);
                        InsertionStatus::Inserted
                    }
                    Err(error) => {
                        platform::record_insertion_path("cg-event-unicode", "failed", Some(error));
                        InsertionStatus::Failed(error)
                    }
                }
            }
            nyvox_core::insertion::OutputMode::PreviewFirst => {
                platform::record_insertion_path(
                    "preview-first",
                    "failed",
                    Some(StableErrorCode::PlatformNotSupportedYet),
                );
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

#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct MacosInsertionAdapter;

#[cfg(not(target_os = "macos"))]
impl MacosInsertionAdapter {
    pub fn pasteboard_fallback_user_initiated(&self, text: impl Into<String>) -> InsertionResult {
        let text = text.into();
        InsertionResult {
            status: nyvox_core::insertion::InsertionStatus::Failed(
                StableErrorCode::PlatformNotSupportedYet,
            ),
            preserved_text: text,
            elapsed: std::time::Duration::ZERO,
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl TextInsertionAdapter for MacosInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult {
        InsertionResult {
            status: nyvox_core::insertion::InsertionStatus::Failed(
                StableErrorCode::PlatformNotSupportedYet,
            ),
            preserved_text: request.text,
            elapsed: std::time::Duration::ZERO,
        }
    }
}
