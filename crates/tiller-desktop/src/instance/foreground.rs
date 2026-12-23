#[cfg(windows)]
#[allow(unsafe_code)]
pub fn hand_over_to(process: u32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

    let _the_window_flashes_if_refused = unsafe { AllowSetForegroundWindow(process) };
}

#[cfg(not(windows))]
pub fn hand_over_to(_: u32) {}
