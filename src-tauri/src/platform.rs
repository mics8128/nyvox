use nyvox_core::insertion::InsertionResult;
use nyvox_core::session::ReadinessReport;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use nyvox_core::types::StableErrorCode;

#[cfg(target_os = "macos")]
pub use nyvox_platform_macos::MacosInsertionAdapter as PlatformInsertionAdapter;
#[cfg(target_os = "windows")]
pub use nyvox_platform_windows::WindowsInsertionAdapter as PlatformInsertionAdapter;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[derive(Clone, Copy, Debug, Default)]
pub struct PlatformInsertionAdapter;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl nyvox_core::insertion::TextInsertionAdapter for PlatformInsertionAdapter {
    fn insert_text(
        &self,
        request: nyvox_core::insertion::InsertionRequest,
    ) -> nyvox_core::insertion::InsertionResult {
        nyvox_core::insertion::InsertionResult {
            status: nyvox_core::insertion::InsertionStatus::Failed(
                StableErrorCode::PlatformNotSupportedYet,
            ),
            preserved_text: request.text,
            elapsed: std::time::Duration::ZERO,
        }
    }
}

pub fn check_readiness() -> ReadinessReport {
    #[cfg(target_os = "macos")]
    {
        use nyvox_core::session::SessionReadinessProbe;
        return nyvox_platform_macos::MacosReadinessProbe.check_readiness();
    }
    #[cfg(target_os = "windows")]
    {
        use nyvox_core::session::SessionReadinessProbe;
        return nyvox_platform_windows::WindowsReadinessProbe.check_readiness();
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        ReadinessReport {
            microphone_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            accessibility_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_monitoring_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_device: Err(StableErrorCode::PlatformNotSupportedYet),
        }
    }
}

pub fn request_permission(kind: &str) {
    #[cfg(target_os = "macos")]
    {
        match kind {
            "accessibility" => {
                nyvox_platform_macos::request_accessibility_access();
            }
            "input-monitoring" => {
                nyvox_platform_macos::request_input_monitoring_access();
            }
            _ => {}
        }
        if let Some(url) = privacy_pane_url(kind) {
            let _ = std::process::Command::new("open").arg(url).spawn();
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(uri) = privacy_pane_url(kind) {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", uri])
                .spawn();
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = kind;
    }
}

pub fn privacy_pane_url(kind: &str) -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    {
        return match kind {
            "accessibility" => Some(
                "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
            ),
            "input-monitoring" => {
                Some("x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent")
            }
            "microphone" => {
                Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
            }
            _ => None,
        };
    }

    #[cfg(target_os = "windows")]
    {
        return match kind {
            "microphone" => Some("ms-settings:privacy-microphone"),
            "accessibility" => Some("ms-settings:easeofaccess-keyboard"),
            "input-monitoring" => Some("ms-settings:privacy"),
            _ => None,
        };
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = kind;
        None
    }
}

pub fn accessibility_needs_relaunch() -> bool {
    #[cfg(target_os = "macos")]
    {
        nyvox_platform_macos::accessibility_needs_relaunch()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

pub fn retry_insertion(text: String) -> InsertionResult {
    #[cfg(target_os = "macos")]
    {
        let adapter = PlatformInsertionAdapter;
        return adapter.pasteboard_fallback_user_initiated(text);
    }
    #[cfg(target_os = "windows")]
    {
        let adapter = PlatformInsertionAdapter;
        return adapter.clipboard_fallback_user_initiated(text);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        InsertionResult {
            status: nyvox_core::insertion::InsertionStatus::Failed(
                StableErrorCode::PlatformNotSupportedYet,
            ),
            preserved_text: text,
            elapsed: std::time::Duration::ZERO,
        }
    }
}

pub fn platform_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(target_os = "windows")]
    {
        "windows"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        "unsupported"
    }
}

pub fn credential_store_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "macOS Keychain"
    }
    #[cfg(target_os = "windows")]
    {
        "Windows Credential Store"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        "platform credential store"
    }
}

pub fn credential_source_label(debug_build: bool) -> &'static str {
    if debug_build {
        "development-file"
    } else {
        #[cfg(target_os = "macos")]
        {
            "keychain"
        }
        #[cfg(target_os = "windows")]
        {
            "credential-store"
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            "credential-store"
        }
    }
}

pub fn diagnostics_labels() -> (&'static str, &'static str) {
    #[cfg(target_os = "macos")]
    {
        ("Accessibility", "Input monitoring")
    }
    #[cfg(target_os = "windows")]
    {
        ("Text insertion", "Global hotkey")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        ("Text insertion", "Hotkey")
    }
}

#[cfg(target_os = "windows")]
pub fn windows_native_insertion_diagnostics(
) -> nyvox_platform_windows::WindowsNativeInsertionDiagnostics {
    nyvox_platform_windows::WindowsInsertionAdapter.native_insertion_diagnostics()
}

#[cfg(not(target_os = "windows"))]
#[derive(Clone, Debug, Default)]
pub struct WindowsNativeInsertionDiagnostics {
    pub available: bool,
    pub backend: &'static str,
    pub clipboard_free_auto_insert: bool,
    pub remediation: &'static str,
}

#[cfg(not(target_os = "windows"))]
pub fn windows_native_insertion_diagnostics() -> WindowsNativeInsertionDiagnostics {
    WindowsNativeInsertionDiagnostics {
        backend: "unsupported-platform",
        remediation: "unsupported-platform",
        ..WindowsNativeInsertionDiagnostics::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_relaunch_check_is_false_off_macos() {
        #[cfg(not(target_os = "macos"))]
        assert!(!accessibility_needs_relaunch());
    }

    #[test]
    fn credential_store_label_is_non_empty() {
        assert!(!credential_store_label().is_empty());
    }
}
