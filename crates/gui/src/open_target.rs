//! Open a trusted local path or a validated web address through the desktop.
use std::{ffi::OsStr, io};

#[cfg(target_os = "windows")]
#[expect(
    unsafe_code,
    reason = "Call the Windows Shell API with a scoped STA and live UTF-16 buffers"
)]
pub(crate) fn open(target: &OsStr, parent: Option<&slint::Window>) -> io::Result<()> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{os::windows::ffi::OsStrExt, ptr};
    use windows_sys::Win32::{
        Foundation::HWND,
        System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
        },
        UI::{
            Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    let cb_size = u32::try_from(size_of::<SHELLEXECUTEINFOW>()).map_err(io::Error::other)?;
    let target: Vec<_> = target.encode_wide().chain([0]).collect();
    let verb: Vec<_> = "open".encode_utf16().chain([0]).collect();
    let hwnd = parent
        .and_then(
            |window| match window.window_handle().window_handle().ok()?.as_raw() {
                RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
                _ => None,
            },
        )
        .unwrap_or(ptr::null_mut());
    let apartment = unsafe {
        CoInitializeEx(
            ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).cast_unsigned(),
        )
    };
    if apartment < 0 {
        return Err(io::Error::other(format!(
            "Windows COM initialization failed ({apartment:#x})"
        )));
    }
    let mut execute = SHELLEXECUTEINFOW {
        cbSize: cb_size,
        hwnd,
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
        lpFile: target.as_ptr(),
        lpVerb: verb.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // Both successful apartment initialization results require a matching
    // uninitialize. Capture the Shell error before another Windows call.
    let success = unsafe { ShellExecuteExW(&raw mut execute) };
    let result = if success == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    };
    unsafe { CoUninitialize() };
    result
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn open(target: &OsStr, _parent: Option<&slint::Window>) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(not(target_os = "macos"))]
    let opener = "xdg-open";
    std::process::Command::new(opener).arg(target).spawn()?;
    Ok(())
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    #[test]
    fn windows_shell_returns_an_immediate_missing_target_error() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("missing-reference.txt");
        let error = super::open(missing.as_os_str(), None).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}
