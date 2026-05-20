use std::sync::{mpsc, Mutex};
use std::time::Duration;

use nyvox_core::settings::{HotkeyBackendPreference, HotkeyBinding};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::capture::CaptureCommand;
use crate::HotkeyStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyBackendKind {
    StandardShortcut,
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
    low_level: Mutex<Option<platform::LowLevelHotkeyGuard>>,
    capture: Mutex<Option<platform::CaptureHookGuard>>,
}

impl HotkeyRuntime {
    fn replace_low_level(&self, guard: Option<platform::LowLevelHotkeyGuard>) {
        if let Ok(mut current) = self.low_level.lock() {
            *current = guard;
        }
    }

    pub fn clear_low_level(&self) {
        self.replace_low_level(None);
    }

    fn replace_capture(&self, guard: Option<platform::CaptureHookGuard>) {
        if let Ok(mut current) = self.capture.lock() {
            *current = guard;
        }
    }

    pub fn start_capture(&self, tx: mpsc::Sender<Result<String, String>>) -> Result<(), String> {
        self.replace_capture(None);
        self.replace_capture(Some(platform::CaptureHookGuard::install(tx)?));
        Ok(())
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
    tokens.iter().any(|token| *token == expected)
}

fn contains_any(tokens: &[&str], expected: &[&str]) -> bool {
    expected
        .iter()
        .any(|expected| contains_token(tokens, expected))
}

pub fn capture_next_binding(timeout: Duration) -> Result<String, String> {
    platform::capture_next_binding(timeout)
}

pub fn cancel_capture() -> bool {
    platform::cancel_capture()
}

pub fn register_activation_hotkey(
    app: &AppHandle,
    binding: &HotkeyBinding,
    tx: mpsc::Sender<CaptureCommand>,
) -> HotkeyDiagnostics {
    let _ = app.global_shortcut().unregister_all();
    if let Some(runtime) = app.try_state::<HotkeyRuntime>() {
        runtime.replace_low_level(None);
    }

    #[cfg(target_os = "windows")]
    {
        if binding.backend_preference == HotkeyBackendPreference::LowLevel {
            match platform::LowLevelHotkeyGuard::install(binding, tx.clone()) {
                Ok(guard) => {
                    if let Some(runtime) = app.try_state::<HotkeyRuntime>() {
                        runtime.replace_low_level(Some(guard));
                    }
                    let diagnostics = HotkeyDiagnostics {
                        configured_binding: binding.normalized.clone(),
                        active_binding: binding.normalized.clone(),
                        backend: HotkeyBackendKind::WindowsLowLevel,
                        registered: true,
                        fallback_active: false,
                        remediation: "none",
                    };
                    update_status(app, None, diagnostics.clone());
                    return diagnostics;
                }
                Err(error) => {
                    let fallback = register_standard_or_default(app, binding, true);
                    update_status(app, Some(error), fallback.clone());
                    return fallback;
                }
            }
        }
        let diagnostics = register_standard_or_default(app, binding, false);
        update_status(
            app,
            (!diagnostics.registered).then(|| "hotkey registration failed".to_owned()),
            diagnostics.clone(),
        );
        return diagnostics;
    }

    #[cfg(not(target_os = "windows"))]
    {
        // The low-level backend is Windows-only today; macOS uses the standard
        // shortcut path. `tx` is consumed by a low-level guard on platforms that
        // have one (macOS low-level is a follow-up).
        let _ = tx;
        let diagnostics = register_standard_or_default(app, binding, false);
        update_status(
            app,
            (!diagnostics.registered).then(|| "hotkey registration failed".to_owned()),
            diagnostics.clone(),
        );
        diagnostics
    }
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
    use std::time::Duration;

    use nyvox_core::settings::{HotkeyBinding, HotkeyKey, HotkeyKeyKind};
    use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG,
        WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    use crate::capture::CaptureCommand;

    const LLKHF_INJECTED: u32 = 0x10;

    static HOOK_STATE: OnceLock<Mutex<Option<HookState>>> = OnceLock::new();
    static CAPTURE_STATE: OnceLock<Mutex<Option<CaptureHookState>>> = OnceLock::new();

    #[derive(Debug)]
    pub struct LowLevelHotkeyGuard {
        thread_id: u32,
        join: Option<thread::JoinHandle<()>>,
    }

    #[derive(Debug)]
    pub struct CaptureHookGuard {
        thread_id: u32,
        join: Option<thread::JoinHandle<()>>,
    }

    pub fn capture_next_binding(timeout: Duration) -> Result<String, String> {
        let (capture_tx, capture_rx) = mpsc::channel();
        let guard = CaptureHookGuard::install(capture_tx)?;
        let captured = capture_rx
            .recv_timeout(timeout)
            .map_err(|_| "capture-timeout".to_owned());
        drop(guard);
        captured.and_then(|result| result)
    }

    impl CaptureHookGuard {
        pub fn install(tx: mpsc::Sender<Result<String, String>>) -> Result<Self, String> {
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
        let _ = state.tx.send(Err("capture-cancelled".to_owned()));
        true
    }

    impl LowLevelHotkeyGuard {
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

    impl Drop for LowLevelHotkeyGuard {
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
                let _ = state.tx.send(Err("capture-cancelled".to_owned()));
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
                let _ = state.tx.send(native_keys_to_binding(seen));
            }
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
        tx: mpsc::Sender<Result<String, String>>,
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

#[cfg(not(target_os = "windows"))]
mod platform {
    use std::sync::mpsc;
    use std::time::Duration;

    use nyvox_core::settings::HotkeyBinding;

    use crate::capture::CaptureCommand;

    #[derive(Debug)]
    pub struct LowLevelHotkeyGuard;

    #[derive(Debug)]
    pub struct CaptureHookGuard;

    impl LowLevelHotkeyGuard {
        // No low-level backend on this platform yet (macOS is a follow-up); the
        // standard shortcut path is used instead, so this stub stays unused.
        #[allow(dead_code)]
        pub fn install(
            _binding: &HotkeyBinding,
            _tx: mpsc::Sender<CaptureCommand>,
        ) -> Result<Self, String> {
            Err("unsupported-platform".to_owned())
        }
    }

    impl CaptureHookGuard {
        pub fn install(_tx: mpsc::Sender<Result<String, String>>) -> Result<Self, String> {
            Err("unsupported-platform".to_owned())
        }
    }

    pub fn capture_next_binding(_timeout: Duration) -> Result<String, String> {
        Err("unsupported-platform".to_owned())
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
    fn validation_keeps_generic_modifier_chords_on_standard_path() {
        let binding = parse_binding("Control+A").unwrap();
        assert_eq!(binding.normalized, "Control+A");
        assert_ne!(
            binding.backend_preference,
            HotkeyBackendPreference::LowLevel
        );
    }
}
