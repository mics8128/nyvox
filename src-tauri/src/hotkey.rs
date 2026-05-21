use std::sync::{mpsc, Mutex};

use nyvox_core::settings::{HotkeyBackendPreference, HotkeyBinding};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::capture::CaptureCommand;
use crate::HotkeyStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyBackendKind {
    StandardShortcut,
    // Constructed only on macOS today; Windows owns a separate low-level hook.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    MacosEventTap,
    // Constructed only on Windows today; macOS low-level support is a follow-up.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    WindowsLowLevel,
    Fallback,
    Unavailable,
}

impl HotkeyBackendKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StandardShortcut => "standard-shortcut",
            Self::MacosEventTap => "macos-event-tap",
            Self::WindowsLowLevel => "windows-low-level",
            Self::Fallback => "fallback",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HotkeyDiagnostics {
    pub configured_binding: String,
    pub active_binding: String,
    pub backend: HotkeyBackendKind,
    pub registered: bool,
    pub fallback_active: bool,
    pub remediation: &'static str,
}

pub enum HotkeyCaptureStart {
    Native,
    WebviewFallback,
}

/// Updates streamed from a native capture session: live in-progress chords while
/// keys are held, then a single terminal result. Only the native path uses this;
/// the WebView path renders its own in-progress state in the settings window.
// Constructed only by the Windows native capture module today; other platforms
// only match on these variants.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub enum CaptureUpdate {
    Progress(String),
    Done(Result<String, String>),
}

struct PlatformRegistration {
    diagnostics: HotkeyDiagnostics,
    activation_guard: Option<platform::ActivationHotkeyGuard>,
    failure: Option<String>,
}

impl Default for HotkeyDiagnostics {
    fn default() -> Self {
        let binding = HotkeyBinding::default();
        Self {
            configured_binding: binding.normalized.clone(),
            active_binding: binding.normalized,
            backend: HotkeyBackendKind::Unavailable,
            registered: false,
            fallback_active: false,
            remediation: "register-hotkey",
        }
    }
}

#[derive(Default)]
pub struct HotkeyRuntime {
    activation: Mutex<Option<platform::ActivationHotkeyGuard>>,
    capture: Mutex<Option<platform::CaptureHookGuard>>,
}

impl HotkeyRuntime {
    fn replace_activation(&self, guard: Option<platform::ActivationHotkeyGuard>) {
        if let Ok(mut current) = self.activation.lock() {
            *current = guard;
        }
    }

    pub fn clear_activation(&self) {
        self.replace_activation(None);
    }

    fn replace_capture(&self, guard: Option<platform::CaptureHookGuard>) {
        if let Ok(mut current) = self.capture.lock() {
            *current = guard;
        }
    }

    pub fn start_capture(
        &self,
        tx: mpsc::Sender<CaptureUpdate>,
    ) -> Result<HotkeyCaptureStart, String> {
        self.replace_capture(None);
        match platform::start_capture(tx)? {
            platform::PlatformCaptureStart::Native(guard) => {
                self.replace_capture(Some(guard));
                Ok(HotkeyCaptureStart::Native)
            }
            platform::PlatformCaptureStart::WebviewFallback => {
                Ok(HotkeyCaptureStart::WebviewFallback)
            }
        }
    }

    pub fn clear_capture(&self) {
        self.replace_capture(None);
    }
}

pub fn parse_binding(input: &str) -> Result<HotkeyBinding, String> {
    let binding = HotkeyBinding::parse(input).map_err(|error| format!("{error:?}"))?;
    if let Some(reason) = reserved_binding_reason(&binding) {
        return Err(reason.to_owned());
    }
    if !supported_binding(&binding) {
        return Err("unsupported-low-level-hotkey".to_owned());
    }
    Ok(binding)
}

fn reserved_binding_reason(binding: &HotkeyBinding) -> Option<&'static str> {
    let tokens = binding
        .keys
        .iter()
        .map(|key| key.token.as_str())
        .collect::<Vec<_>>();
    if tokens == ["Escape"] {
        return Some("reserved-hotkey-escape");
    }
    if tokens.len() == 1 && tokens[0] == "CapsLock" {
        return Some("reserved-hotkey-capslock-single");
    }
    if tokens.len() == 1 && is_single_character_key(tokens[0]) {
        return Some("reserved-hotkey-single-character");
    }
    if tokens.len() == 1 && matches!(tokens[0], "Shift" | "LShift" | "RShift") {
        return Some("reserved-hotkey-bare-shift");
    }
    if tokens.len() == 1 && matches!(tokens[0], "LControl" | "LSuper") {
        return Some("reserved-hotkey-left-system-modifier");
    }
    if contains_any(&tokens, &["Super", "LSuper", "RSuper"]) {
        return Some("reserved-hotkey-win");
    }
    if contains_token(&tokens, "F4") && contains_any(&tokens, &["Alt", "LAlt", "RAlt"]) {
        return Some("reserved-hotkey-alt-f4");
    }
    if contains_token(&tokens, "Tab") && contains_any(&tokens, &["Alt", "LAlt", "RAlt"]) {
        return Some("reserved-hotkey-alt-tab");
    }
    None
}

fn supported_binding(binding: &HotkeyBinding) -> bool {
    if binding.backend_preference != HotkeyBackendPreference::LowLevel {
        return true;
    }
    if binding.keys.len() == 1 {
        let token = binding.keys[0].token.as_str();
        return token == "RControl"
            || token == "RAlt"
            || token == "AppsKey"
            || is_supported_function_key(token)
            || is_supported_media_key(token);
    }
    is_capslock_prefix_binding(binding)
}

fn is_capslock_prefix_binding(binding: &HotkeyBinding) -> bool {
    let tokens = binding
        .keys
        .iter()
        .map(|key| key.token.as_str())
        .collect::<Vec<_>>();
    tokens.len() == 2
        && tokens[0] == "CapsLock"
        && !matches!(
            tokens[1],
            "CapsLock"
                | "Escape"
                | "Tab"
                | "LControl"
                | "RControl"
                | "Control"
                | "CmdOrCtrl"
                | "LShift"
                | "RShift"
                | "Shift"
                | "LAlt"
                | "RAlt"
                | "Alt"
                | "LSuper"
                | "RSuper"
                | "Super"
        )
}

fn is_single_character_key(token: &str) -> bool {
    token.len() == 1 && token.as_bytes()[0].is_ascii_alphanumeric()
}

fn is_supported_function_key(token: &str) -> bool {
    token
        .strip_prefix('F')
        .and_then(|value| value.parse::<u8>().ok())
        .is_some_and(|number| (13..=24).contains(&number))
}

fn is_supported_media_key(token: &str) -> bool {
    matches!(
        token,
        "Media_Play_Pause"
            | "Media_Stop"
            | "Media_Next"
            | "Media_Prev"
            | "Volume_Mute"
            | "Volume_Up"
            | "Volume_Down"
    )
}

fn contains_token(tokens: &[&str], expected: &str) -> bool {
    tokens.contains(&expected)
}

fn contains_any(tokens: &[&str], expected: &[&str]) -> bool {
    expected
        .iter()
        .any(|expected| contains_token(tokens, expected))
}

pub fn cancel_capture() -> bool {
    platform::cancel_capture()
}

pub fn capture_strategy() -> &'static str {
    platform::capture_strategy()
}

pub fn register_activation_hotkey(
    app: &AppHandle,
    binding: &HotkeyBinding,
    tx: mpsc::Sender<CaptureCommand>,
) -> HotkeyDiagnostics {
    let _ = app.global_shortcut().unregister_all();
    if let Some(runtime) = app.try_state::<HotkeyRuntime>() {
        runtime.replace_activation(None);
    }

    let registration = platform::register_activation_hotkey(app, binding, tx);
    if let Some(runtime) = app.try_state::<HotkeyRuntime>() {
        runtime.replace_activation(registration.activation_guard);
    }
    update_status(
        app,
        registration.failure.clone().or_else(|| {
            (!registration.diagnostics.registered).then(|| "hotkey registration failed".to_owned())
        }),
        registration.diagnostics.clone(),
    );
    registration.diagnostics
}

fn register_standard_or_default(
    app: &AppHandle,
    binding: &HotkeyBinding,
    forced_fallback: bool,
) -> HotkeyDiagnostics {
    if !forced_fallback {
        if let Ok(shortcut) = binding.normalized.parse::<Shortcut>() {
            if app.global_shortcut().register(shortcut).is_ok() {
                return HotkeyDiagnostics {
                    configured_binding: binding.normalized.clone(),
                    active_binding: binding.normalized.clone(),
                    backend: HotkeyBackendKind::StandardShortcut,
                    registered: true,
                    fallback_active: false,
                    remediation: "none",
                };
            }
        }
    }

    let fallback = HotkeyBinding::default();
    let registered = fallback
        .normalized
        .parse::<Shortcut>()
        .ok()
        .map(|shortcut| app.global_shortcut().register(shortcut).is_ok())
        .unwrap_or(false);
    HotkeyDiagnostics {
        configured_binding: binding.normalized.clone(),
        active_binding: fallback.normalized,
        backend: if registered {
            HotkeyBackendKind::Fallback
        } else {
            HotkeyBackendKind::Unavailable
        },
        registered,
        fallback_active: registered,
        remediation: if registered {
            "using-default-hotkey"
        } else {
            "register-hotkey"
        },
    }
}

fn update_status(app: &AppHandle, failure: Option<String>, diagnostics: HotkeyDiagnostics) {
    if let Some(status) = app.try_state::<HotkeyStatus>() {
        match failure {
            Some(message) => status.record_failure(message, diagnostics),
            None => status.record_success(diagnostics),
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::collections::HashSet;
    use std::sync::{mpsc, Mutex, OnceLock};
    use std::thread;

    use nyvox_core::settings::{HotkeyBackendPreference, HotkeyBinding, HotkeyKey, HotkeyKeyKind};
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG,
        WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    use super::{
        register_standard_or_default, CaptureUpdate, HotkeyBackendKind, HotkeyDiagnostics,
        PlatformRegistration,
    };
    use crate::capture::CaptureCommand;

    const LLKHF_INJECTED: u32 = 0x10;

    static HOOK_STATE: OnceLock<Mutex<Option<HookState>>> = OnceLock::new();
    static CAPTURE_STATE: OnceLock<Mutex<Option<CaptureHookState>>> = OnceLock::new();

    #[derive(Debug)]
    pub struct ActivationHotkeyGuard {
        thread_id: u32,
        join: Option<thread::JoinHandle<()>>,
    }

    #[derive(Debug)]
    pub struct CaptureHookGuard {
        thread_id: u32,
        join: Option<thread::JoinHandle<()>>,
    }

    pub fn register_activation_hotkey(
        app: &tauri::AppHandle,
        binding: &HotkeyBinding,
        tx: mpsc::Sender<CaptureCommand>,
    ) -> PlatformRegistration {
        if binding.backend_preference == HotkeyBackendPreference::LowLevel {
            return match ActivationHotkeyGuard::install(binding, tx) {
                Ok(guard) => PlatformRegistration {
                    diagnostics: HotkeyDiagnostics {
                        configured_binding: binding.normalized.clone(),
                        active_binding: binding.normalized.clone(),
                        backend: HotkeyBackendKind::WindowsLowLevel,
                        registered: true,
                        fallback_active: false,
                        remediation: "none",
                    },
                    activation_guard: Some(guard),
                    failure: None,
                },
                Err(error) => PlatformRegistration {
                    diagnostics: register_standard_or_default(app, binding, true),
                    activation_guard: None,
                    failure: Some(error),
                },
            };
        }

        PlatformRegistration {
            diagnostics: register_standard_or_default(app, binding, false),
            activation_guard: None,
            failure: None,
        }
    }

    #[allow(dead_code)]
    #[allow(dead_code)]
    pub enum PlatformCaptureStart {
        Native(CaptureHookGuard),
        WebviewFallback,
    }

    pub fn start_capture(
        tx: mpsc::Sender<CaptureUpdate>,
    ) -> Result<PlatformCaptureStart, String> {
        CaptureHookGuard::install(tx).map(PlatformCaptureStart::Native)
    }

    pub fn capture_strategy() -> &'static str {
        "native"
    }

    impl CaptureHookGuard {
        pub fn install(tx: mpsc::Sender<CaptureUpdate>) -> Result<Self, String> {
            let (ready_tx, ready_rx) = mpsc::channel();
            let join = thread::spawn(move || {
                let thread_id = unsafe { GetCurrentThreadId() };
                let hook = unsafe {
                    SetWindowsHookExW(
                        WH_KEYBOARD_LL,
                        Some(capture_hook_proc),
                        current_module_handle(),
                        0,
                    )
                };
                let hook = match hook {
                    Ok(hook) if !hook.is_invalid() => hook,
                    _ => {
                        let _ = ready_tx.send(Err("capture-hook-install-failed".to_owned()));
                        return;
                    }
                };

                *capture_state().lock().expect("hotkey capture state lock") =
                    Some(CaptureHookState {
                        pressed: Vec::new(),
                        seen: Vec::new(),
                        completed: false,
                        tx,
                    });
                let _ = ready_tx.send(Ok(thread_id));

                let mut msg = MSG::default();
                while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }

                *capture_state().lock().expect("hotkey capture state lock") = None;
                let _ = unsafe { UnhookWindowsHookEx(hook) };
            });

            let thread_id = ready_rx
                .recv()
                .map_err(|_| "capture-hook-thread-stopped".to_owned())??;
            Ok(Self {
                thread_id,
                join: Some(join),
            })
        }
    }

    impl Drop for CaptureHookGuard {
        fn drop(&mut self) {
            let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    pub fn cancel_capture() -> bool {
        let mut guard = capture_state().lock().expect("hotkey capture state lock");
        let Some(state) = guard.as_mut() else {
            return false;
        };
        if state.completed {
            return false;
        }
        state.completed = true;
        let _ = state
            .tx
            .send(CaptureUpdate::Done(Err("capture-cancelled".to_owned())));
        true
    }

    impl ActivationHotkeyGuard {
        pub fn install(
            binding: &HotkeyBinding,
            tx: mpsc::Sender<CaptureCommand>,
        ) -> Result<Self, String> {
            let required = binding_to_native_keys(binding)?;
            let (ready_tx, ready_rx) = mpsc::channel();
            let join = thread::spawn(move || {
                let thread_id = unsafe { GetCurrentThreadId() };
                let hook = unsafe {
                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), current_module_handle(), 0)
                };
                let hook = match hook {
                    Ok(hook) if !hook.is_invalid() => hook,
                    _ => {
                        let _ = ready_tx.send(Err("hook-install-failed".to_owned()));
                        return;
                    }
                };

                *state().lock().expect("hotkey hook state lock") = Some(HookState {
                    required,
                    pressed: HashSet::new(),
                    active: false,
                    tx,
                });
                let _ = ready_tx.send(Ok(thread_id));

                let mut msg = MSG::default();
                while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                    unsafe {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }

                *state().lock().expect("hotkey hook state lock") = None;
                let _ = unsafe { UnhookWindowsHookEx(hook) };
            });

            let thread_id = ready_rx
                .recv()
                .map_err(|_| "hook-thread-stopped".to_owned())??;
            Ok(Self {
                thread_id,
                join: Some(join),
            })
        }
    }

    impl Drop for ActivationHotkeyGuard {
        fn drop(&mut self) {
            let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    struct HookState {
        required: Vec<NativeKey>,
        pressed: HashSet<NativeKey>,
        active: bool,
        tx: mpsc::Sender<CaptureCommand>,
    }

    fn current_module_handle() -> Option<HINSTANCE> {
        unsafe { GetModuleHandleW(None) }
            .ok()
            .map(|module| HINSTANCE(module.0))
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct NativeKey {
        vk: Option<u32>,
        scan: Option<u32>,
    }

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let event = *(lparam.0 as *const KBDLLHOOKSTRUCT);
            let message = wparam.0 as u32;
            let key_down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let key_up = message == WM_KEYUP || message == WM_SYSKEYUP;
            if (key_down || key_up) && event.flags.0 & LLKHF_INJECTED == 0 {
                let key = native_key_from_event(
                    event.vkCode,
                    event.scanCode,
                    event.flags & LLKHF_EXTENDED == LLKHF_EXTENDED,
                );
                if handle_key_event(key, key_down) {
                    return LRESULT(1);
                }
            }
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    unsafe extern "system" fn capture_hook_proc(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 {
            let event = *(lparam.0 as *const KBDLLHOOKSTRUCT);
            let message = wparam.0 as u32;
            let key_down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let key_up = message == WM_KEYUP || message == WM_SYSKEYUP;
            if (key_down || key_up) && event.flags.0 & LLKHF_INJECTED == 0 {
                handle_capture_event(
                    native_key_from_event(
                        event.vkCode,
                        event.scanCode,
                        event.flags & LLKHF_EXTENDED == LLKHF_EXTENDED,
                    ),
                    key_down,
                );
                return LRESULT(1);
            }
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }

    fn handle_capture_event(key: NativeKey, key_down: bool) {
        let mut guard = capture_state().lock().expect("hotkey capture state lock");
        let Some(state) = guard.as_mut() else {
            return;
        };
        if state.completed {
            return;
        }

        if key_down {
            if key.vk == Some(0x1B) && state.seen.is_empty() {
                state.completed = true;
                let _ = state
                    .tx
                    .send(CaptureUpdate::Done(Err("capture-cancelled".to_owned())));
                return;
            }
            if !state.pressed.contains(&key) {
                state.pressed.push(key);
            }
            if !state.seen.contains(&key) {
                state.seen.push(key);
            }
        } else {
            state.pressed.retain(|pressed| *pressed != key);
            if state.pressed.is_empty() && !state.seen.is_empty() {
                state.completed = true;
                let seen = state.seen.clone();
                let _ = state.tx.send(CaptureUpdate::Done(native_keys_to_binding(seen)));
                return;
            }
        }

        // Stream the in-progress chord so the settings window can preview it live.
        if let Ok(chord) = native_keys_to_binding(state.seen.clone()) {
            let _ = state.tx.send(CaptureUpdate::Progress(chord));
        }
    }

    fn handle_key_event(key: NativeKey, key_down: bool) -> bool {
        let mut guard = state().lock().expect("hotkey hook state lock");
        let Some(state) = guard.as_mut() else {
            return false;
        };
        let Some(required) = state
            .required
            .iter()
            .copied()
            .find(|required| required.matches(key))
        else {
            return false;
        };

        let was_active = state.active;
        if key_down {
            state.pressed.insert(required);
            if !state.active
                && state
                    .required
                    .iter()
                    .all(|required| state.pressed.contains(required))
            {
                state.active = true;
                let _ = state.tx.send(CaptureCommand::Pressed);
            }
        } else {
            state.pressed.remove(&required);
            if state.active {
                state.active = false;
                let _ = state.tx.send(CaptureCommand::Released);
            }
        }
        should_suppress(state, required, was_active)
    }

    fn should_suppress(state: &HookState, _required: NativeKey, was_active: bool) -> bool {
        if state.required.len() == 1 || state.active || was_active {
            return true;
        }
        false
    }

    impl NativeKey {
        fn matches(self, event: NativeKey) -> bool {
            if let Some(scan) = self.scan {
                return event.scan == Some(scan);
            }
            if let Some(vk) = self.vk {
                return match vk {
                    0x10 => matches!(event.vk, Some(0x10) | Some(0xA0) | Some(0xA1)),
                    0x11 => matches!(event.vk, Some(0x11) | Some(0xA2) | Some(0xA3)),
                    0x12 => matches!(event.vk, Some(0x12) | Some(0xA4) | Some(0xA5)),
                    _ => event.vk == Some(vk),
                };
            }
            false
        }
    }

    fn state() -> &'static Mutex<Option<HookState>> {
        HOOK_STATE.get_or_init(|| Mutex::new(None))
    }

    fn capture_state() -> &'static Mutex<Option<CaptureHookState>> {
        CAPTURE_STATE.get_or_init(|| Mutex::new(None))
    }

    struct CaptureHookState {
        pressed: Vec<NativeKey>,
        seen: Vec<NativeKey>,
        completed: bool,
        tx: mpsc::Sender<CaptureUpdate>,
    }

    fn native_key_from_event(vk: u32, scan: u32, extended: bool) -> NativeKey {
        let sided_vk = match vk {
            0x10 => match scan {
                0x36 => Some(0xA1),
                0x2A => Some(0xA0),
                _ => Some(vk),
            },
            0x11 => Some(if extended { 0xA3 } else { 0xA2 }),
            0x12 => Some(if extended { 0xA5 } else { 0xA4 }),
            _ => (vk != 0).then_some(vk),
        };
        NativeKey {
            vk: sided_vk,
            scan: (scan != 0).then_some(scan),
        }
    }

    fn binding_to_native_keys(binding: &HotkeyBinding) -> Result<Vec<NativeKey>, String> {
        binding
            .keys
            .iter()
            .map(key_to_native)
            .collect::<Result<Vec<_>, _>>()
    }

    fn key_to_native(key: &HotkeyKey) -> Result<NativeKey, String> {
        match &key.kind {
            HotkeyKeyKind::VirtualKey(vk) => Ok(NativeKey {
                vk: Some(*vk as u32),
                scan: None,
            }),
            HotkeyKeyKind::ScanCode(scan) => Ok(NativeKey {
                vk: None,
                scan: Some(*scan as u32),
            }),
            HotkeyKeyKind::Named(token) => {
                named_key(token).ok_or_else(|| format!("unsupported-key-{token}"))
            }
        }
    }

    fn named_key(token: &str) -> Option<NativeKey> {
        match token {
            _ => named_vk(token).map(|vk| NativeKey {
                vk: Some(vk),
                scan: None,
            }),
        }
    }

    fn named_vk(token: &str) -> Option<u32> {
        let vk = match token {
            "CmdOrCtrl" => 0x11,
            "Control" => 0x11,
            "Shift" => 0x10,
            "Alt" => 0x12,
            "LControl" => 0xA2,
            "RControl" => 0xA3,
            "LShift" => 0xA0,
            "RShift" => 0xA1,
            "LAlt" => 0xA4,
            "RAlt" => 0xA5,
            "Space" => 0x20,
            "Enter" => 0x0D,
            "Escape" => 0x1B,
            "CapsLock" => 0x14,
            "Tab" => 0x09,
            "Backspace" => 0x08,
            "Delete" => 0x2E,
            "Insert" => 0x2D,
            "Home" => 0x24,
            "End" => 0x23,
            "PageUp" => 0x21,
            "PageDown" => 0x22,
            "Up" => 0x26,
            "Down" => 0x28,
            "Left" => 0x25,
            "Right" => 0x27,
            "AppsKey" => 0x5D,
            "Media_Play_Pause" => 0xB3,
            "Media_Stop" => 0xB2,
            "Media_Next" => 0xB0,
            "Media_Prev" => 0xB1,
            "Volume_Mute" => 0xAD,
            "Volume_Up" => 0xAF,
            "Volume_Down" => 0xAE,
            _ => {
                if let Some(number) = token
                    .strip_prefix('F')
                    .and_then(|value| value.parse::<u32>().ok())
                {
                    if (1..=24).contains(&number) {
                        return Some(0x70 + number - 1);
                    }
                }
                if token.len() == 1 {
                    let byte = token.as_bytes()[0];
                    if byte.is_ascii_alphanumeric() {
                        return Some(byte as u32);
                    }
                }
                return None;
            }
        };
        Some(vk)
    }

    fn native_keys_to_binding(keys: Vec<NativeKey>) -> Result<String, String> {
        let mut parts = Vec::new();
        for key in keys {
            let part = native_key_to_binding(key)?;
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        if parts.is_empty() {
            Err("key-not-observable".to_owned())
        } else {
            Ok(parts.join("+"))
        }
    }

    fn native_key_to_binding(key: NativeKey) -> Result<String, String> {
        if let Some(vk) = key.vk.and_then(vk_to_binding) {
            return Ok(vk);
        }
        if let Some(scan) = key.scan {
            return Ok(format!("sc{scan:03X}"));
        }
        if let Some(vk) = key.vk {
            return Ok(format!("vk{vk:02X}"));
        }
        Err("key-not-observable".to_owned())
    }

    fn vk_to_binding(vk: u32) -> Option<String> {
        let name = match vk {
            0x08 => Some("Backspace"),
            0x09 => Some("Tab"),
            0x0D => Some("Enter"),
            0x1B => Some("Escape"),
            0x14 => Some("CapsLock"),
            0x20 => Some("Space"),
            0x21 => Some("PageUp"),
            0x22 => Some("PageDown"),
            0x23 => Some("End"),
            0x24 => Some("Home"),
            0x25 => Some("Left"),
            0x26 => Some("Up"),
            0x27 => Some("Right"),
            0x28 => Some("Down"),
            0x2D => Some("Insert"),
            0x2E => Some("Delete"),
            0x5D => Some("AppsKey"),
            0xA0 => Some("LShift"),
            0xA1 => Some("RShift"),
            0xA2 => Some("LControl"),
            0xA3 => Some("RControl"),
            0xA4 => Some("LAlt"),
            0xA5 => Some("RAlt"),
            0xAD => Some("Volume_Mute"),
            0xAE => Some("Volume_Down"),
            0xAF => Some("Volume_Up"),
            0xB0 => Some("Media_Next"),
            0xB1 => Some("Media_Prev"),
            0xB2 => Some("Media_Stop"),
            0xB3 => Some("Media_Play_Pause"),
            _ => None,
        };
        if let Some(name) = name {
            return Some(name.to_owned());
        }
        if (0x30..=0x39).contains(&vk) || (0x41..=0x5A).contains(&vk) {
            return char::from_u32(vk).map(|ch| ch.to_string());
        }
        if (0x70..=0x87).contains(&vk) {
            return Some(format!("F{}", vk - 0x70 + 1));
        }
        None
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::collections::HashSet;
    use std::ffi::c_void;
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use nyvox_core::settings::{HotkeyBackendPreference, HotkeyBinding};
    use tauri::AppHandle;

    use super::{
        register_standard_or_default, CaptureUpdate, HotkeyBackendKind, HotkeyDiagnostics,
        PlatformRegistration,
    };
    use crate::capture::CaptureCommand;

    const K_CG_HID_EVENT_TAP: u32 = 0;
    const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
    const K_CG_EVENT_TAP_OPTION_DEFAULT: u32 = 0;
    const K_CG_EVENT_KEY_DOWN: u32 = 10;
    const K_CG_EVENT_KEY_UP: u32 = 11;
    const K_CG_EVENT_FLAGS_CHANGED: u32 = 12;
    const K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
    const K_CG_KEYBOARD_EVENT_KEYCODE: u32 = 9;
    const CAPSLOCK_PREFIX_WINDOW: Duration = Duration::from_millis(1200);

    type CFMachPortRef = *mut c_void;
    type CFRunLoopRef = *mut c_void;
    type CGEventRef = *mut c_void;
    type CGEventTapProxy = *mut c_void;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn CGEventTapCreate(
            tap: u32,
            place: u32,
            options: u32,
            events_of_interest: u64,
            callback: unsafe extern "C" fn(
                CGEventTapProxy,
                u32,
                CGEventRef,
                *mut c_void,
            ) -> CGEventRef,
            user_info: *mut c_void,
        ) -> CFMachPortRef;
        fn CGEventTapEnable(tap: CFMachPortRef, enable: bool);
        fn CGEventGetIntegerValueField(event: CGEventRef, field: u32) -> i64;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        static kCFRunLoopCommonModes: *const c_void;

        fn CFRelease(cf: *const c_void);
        fn CFMachPortCreateRunLoopSource(
            allocator: *const c_void,
            port: CFMachPortRef,
            order: isize,
        ) -> *mut c_void;
        fn CFRunLoopAddSource(rl: CFRunLoopRef, source: *mut c_void, mode: *const c_void);
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFRunLoopRun();
        fn CFRunLoopStop(rl: CFRunLoopRef);
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct MacKey {
        keycode: u16,
    }

    struct EventTapState {
        required: Vec<MacKey>,
        pressed: HashSet<MacKey>,
        active: bool,
        capslock_armed_until: Option<Instant>,
        active_trigger: Option<MacKey>,
        tx: mpsc::Sender<CaptureCommand>,
    }

    #[derive(Debug)]
    pub struct ActivationHotkeyGuard {
        run_loop: usize,
        join: Option<thread::JoinHandle<()>>,
    }

    #[derive(Debug)]
    pub struct CaptureHookGuard;

    #[allow(dead_code)]
    pub enum PlatformCaptureStart {
        Native(CaptureHookGuard),
        WebviewFallback,
    }

    pub fn register_activation_hotkey(
        app: &AppHandle,
        binding: &HotkeyBinding,
        tx: mpsc::Sender<CaptureCommand>,
    ) -> PlatformRegistration {
        if binding.backend_preference == HotkeyBackendPreference::LowLevel {
            return match ActivationHotkeyGuard::install(binding, tx) {
                Ok(guard) => PlatformRegistration {
                    diagnostics: HotkeyDiagnostics {
                        configured_binding: binding.normalized.clone(),
                        active_binding: binding.normalized.clone(),
                        backend: HotkeyBackendKind::MacosEventTap,
                        registered: true,
                        fallback_active: false,
                        remediation: "none",
                    },
                    activation_guard: Some(guard),
                    failure: None,
                },
                Err(error) => {
                    let mut diagnostics = register_standard_or_default(app, binding, true);
                    // A null event tap is the signature of missing Input Monitoring;
                    // surface a permission-specific remediation instead of the generic
                    // "using-default-hotkey" fallback code.
                    if error == "macos-event-tap-install-failed" {
                        diagnostics.remediation = "grant-input-monitoring";
                    }
                    PlatformRegistration {
                        diagnostics,
                        activation_guard: None,
                        failure: Some(error),
                    }
                }
            };
        }

        PlatformRegistration {
            diagnostics: register_standard_or_default(app, binding, false),
            activation_guard: None,
            failure: None,
        }
    }

    pub fn start_capture(
        _tx: mpsc::Sender<CaptureUpdate>,
    ) -> Result<PlatformCaptureStart, String> {
        Ok(PlatformCaptureStart::WebviewFallback)
    }

    pub fn capture_strategy() -> &'static str {
        "webview"
    }

    pub fn cancel_capture() -> bool {
        false
    }

    impl ActivationHotkeyGuard {
        fn install(
            binding: &HotkeyBinding,
            tx: mpsc::Sender<CaptureCommand>,
        ) -> Result<Self, String> {
            let required = binding_to_mac_keys(binding)?;
            let (ready_tx, ready_rx) = mpsc::channel();
            let join = thread::spawn(move || {
                let mut state = Box::new(EventTapState {
                    required,
                    pressed: HashSet::new(),
                    active: false,
                    capslock_armed_until: None,
                    active_trigger: None,
                    tx,
                });
                let state_ptr = state.as_mut() as *mut EventTapState as *mut c_void;
                let tap = unsafe {
                    CGEventTapCreate(
                        K_CG_HID_EVENT_TAP,
                        K_CG_HEAD_INSERT_EVENT_TAP,
                        K_CG_EVENT_TAP_OPTION_DEFAULT,
                        event_mask(&[
                            K_CG_EVENT_KEY_DOWN,
                            K_CG_EVENT_KEY_UP,
                            K_CG_EVENT_FLAGS_CHANGED,
                        ]),
                        event_tap_callback,
                        state_ptr,
                    )
                };
                if tap.is_null() {
                    let _ = ready_tx.send(Err("macos-event-tap-install-failed".to_owned()));
                    return;
                }

                let source = unsafe { CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0) };
                if source.is_null() {
                    unsafe {
                        CFRelease(tap.cast());
                    }
                    let _ = ready_tx.send(Err("macos-event-tap-source-failed".to_owned()));
                    return;
                }

                let run_loop = unsafe { CFRunLoopGetCurrent() };
                unsafe {
                    CFRunLoopAddSource(run_loop, source, kCFRunLoopCommonModes);
                    CGEventTapEnable(tap, true);
                }
                let _ = ready_tx.send(Ok(run_loop as usize));
                unsafe {
                    CFRunLoopRun();
                    CGEventTapEnable(tap, false);
                    CFRelease(source.cast());
                    CFRelease(tap.cast());
                }
                drop(state);
            });

            let run_loop = ready_rx
                .recv_timeout(Duration::from_secs(2))
                .map_err(|_| "macos-event-tap-start-timeout".to_owned())??;
            Ok(Self {
                run_loop,
                join: Some(join),
            })
        }
    }

    impl Drop for ActivationHotkeyGuard {
        fn drop(&mut self) {
            if self.run_loop != 0 {
                unsafe {
                    CFRunLoopStop(self.run_loop as CFRunLoopRef);
                }
            }
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    unsafe extern "C" fn event_tap_callback(
        _proxy: CGEventTapProxy,
        event_type: u32,
        event: CGEventRef,
        user_info: *mut c_void,
    ) -> CGEventRef {
        if event_type == K_CG_EVENT_TAP_DISABLED_BY_TIMEOUT {
            return event;
        }
        if user_info.is_null() || event.is_null() {
            return event;
        }
        let keycode = unsafe { CGEventGetIntegerValueField(event, K_CG_KEYBOARD_EVENT_KEYCODE) };
        if keycode < 0 || keycode > u16::MAX as i64 {
            return event;
        }
        let Some(key) = keycode_to_mac_key(keycode as u16) else {
            return event;
        };
        let state = unsafe { &mut *(user_info as *mut EventTapState) };
        if handle_event(state, key, event_type) {
            std::ptr::null_mut()
        } else {
            event
        }
    }

    fn handle_event(state: &mut EventTapState, key: MacKey, event_type: u32) -> bool {
        let Some(required) = state
            .required
            .iter()
            .copied()
            .find(|required| *required == key)
        else {
            return false;
        };

        if is_capslock_prefix(state) {
            return handle_capslock_prefix_event(state, required, event_type);
        }

        let was_active = state.active;
        match event_type {
            K_CG_EVENT_KEY_DOWN => {
                state.pressed.insert(required);
                maybe_activate(state);
            }
            K_CG_EVENT_KEY_UP => {
                state.pressed.remove(&required);
                maybe_deactivate(state);
            }
            K_CG_EVENT_FLAGS_CHANGED => {
                if state.pressed.contains(&required) {
                    state.pressed.remove(&required);
                    maybe_deactivate(state);
                } else {
                    state.pressed.insert(required);
                    maybe_activate(state);
                }
            }
            _ => return false,
        }

        should_suppress(state, required, was_active)
    }

    fn handle_capslock_prefix_event(
        state: &mut EventTapState,
        required: MacKey,
        event_type: u32,
    ) -> bool {
        let is_capslock = required.keycode == 57;
        let now = Instant::now();

        if is_capslock {
            if event_type == K_CG_EVENT_FLAGS_CHANGED {
                state.capslock_armed_until = Some(now + CAPSLOCK_PREFIX_WINDOW);
                return true;
            }
            return true;
        }

        match event_type {
            K_CG_EVENT_KEY_DOWN => {
                let prefix_armed = state
                    .capslock_armed_until
                    .is_some_and(|deadline| now <= deadline);
                if prefix_armed && !state.active {
                    state.active = true;
                    state.active_trigger = Some(required);
                    state.pressed.insert(required);
                    let _ = state.tx.send(CaptureCommand::Pressed);
                    return true;
                }
            }
            K_CG_EVENT_KEY_UP => {
                state.pressed.remove(&required);
                if state.active && state.active_trigger == Some(required) {
                    state.active = false;
                    state.active_trigger = None;
                    state.capslock_armed_until = None;
                    let _ = state.tx.send(CaptureCommand::Released);
                    return true;
                }
            }
            _ => {}
        }

        false
    }

    fn maybe_activate(state: &mut EventTapState) {
        if !state.active
            && state
                .required
                .iter()
                .all(|required| state.pressed.contains(required))
        {
            state.active = true;
            let _ = state.tx.send(CaptureCommand::Pressed);
        }
    }

    fn maybe_deactivate(state: &mut EventTapState) {
        if state.active
            && state
                .required
                .iter()
                .any(|required| !state.pressed.contains(required))
        {
            state.active = false;
            let _ = state.tx.send(CaptureCommand::Released);
        }
    }

    fn should_suppress(state: &EventTapState, required: MacKey, was_active: bool) -> bool {
        if required.keycode == 57 {
            return true;
        }
        state.active || was_active
    }

    fn is_capslock_prefix(state: &EventTapState) -> bool {
        state.required.len() == 2 && state.required[0].keycode == 57
    }

    fn binding_to_mac_keys(binding: &HotkeyBinding) -> Result<Vec<MacKey>, String> {
        if binding.keys.len() == 2
            && binding.keys[0].token == "CapsLock"
            && !binding.custom_combination
        {
            return binding
                .keys
                .iter()
                .map(|key| token_to_mac_key(&key.token))
                .collect();
        }
        Err("unsupported-macos-low-level-hotkey".to_owned())
    }

    fn event_mask(types: &[u32]) -> u64 {
        types.iter().fold(0_u64, |mask, event_type| {
            mask | (1_u64 << (*event_type as u64))
        })
    }

    fn token_to_mac_key(token: &str) -> Result<MacKey, String> {
        keycode_for_token(token)
            .map(|keycode| MacKey { keycode })
            .ok_or_else(|| "unsupported-macos-low-level-hotkey".to_owned())
    }

    fn keycode_to_mac_key(keycode: u16) -> Option<MacKey> {
        token_for_keycode(keycode).map(|_| MacKey { keycode })
    }

    fn keycode_for_token(token: &str) -> Option<u16> {
        match token {
            "A" => Some(0),
            "S" => Some(1),
            "D" => Some(2),
            "F" => Some(3),
            "H" => Some(4),
            "G" => Some(5),
            "Z" => Some(6),
            "X" => Some(7),
            "C" => Some(8),
            "V" => Some(9),
            "B" => Some(11),
            "Q" => Some(12),
            "W" => Some(13),
            "E" => Some(14),
            "R" => Some(15),
            "Y" => Some(16),
            "T" => Some(17),
            "1" => Some(18),
            "2" => Some(19),
            "3" => Some(20),
            "4" => Some(21),
            "6" => Some(22),
            "5" => Some(23),
            "9" => Some(25),
            "7" => Some(26),
            "8" => Some(28),
            "0" => Some(29),
            "O" => Some(31),
            "U" => Some(32),
            "I" => Some(34),
            "P" => Some(35),
            "Enter" => Some(36),
            "L" => Some(37),
            "J" => Some(38),
            "K" => Some(40),
            "N" => Some(45),
            "M" => Some(46),
            "Tab" => Some(48),
            "Space" => Some(49),
            "Backspace" => Some(51),
            "Escape" => Some(53),
            "CapsLock" => Some(57),
            "F1" => Some(122),
            "F2" => Some(120),
            "F3" => Some(99),
            "F4" => Some(118),
            "F5" => Some(96),
            "F6" => Some(97),
            "F7" => Some(98),
            "F8" => Some(100),
            "F9" => Some(101),
            "F10" => Some(109),
            "F11" => Some(103),
            "F12" => Some(111),
            "F13" => Some(105),
            "F14" => Some(107),
            "F15" => Some(113),
            "F16" => Some(106),
            "F17" => Some(64),
            "F18" => Some(79),
            "F19" => Some(80),
            "F20" => Some(90),
            "Home" => Some(115),
            "PageUp" => Some(116),
            "Delete" => Some(117),
            "End" => Some(119),
            "PageDown" => Some(121),
            "Left" => Some(123),
            "Right" => Some(124),
            "Down" => Some(125),
            "Up" => Some(126),
            _ => None,
        }
    }

    fn token_for_keycode(keycode: u16) -> Option<&'static str> {
        match keycode {
            0 => Some("A"),
            1 => Some("S"),
            2 => Some("D"),
            3 => Some("F"),
            4 => Some("H"),
            5 => Some("G"),
            6 => Some("Z"),
            7 => Some("X"),
            8 => Some("C"),
            9 => Some("V"),
            11 => Some("B"),
            12 => Some("Q"),
            13 => Some("W"),
            14 => Some("E"),
            15 => Some("R"),
            16 => Some("Y"),
            17 => Some("T"),
            18 => Some("1"),
            19 => Some("2"),
            20 => Some("3"),
            21 => Some("4"),
            22 => Some("6"),
            23 => Some("5"),
            25 => Some("9"),
            26 => Some("7"),
            28 => Some("8"),
            29 => Some("0"),
            31 => Some("O"),
            32 => Some("U"),
            34 => Some("I"),
            35 => Some("P"),
            36 => Some("Enter"),
            37 => Some("L"),
            38 => Some("J"),
            40 => Some("K"),
            45 => Some("N"),
            46 => Some("M"),
            48 => Some("Tab"),
            49 => Some("Space"),
            51 => Some("Backspace"),
            53 => Some("Escape"),
            57 => Some("CapsLock"),
            64 => Some("F17"),
            79 => Some("F18"),
            80 => Some("F19"),
            90 => Some("F20"),
            96 => Some("F5"),
            97 => Some("F6"),
            98 => Some("F7"),
            99 => Some("F3"),
            100 => Some("F8"),
            101 => Some("F9"),
            103 => Some("F11"),
            105 => Some("F13"),
            106 => Some("F16"),
            107 => Some("F14"),
            109 => Some("F10"),
            111 => Some("F12"),
            113 => Some("F15"),
            115 => Some("Home"),
            116 => Some("PageUp"),
            117 => Some("Delete"),
            118 => Some("F4"),
            119 => Some("End"),
            120 => Some("F2"),
            121 => Some("PageDown"),
            122 => Some("F1"),
            123 => Some("Left"),
            124 => Some("Right"),
            125 => Some("Down"),
            126 => Some("Up"),
            _ => None,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn capslock_prefix_maps_to_macos_event_tap_keys() {
            let binding = HotkeyBinding::parse("CapsLock+A").unwrap();
            let keys = binding_to_mac_keys(&binding).unwrap();

            assert_eq!(keys, vec![MacKey { keycode: 57 }, MacKey { keycode: 0 }]);
        }

        #[test]
        fn macos_low_level_rejects_non_capslock_prefixes() {
            let binding = HotkeyBinding::parse("RControl").unwrap();

            assert_eq!(
                binding_to_mac_keys(&binding).unwrap_err(),
                "unsupported-macos-low-level-hotkey"
            );
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use std::sync::mpsc;

    use nyvox_core::settings::HotkeyBinding;
    use tauri::AppHandle;

    use super::{register_standard_or_default, CaptureUpdate, PlatformRegistration};
    use crate::capture::CaptureCommand;

    #[derive(Debug)]
    pub struct ActivationHotkeyGuard;

    #[derive(Debug)]
    pub struct CaptureHookGuard;

    pub enum PlatformCaptureStart {
        Native(CaptureHookGuard),
        WebviewFallback,
    }

    pub fn register_activation_hotkey(
        app: &AppHandle,
        binding: &HotkeyBinding,
        _tx: mpsc::Sender<CaptureCommand>,
    ) -> PlatformRegistration {
        PlatformRegistration {
            diagnostics: register_standard_or_default(app, binding, false),
            activation_guard: None,
            failure: None,
        }
    }

    pub fn start_capture(
        _tx: mpsc::Sender<CaptureUpdate>,
    ) -> Result<PlatformCaptureStart, String> {
        Err("unsupported-platform".to_owned())
    }

    pub fn capture_strategy() -> &'static str {
        "unsupported"
    }

    pub fn cancel_capture() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_allows_capslock_prefix_and_right_modifier_single_keys() {
        assert_eq!(
            parse_binding("CapsLock+A").unwrap().normalized,
            "CapsLock+A"
        );
        assert_eq!(parse_binding("RControl").unwrap().normalized, "RControl");
        assert_eq!(parse_binding("RAlt").unwrap().normalized, "RAlt");
    }

    #[test]
    fn validation_rejects_single_character_and_capslock_single() {
        assert_eq!(
            parse_binding("A").unwrap_err(),
            "reserved-hotkey-single-character"
        );
        assert_eq!(
            parse_binding("CapsLock").unwrap_err(),
            "reserved-hotkey-capslock-single"
        );
    }

    #[test]
    fn validation_rejects_win_bindings() {
        assert_eq!(parse_binding("RSuper").unwrap_err(), "reserved-hotkey-win");
        assert_eq!(parse_binding("Super+A").unwrap_err(), "reserved-hotkey-win");
    }

    #[test]
    fn validation_allows_cmd_or_ctrl_without_allowing_windows_key() {
        let binding = parse_binding("CmdOrCtrl+Shift+Space").unwrap();
        assert_eq!(binding.normalized, "CmdOrCtrl+Shift+Space");
        assert_ne!(
            binding.backend_preference,
            HotkeyBackendPreference::LowLevel
        );

        assert_eq!(
            parse_binding("Meta+Shift+Space").unwrap_err(),
            "reserved-hotkey-win"
        );
    }

    #[test]
    fn validation_keeps_generic_modifier_chords_on_standard_path() {
        let binding = parse_binding("Control+A").unwrap();
        assert_eq!(binding.normalized, "Control+A");
        assert_ne!(
            binding.backend_preference,
            HotkeyBackendPreference::LowLevel
        );
    }
}
