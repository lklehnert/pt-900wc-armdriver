#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    if let Err(error) = ui::run() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
        let message = format!("Bandwerk konnte nicht gestartet werden.\n\n{error:#}\0")
            .encode_utf16()
            .collect::<Vec<_>>();
        let title = [66, 97, 110, 100, 119, 101, 114, 107, 0];
        // The UTF-16 buffers are terminated and live throughout the Win32 call.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                title.as_ptr(),
                MB_ICONERROR,
            );
        }
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Bandwerk benötigt Windows 11.");
}
