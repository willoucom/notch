//! What the island needs from its window and gpui does not provide: a place, the
//! front of the screen, clicks that go through it, and the messages of Windows.

use std::cell::Cell;

use gpui_kit::{Bounds, Pixels, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE,
            GetWindow, GetWindowLongPtrW, HWND_TOPMOST, IsWindowVisible, LWA_ALPHA,
            PBT_APMRESUMEAUTOMATIC, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, USER_DEFAULT_SCREEN_DPI,
            WINEVENT_OUTOFCONTEXT, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_NCDESTROY,
            WM_POWERBROADCAST, WM_TIMECHANGE, WS_CAPTION, WS_EX_LAYERED, WS_EX_TRANSPARENT,
            WS_POPUP,
        },
    },
};

type OnChange = Box<dyn Fn()>;

thread_local! {
    /// The window of the island, for the event hook, which carries no data.
    static ISLAND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

pub struct NativeWindow {
    hwnd: HWND,
    order_hook: HWINEVENTHOOK,
}

impl NativeWindow {
    /// `on_change` runs when the screens or the clock of Windows change.
    pub fn new(window: &Window, on_change: impl Fn() + 'static) -> Self {
        let handle = HasWindowHandle::window_handle(window)
            .expect("an open window has a handle")
            .as_raw();
        let RawWindowHandle::Win32(handle) = handle else {
            unreachable!("the application runs on Windows");
        };
        let hwnd = HWND(handle.hwnd.get() as *mut _);
        ISLAND.set(hwnd);

        let on_change: *mut OnChange = Box::into_raw(Box::new(Box::new(on_change)));
        let order_hook = unsafe {
            // gpui creates a window with a caption, whose frame Windows draws
            // around the island.
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let style = style & !(WS_CAPTION.0 as isize) | WS_POPUP.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);

            // Windows gives the clicks to the window below a window that has
            // both styles.
            let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let ex_style = ex_style | (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style);
            // A layered window shows nothing until it is given an opacity.
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)
                .expect("the window of the island is layered");

            SetWindowSubclass(hwnd, Some(window_procedure), 0, on_change as usize)
                .expect("the window belongs to this thread");
            SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_REORDER,
                None,
                Some(on_window_order_change),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        Self { hwnd, order_hook }
    }

    /// Moves the window to `bounds`, in epx of the main screen.
    pub fn place(&self, bounds: Bounds<Pixels>) {
        unsafe {
            let scale = GetDpiForWindow(self.hwnd) as f32 / USER_DEFAULT_SCREEN_DPI as f32;
            let physical = |length: Pixels| (f32::from(length) * scale).round() as i32;
            SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                physical(bounds.left()),
                physical(bounds.top()),
                physical(bounds.size.width),
                physical(bounds.size.height),
                SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
            .expect("the window of the island can be moved");
        }
    }
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWinEvent(self.order_hook) };
    }
}

unsafe extern "system" fn window_procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    on_change: usize,
) -> LRESULT {
    let on_change = on_change as *mut OnChange;
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    match message {
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_TIMECHANGE => unsafe { (*on_change)() },
        WM_POWERBROADCAST if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize => unsafe {
            (*on_change)()
        },
        WM_NCDESTROY => drop(unsafe { Box::from_raw(on_change) }),
        _ => {}
    }
    result
}

/// Brings the island back above the windows that were placed above it.
unsafe extern "system" fn on_window_order_change(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let island = ISLAND.get();
    let mut above = unsafe { GetWindow(island, GW_HWNDPREV) };
    while let Ok(window) = above {
        if unsafe { IsWindowVisible(window) }.as_bool() {
            let _ = unsafe {
                SetWindowPos(
                    island,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                )
            };
            return;
        }
        above = unsafe { GetWindow(window, GW_HWNDPREV) };
    }
}
