//! Alt + wheel on Windows: letting Alt go with no other key pressed since puts the window in menu mode, and the
//! next key goes to the window menu. A wheel is no key to Windows, and nsh 0.11 swallows Alt's release only
//! after Alt + a key it took. So the app gives its window another key.

/// A wheel turned with Alt held did something of the app's: letting Alt go opens no menu. Nothing on another OS.
pub(crate) fn alt_wheel_used() {
    #[cfg(target_os = "windows")]
    windows::press_no_key();
}

#[cfg(target_os = "windows")]
mod windows {
    use nsh_platform_windows::windows::Win32::Foundation::{LPARAM, WPARAM};
    use nsh_platform_windows::windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    /// A virtual key no keyboard has (0xE8 is unassigned): nothing is bound to it and it types nothing.
    const NO_KEY: usize = 0xE8; // token-ok: Win32 virtual key code
    /// `lParam` of the key pressed once with Alt held (bit 29), and of its release (bits 30 and 31 too).
    const DOWN: isize = 1 | 1 << 29;
    const UP: isize = DOWN | 1 << 30 | 1 << 31;

    /// Posts [`NO_KEY`] to the app's window in front, not to the keyboard: with another app in front, Alt's
    /// release is that app's. The handlers run off the window's thread, so `GetFocus` would find none.
    pub(super) fn press_no_key() {
        // SAFETY: plain calls; `process` outlives the call that writes it, and a window that is gone by
        // now makes the posts fail.
        unsafe {
            let window = GetForegroundWindow();
            let mut process = 0u32;
            GetWindowThreadProcessId(window, Some(&mut process));
            if process != std::process::id() {
                return;
            }
            let _ = PostMessageW(Some(window), WM_SYSKEYDOWN, WPARAM(NO_KEY), LPARAM(DOWN));
            let _ = PostMessageW(Some(window), WM_SYSKEYUP, WPARAM(NO_KEY), LPARAM(UP));
        }
    }
}
