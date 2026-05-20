//! Windows-only low-level keyboard hook diagnostic. Prints vk/scancode for keys
//! so special bindings (right modifiers, media keys, F13-F24) can be vetted. On
//! non-Windows targets it builds to a no-op so the workspace compiles everywhere.

#[cfg(target_os = "windows")]
fn main() {
    windows_impl::run();
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("hook_probe is a Windows-only diagnostic; nothing to do on this platform.");
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::env;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::thread;
    use std::time::Duration;

    use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
        TranslateMessage, KBDLLHOOKSTRUCT, LLKHF_EXTENDED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN,
        WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    static EVENTS: AtomicU64 = AtomicU64::new(0);
    static SUPPRESS: AtomicBool = AtomicBool::new(false);

    pub fn run() {
        let args = env::args().collect::<Vec<_>>();
        let seconds = args
            .get(1)
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(10);
        let suppress = args.iter().any(|value| value == "--suppress");
        SUPPRESS.store(suppress, Ordering::SeqCst);

        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let join = thread::spawn(move || {
            let thread_id = unsafe { GetCurrentThreadId() };
            let hook = unsafe {
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), current_module_handle(), 0)
            };
            let hook = match hook {
                Ok(hook) if !hook.is_invalid() => hook,
                error => {
                    let _ = ready_tx.send(Err(format!("hook-install-failed: {error:?}")));
                    return;
                }
            };

            let _ = ready_tx.send(Ok(thread_id));
            let mut msg = MSG::default();
            while unsafe { GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(hook) };
        });

        let thread_id = match ready_rx.recv() {
            Ok(Ok(thread_id)) => thread_id,
            Ok(Err(error)) => {
                eprintln!("{error}");
                return;
            }
            Err(_) => {
                eprintln!("hook-thread-stopped");
                return;
            }
        };

        println!("hook-installed thread_id={thread_id} suppress={suppress}");
        println!("Press keys for {seconds}s. This tool prints vk/scancode only, not text.");
        thread::sleep(Duration::from_secs(seconds));
        let _ = unsafe { PostThreadMessageW(thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        let _ = join.join();
        println!("events={}", EVENTS.load(Ordering::SeqCst));
    }

    fn current_module_handle() -> Option<HINSTANCE> {
        unsafe { GetModuleHandleW(None) }
            .ok()
            .map(|module| HINSTANCE(module.0))
    }

    unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let message = wparam.0 as u32;
            let key_down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let key_up = message == WM_KEYUP || message == WM_SYSKEYUP;
            if key_down || key_up {
                let event = *(lparam.0 as *const KBDLLHOOKSTRUCT);
                let direction = if key_down { "down" } else { "up" };
                let extended = event.flags & LLKHF_EXTENDED == LLKHF_EXTENDED;
                EVENTS.fetch_add(1, Ordering::SeqCst);
                println!(
                    "key-{direction} vk=0x{:02X} sc=0x{:03X} extended={} flags=0x{:X}",
                    event.vkCode, event.scanCode, extended, event.flags.0
                );
                if SUPPRESS.load(Ordering::SeqCst) {
                    return LRESULT(1);
                }
            }
        }
        unsafe { CallNextHookEx(None, code, wparam, lparam) }
    }
}
