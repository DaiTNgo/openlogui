//! The mouse button still down after nsh said the press was cancelled. On Windows nsh 0.11 cancels a press when
//! the view it began on leaves the tree, as a list's row does once it has scrolled away, and says no more of the
//! pointer: a drag that outlives its row asks Windows itself.

/// Where the pointer is (y in the app's window in front, in points), while the button is still down there.
/// `None`: it is up, another app is in front, or this OS cancels no press for that reason.
pub(super) fn held_y() -> Option<f32> {
    #[cfg(any(test, feature = "testing"))]
    if let Some(y) = crate::diagnostics::probe::held_mouse() {
        return Some(y);
    }
    #[cfg(target_os = "windows")]
    return windows::held_y();
    #[cfg(not(target_os = "windows"))]
    None
}

#[cfg(target_os = "windows")]
mod windows {
    use nsh_platform_windows::windows::Win32::Foundation::POINT;
    use nsh_platform_windows::windows::Win32::Graphics::Gdi::ScreenToClient;
    use nsh_platform_windows::windows::Win32::UI::HiDpi::GetDpiForWindow;
    use nsh_platform_windows::windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use nsh_platform_windows::windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId, SM_SWAPBUTTON,
    };

    /// The dots per inch of a window at 100%.
    const DPI: f32 = 96.0; // token-ok: Win32 USER_DEFAULT_SCREEN_DPI

    pub(super) fn held_y() -> Option<f32> {
        // SAFETY: plain calls; `process` and `at` outlive the calls that write them, and a window that is gone
        // by now makes the calls fail.
        unsafe {
            let window = GetForegroundWindow();
            let mut process = 0u32;
            GetWindowThreadProcessId(window, Some(&mut process));
            if process != std::process::id() {
                return None;
            }
            // The keys are the buttons of the hand, not of what they do: a left-handed mouse selects with the right one.
            let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
            // The sign bit: down now.
            if GetAsyncKeyState(i32::from(button.0)) >= 0 {
                return None;
            }
            let mut at = POINT::default();
            GetCursorPos(&mut at).ok()?;
            let dpi = GetDpiForWindow(window);
            if dpi == 0 || !ScreenToClient(window, &mut at).as_bool() {
                return None;
            }
            Some(at.y as f32 * DPI / dpi as f32)
        }
    }
}
