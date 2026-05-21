#[cfg(target_os = "macos")]
mod imp {
    use nyvox_core::insertion::InsertionResult;
    use nyvox_core::session::{ReadinessReport, SessionReadinessProbe};

    pub use nyvox_platform_macos::MacosInsertionAdapter as PlatformInsertionAdapter;

    #[derive(Clone, Debug, Default)]
    pub struct ClipboardDiagnostics {
        pub snapshots_saved: u64,
        pub restores_completed: u64,
    }

    #[derive(Clone, Debug, Default)]
    pub struct WindowsNativeInsertionDiagnostics {
        pub available: bool,
        pub backend: &'static str,
        pub clipboard_free_auto_insert: bool,
        pub remediation: &'static str,
    }

    pub fn check_readiness() -> ReadinessReport {
        nyvox_platform_macos::MacosReadinessProbe.check_readiness()
    }

    pub fn request_permission(kind: &str) {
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

    pub fn privacy_pane_url(kind: &str) -> Option<&'static str> {
        match kind {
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
        }
    }

    pub fn accessibility_needs_relaunch() -> bool {
        nyvox_platform_macos::accessibility_needs_relaunch()
    }

    pub fn retry_insertion(text: String) -> InsertionResult {
        PlatformInsertionAdapter.pasteboard_fallback_user_initiated(text)
    }

    pub fn platform_label() -> &'static str {
        "macos"
    }

    /// Make the HUD window float over other apps' full-screen Spaces. tao's
    /// visible-on-all-workspaces sets canJoinAllSpaces but not fullScreenAuxiliary,
    /// so a maximized/full-screen window would otherwise hide the HUD.
    pub fn configure_hud_overlay(ns_window: *mut std::ffi::c_void) {
        use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};
        if ns_window.is_null() {
            return;
        }
        // SAFETY: `ns_window` is the live NSWindow pointer Tauri vends for the HUD.
        let window: &NSWindow = unsafe { &*ns_window.cast::<NSWindow>() };
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary,
        );
        // Raise above other apps' full-screen content. The default always-on-top
        // (floating, level 3) does not beat a full-screen app, so use the
        // screen-saver level (1000, NSScreenSaverWindowLevel).
        window.setLevel(1000);
    }

    pub fn credential_store_label() -> &'static str {
        "macOS Keychain"
    }

    pub fn credential_source_label(debug_build: bool) -> &'static str {
        if debug_build {
            "development-file"
        } else {
            "keychain"
        }
    }

    pub fn diagnostics_labels() -> (&'static str, &'static str) {
        ("Accessibility", "Input monitoring")
    }

    pub fn desktop_integration_available() -> bool {
        true
    }

    pub fn enter_background_presence(app: &tauri::AppHandle) {
        let _ = app.set_dock_visibility(false);
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }

    pub fn enter_foreground_presence(app: &tauri::AppHandle) {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        let _ = app.set_dock_visibility(true);
    }

    pub fn launch_at_login_enabled(app: &tauri::AppHandle) -> Result<bool, String> {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch()
            .is_enabled()
            .map_err(|error| error.to_string())
    }

    pub fn set_launch_at_login(app: &tauri::AppHandle, enabled: bool) -> Result<(), String> {
        use tauri_plugin_autostart::ManagerExt;
        if enabled {
            app.autolaunch().enable()
        } else {
            app.autolaunch().disable()
        }
        .map_err(|error| error.to_string())
    }

    pub fn native_insertion_diagnostics_available() -> bool {
        false
    }

    pub fn insertion_path_diagnostics_available() -> bool {
        true
    }

    pub fn play_feedback(sound: &str) {
        let file = match sound {
            "start" => "/System/Library/Sounds/Tink.aiff",
            "stop" => "/System/Library/Sounds/Pop.aiff",
            _ => return,
        };
        std::thread::spawn(move || {
            let _ = std::process::Command::new("/usr/bin/afplay")
                .arg(file)
                .status();
        });
    }

    pub fn hotkey_label_style() -> &'static str {
        "macos"
    }

    pub fn display_hotkey_label(binding: &str) -> String {
        super::display_hotkey_label_with_style(binding, hotkey_label_style())
    }

    pub fn clipboard_diagnostics() -> ClipboardDiagnostics {
        let d = PlatformInsertionAdapter.clipboard_diagnostics();
        ClipboardDiagnostics {
            snapshots_saved: d.snapshots_saved,
            restores_completed: d.restores_completed,
        }
    }

    pub fn last_insertion_path() -> &'static str {
        PlatformInsertionAdapter.insertion_diagnostics().path
    }

    pub fn last_insertion_status() -> &'static str {
        PlatformInsertionAdapter.insertion_diagnostics().status
    }

    pub fn last_insertion_error_code() -> Option<&'static str> {
        PlatformInsertionAdapter.insertion_diagnostics().error_code
    }

    pub fn windows_native_insertion_diagnostics() -> WindowsNativeInsertionDiagnostics {
        WindowsNativeInsertionDiagnostics {
            backend: "unsupported-platform",
            remediation: "unsupported-platform",
            ..WindowsNativeInsertionDiagnostics::default()
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use nyvox_core::insertion::InsertionResult;
    use nyvox_core::session::{ReadinessReport, SessionReadinessProbe};

    pub use nyvox_platform_windows::WindowsInsertionAdapter as PlatformInsertionAdapter;
    pub use nyvox_platform_windows::WindowsNativeInsertionDiagnostics;

    #[derive(Clone, Debug, Default)]
    pub struct ClipboardDiagnostics {
        pub snapshots_saved: u64,
        pub restores_completed: u64,
    }

    pub fn check_readiness() -> ReadinessReport {
        nyvox_platform_windows::WindowsReadinessProbe.check_readiness()
    }

    pub fn request_permission(kind: &str) {
        if let Some(uri) = privacy_pane_url(kind) {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", uri])
                .spawn();
        }
    }

    pub fn privacy_pane_url(kind: &str) -> Option<&'static str> {
        match kind {
            "microphone" => Some("ms-settings:privacy-microphone"),
            "accessibility" => Some("ms-settings:easeofaccess-keyboard"),
            "input-monitoring" => Some("ms-settings:privacy"),
            _ => None,
        }
    }

    pub fn accessibility_needs_relaunch() -> bool {
        false
    }

    pub fn retry_insertion(text: String) -> InsertionResult {
        PlatformInsertionAdapter.clipboard_fallback_user_initiated(text)
    }

    pub fn platform_label() -> &'static str {
        "windows"
    }

    pub fn configure_hud_overlay(_ns_window: *mut std::ffi::c_void) {}

    pub fn credential_store_label() -> &'static str {
        "Windows Credential Store"
    }

    pub fn credential_source_label(debug_build: bool) -> &'static str {
        if debug_build {
            "development-file"
        } else {
            "credential-store"
        }
    }

    pub fn diagnostics_labels() -> (&'static str, &'static str) {
        ("Text insertion", "Global hotkey")
    }

    pub fn desktop_integration_available() -> bool {
        false
    }

    pub fn enter_background_presence(_app: &tauri::AppHandle) {}

    pub fn enter_foreground_presence(_app: &tauri::AppHandle) {}

    pub fn launch_at_login_enabled(app: &tauri::AppHandle) -> Result<bool, String> {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch()
            .is_enabled()
            .map_err(|error| error.to_string())
    }

    pub fn set_launch_at_login(app: &tauri::AppHandle, enabled: bool) -> Result<(), String> {
        use tauri_plugin_autostart::ManagerExt;
        if enabled {
            app.autolaunch().enable()
        } else {
            app.autolaunch().disable()
        }
        .map_err(|error| error.to_string())
    }

    pub fn native_insertion_diagnostics_available() -> bool {
        true
    }

    pub fn insertion_path_diagnostics_available() -> bool {
        false
    }

    pub fn play_feedback(_sound: &str) {}

    pub fn hotkey_label_style() -> &'static str {
        "windows"
    }

    pub fn display_hotkey_label(binding: &str) -> String {
        super::display_hotkey_label_with_style(binding, hotkey_label_style())
    }

    pub fn clipboard_diagnostics() -> ClipboardDiagnostics {
        let d = PlatformInsertionAdapter.clipboard_diagnostics();
        ClipboardDiagnostics {
            snapshots_saved: d.snapshots_saved,
            restores_completed: d.restores_completed,
        }
    }

    pub fn last_insertion_path() -> &'static str {
        "windows-native"
    }

    pub fn last_insertion_status() -> &'static str {
        "unknown"
    }

    pub fn last_insertion_error_code() -> Option<&'static str> {
        None
    }

    pub fn windows_native_insertion_diagnostics() -> WindowsNativeInsertionDiagnostics {
        PlatformInsertionAdapter.native_insertion_diagnostics()
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use nyvox_core::insertion::{
        InsertionRequest, InsertionResult, InsertionStatus, TextInsertionAdapter,
    };
    use nyvox_core::session::ReadinessReport;
    use nyvox_core::types::StableErrorCode;

    #[derive(Clone, Copy, Debug, Default)]
    pub struct PlatformInsertionAdapter;

    impl TextInsertionAdapter for PlatformInsertionAdapter {
        fn insert_text(&self, request: InsertionRequest) -> InsertionResult {
            InsertionResult {
                status: InsertionStatus::Failed(StableErrorCode::PlatformNotSupportedYet),
                preserved_text: request.text,
                elapsed: std::time::Duration::ZERO,
            }
        }
    }

    #[derive(Clone, Debug, Default)]
    pub struct ClipboardDiagnostics {
        pub snapshots_saved: u64,
        pub restores_completed: u64,
    }

    #[derive(Clone, Debug, Default)]
    pub struct WindowsNativeInsertionDiagnostics {
        pub available: bool,
        pub backend: &'static str,
        pub clipboard_free_auto_insert: bool,
        pub remediation: &'static str,
    }

    pub fn check_readiness() -> ReadinessReport {
        ReadinessReport {
            microphone_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            accessibility_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_monitoring_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_device: Err(StableErrorCode::PlatformNotSupportedYet),
        }
    }

    pub fn request_permission(_kind: &str) {}

    pub fn privacy_pane_url(_kind: &str) -> Option<&'static str> {
        None
    }

    pub fn accessibility_needs_relaunch() -> bool {
        false
    }

    pub fn retry_insertion(text: String) -> InsertionResult {
        InsertionResult {
            status: InsertionStatus::Failed(StableErrorCode::PlatformNotSupportedYet),
            preserved_text: text,
            elapsed: std::time::Duration::ZERO,
        }
    }

    pub fn platform_label() -> &'static str {
        "unsupported"
    }

    pub fn configure_hud_overlay(_ns_window: *mut std::ffi::c_void) {}

    pub fn credential_store_label() -> &'static str {
        "platform credential store"
    }

    pub fn credential_source_label(_debug_build: bool) -> &'static str {
        "credential-store"
    }

    pub fn diagnostics_labels() -> (&'static str, &'static str) {
        ("Text insertion", "Hotkey")
    }

    pub fn desktop_integration_available() -> bool {
        false
    }

    pub fn enter_background_presence(_app: &tauri::AppHandle) {}

    pub fn enter_foreground_presence(_app: &tauri::AppHandle) {}

    pub fn launch_at_login_enabled(_app: &tauri::AppHandle) -> Result<bool, String> {
        Ok(false)
    }

    pub fn set_launch_at_login(_app: &tauri::AppHandle, _enabled: bool) -> Result<(), String> {
        Err("autostart-unavailable".to_owned())
    }

    pub fn native_insertion_diagnostics_available() -> bool {
        false
    }

    pub fn insertion_path_diagnostics_available() -> bool {
        false
    }

    pub fn play_feedback(_sound: &str) {}

    pub fn hotkey_label_style() -> &'static str {
        "generic"
    }

    pub fn display_hotkey_label(binding: &str) -> String {
        super::display_hotkey_label_with_style(binding, hotkey_label_style())
    }

    pub fn clipboard_diagnostics() -> ClipboardDiagnostics {
        ClipboardDiagnostics::default()
    }

    pub fn last_insertion_path() -> &'static str {
        "unsupported-platform"
    }

    pub fn last_insertion_status() -> &'static str {
        "unknown"
    }

    pub fn last_insertion_error_code() -> Option<&'static str> {
        None
    }

    pub fn windows_native_insertion_diagnostics() -> WindowsNativeInsertionDiagnostics {
        WindowsNativeInsertionDiagnostics {
            backend: "unsupported-platform",
            remediation: "unsupported-platform",
            ..WindowsNativeInsertionDiagnostics::default()
        }
    }
}

#[allow(unused_imports)]
pub use imp::{
    accessibility_needs_relaunch, check_readiness, clipboard_diagnostics, configure_hud_overlay,
    credential_source_label, credential_store_label, desktop_integration_available, diagnostics_labels,
    display_hotkey_label, enter_background_presence, enter_foreground_presence, hotkey_label_style,
    insertion_path_diagnostics_available, last_insertion_error_code, last_insertion_path,
    last_insertion_status, launch_at_login_enabled, native_insertion_diagnostics_available,
    platform_label, play_feedback, privacy_pane_url, request_permission, retry_insertion,
    set_launch_at_login, windows_native_insertion_diagnostics, ClipboardDiagnostics,
    PlatformInsertionAdapter, WindowsNativeInsertionDiagnostics,
};

fn display_hotkey_label_with_style(binding: &str, style: &str) -> String {
    binding
        .split('+')
        .map(|part| display_hotkey_part(part.trim(), style))
        .collect::<Vec<_>>()
        .join("+")
}

fn display_hotkey_part(part: &str, style: &str) -> String {
    match (style, part) {
        ("macos", "CmdOrCtrl") | ("macos", "Super") => "Command".to_owned(),
        ("macos", "LSuper") => "左 Command".to_owned(),
        ("macos", "RSuper") => "右 Command".to_owned(),
        ("macos", "Alt") => "Option".to_owned(),
        ("macos", "LAlt") => "左 Option".to_owned(),
        ("macos", "RAlt") => "右 Option".to_owned(),
        ("macos", "Control") => "Control".to_owned(),
        ("macos", "LControl") => "左 Control".to_owned(),
        ("macos", "RControl") => "右 Control".to_owned(),
        ("macos", "Shift") => "Shift".to_owned(),
        ("macos", "LShift") => "左 Shift".to_owned(),
        ("macos", "RShift") => "右 Shift".to_owned(),
        ("windows", "CmdOrCtrl") => "Ctrl".to_owned(),
        ("windows", "Control") | ("windows", "LControl") => "Ctrl".to_owned(),
        ("windows", "RControl") => "右 Ctrl".to_owned(),
        ("windows", "Super") | ("windows", "LSuper") | ("windows", "RSuper") => "Win".to_owned(),
        _ => generic_hotkey_part(part).to_owned(),
    }
}

fn generic_hotkey_part(part: &str) -> &str {
    match part {
        "Control" => "Ctrl",
        "LControl" => "Left Ctrl",
        "RControl" => "Right Ctrl",
        "LShift" => "Left Shift",
        "RShift" => "Right Shift",
        "LAlt" => "Left Alt",
        "RAlt" => "Right Alt",
        "LSuper" => "Left Win",
        "RSuper" => "Right Win",
        "AppsKey" => "Menu",
        "Media_Play_Pause" => "Play/Pause",
        "Media_Stop" => "Stop",
        "Media_Next" => "Next Track",
        "Media_Prev" => "Previous Track",
        "Volume_Mute" => "Mute",
        "Volume_Up" => "Volume Up",
        "Volume_Down" => "Volume Down",
        other => other,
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

    #[test]
    fn hotkey_display_labels_are_platform_specific() {
        assert_eq!(
            display_hotkey_label_with_style("Shift+CmdOrCtrl+S", "macos"),
            "Shift+Command+S"
        );
        assert_eq!(
            display_hotkey_label_with_style("Shift+CmdOrCtrl+S", "windows"),
            "Shift+Ctrl+S"
        );
        assert_eq!(
            display_hotkey_label_with_style("RControl+Space", "generic"),
            "Right Ctrl+Space"
        );
    }

    #[test]
    fn macos_marks_side_specific_modifiers() {
        assert_eq!(display_hotkey_label_with_style("RSuper", "macos"), "右 Command");
        assert_eq!(display_hotkey_label_with_style("RAlt", "macos"), "右 Option");
        assert_eq!(
            display_hotkey_label_with_style("RControl", "macos"),
            "右 Control"
        );
    }
}
