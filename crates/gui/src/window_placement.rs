//! Initial restored placement using the Windows monitor work area.
use slint::winit_030::{
    WinitWindowAccessor,
    winit::{
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::Window,
    },
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{
            GetClientRect, GetWindowRect, IsIconic, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER,
            SetWindowPos,
        },
    },
};

pub(crate) fn fit_startup(window: &slint::Window) {
    window.with_winit_window(|window| fit(window, window));
}

pub(crate) fn fit_details(child: &slint::Window, parent: &slint::Window) {
    child.with_winit_window(|child| parent.with_winit_window(|parent| fit(child, parent)));
}

fn hwnd(window: &Window) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as HWND),
        _ => None,
    }
}

#[expect(
    unsafe_code,
    reason = "Read and place existing Winit HWNDs on their owning UI thread"
)]
fn fit(window: &Window, reference: &Window) {
    let (Some(window), Some(reference)) = (hwnd(window), hwnd(reference)) else {
        return;
    };
    let mut monitor = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or_default(),
        ..Default::default()
    };
    // SAFETY: Both HWNDs come from live windows borrowed for this call. The monitor
    // and geometry queries write only to initialized Win32 structures.
    unsafe {
        if IsIconic(window) != 0 || IsZoomed(window) != 0 {
            return;
        }
        let destination = MonitorFromWindow(reference, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(destination, &raw mut monitor) == 0 {
            return;
        }
        let dpi = GetDpiForWindow(window);
        let target_dpi = GetDpiForWindow(reference);
        let mut outer = RECT::default();
        let mut client = RECT::default();
        if dpi == 0
            || target_dpi == 0
            || GetWindowRect(window, &raw mut outer) == 0
            || GetClientRect(window, &raw mut client) == 0
        {
            return;
        }
        let client_width = at_dpi(client.right, dpi, target_dpi);
        let client_height = at_dpi(client.bottom, dpi, target_dpi);
        let horizontal_frame = at_dpi(outer.right - outer.left - client.right, dpi, target_dpi);
        let vertical_frame = at_dpi(outer.bottom - outer.top - client.bottom, dpi, target_dpi);
        let work = monitor.rcWork;
        let bounds = fitted(
            work,
            outer,
            client_width + horizontal_frame,
            client_height + vertical_frame,
        );
        if !apply(window, outer, bounds) {
            return;
        }

        // A monitor change can synchronously trigger WM_DPICHANGED. Winit
        // preserves the logical client size in that handler. Fit again using
        // the actual frame on the new monitor, including any menu height.
        if dpi != target_dpi
            && GetDpiForWindow(window) == target_dpi
            && GetWindowRect(window, &raw mut outer) != 0
            && GetClientRect(window, &raw mut client) != 0
        {
            let bounds = fitted(
                work,
                outer,
                client_width + outer.right - outer.left - client.right,
                client_height + outer.bottom - outer.top - client.bottom,
            );
            apply(window, outer, bounds);
        }
    }
}

fn at_dpi(pixels: i32, from: u32, to: u32) -> i32 {
    i32::try_from((i64::from(pixels) * i64::from(to) + i64::from(from) / 2) / i64::from(from))
        .unwrap_or(i32::MAX)
}

fn fitted(work: RECT, outer: RECT, width: i32, height: i32) -> RECT {
    let width = width.min(work.right - work.left);
    let height = height.min(work.bottom - work.top);
    let left = outer.left.clamp(work.left, work.right - width);
    let top = outer.top.clamp(work.top, work.bottom - height);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

#[expect(
    unsafe_code,
    reason = "Set the bounds of a live HWND without activating it"
)]
fn apply(window: HWND, old: RECT, new: RECT) -> bool {
    if (old.left, old.top, old.right, old.bottom) == (new.left, new.top, new.right, new.bottom) {
        return true;
    }
    // SAFETY: The caller holds the Winit window alive. With SWP_NOZORDER,
    // the insertion handle is ignored.
    unsafe {
        SetWindowPos(
            window,
            std::ptr::null_mut(),
            new.left,
            new.top,
            new.right - new.left,
            new.bottom - new.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect([left, top, right, bottom]: [i32; 4]) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn restored_frame_fits_small_work_area() {
        let result = fitted(
            rect([0, 0, 1280, 672]),
            rect([40, 50, 1336, 989]),
            1296,
            939,
        );
        assert_eq!(
            [result.left, result.top, result.right, result.bottom],
            [0, 0, 1280, 672]
        );
    }

    #[test]
    fn details_near_edge_fit_negative_asymmetric_work_area_at_target_dpi() {
        // A 750×600 client and a 16×39 frame at 96 DPI become a
        // 1125×900 client and a 24×59 frame at 144 DPI.
        let result = fitted(
            rect([-1490, 80, -220, 1110]),
            rect([-410, 110, 356, 749]),
            at_dpi(750, 96, 144) + at_dpi(16, 96, 144),
            at_dpi(600, 96, 144) + at_dpi(39, 96, 144),
        );
        assert_eq!(
            [result.left, result.top, result.right, result.bottom],
            [-1369, 110, -220, 1069]
        );
    }
}
