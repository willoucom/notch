//! What the island needs from its window and gpui does not provide: a place, the
//! front of the screen, clicks that leave the focus where it is, and the
//! messages of Windows.

use std::cell::Cell;

use gpui_kit::{Bounds, Pixels, Point, Window, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        Graphics::Gdi::ScreenToClient,
        System::Threading::GetCurrentThreadId,
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::{
                EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_SYSTEM_MENUPOPUPEND,
                EVENT_SYSTEM_MENUPOPUPSTART, GW_HWNDPREV, GWL_STYLE, GetClassNameW, GetWindow,
                GetWindowLongPtrW, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible,
                MA_NOACTIVATE, PBT_APMRESUMEAUTOMATIC, RegisterWindowMessageW, SWP_FRAMECHANGED,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW,
                SetWindowLongPtrW, SetWindowPos, USER_DEFAULT_SCREEN_DPI, WINEVENT_OUTOFCONTEXT,
                WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERMENULOOP, WM_EXITMENULOOP,
                WM_MOUSEACTIVATE, WM_NCDESTROY, WM_POWERBROADCAST, WM_RBUTTONUP, WM_TIMECHANGE,
                WS_CAPTION, WS_POPUP,
            },
        },
    },
    core::w,
};

use crate::system::NOTIFICATION_ICON_MESSAGE;

pub enum Event {
    /// The screens or the clock of Windows changed.
    DataChange,
    /// The place of the mouse pointer, in the coordinates of the window.
    NotificationIconRightClick(Point<Pixels>),
    TaskbarRestart,
}

struct Listener {
    on_event: Box<dyn Fn(Event)>,
    taskbar_created: u32,
}

thread_local! {
    /// The window of the island, for the event hook, which carries no data.
    static ISLAND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
}

pub struct NativeWindow {
    hwnd: HWND,
    hooks: [HWINEVENTHOOK; 2],
}

impl NativeWindow {
    pub fn new(window: &Window, on_event: impl Fn(Event) + 'static) -> Self {
        let handle = HasWindowHandle::window_handle(window)
            .expect("an open window has a handle")
            .as_raw();
        let RawWindowHandle::Win32(handle) = handle else {
            unreachable!("the application runs on Windows");
        };
        let hwnd = HWND(handle.hwnd.get() as *mut _);
        ISLAND.set(hwnd);

        let hooks = unsafe {
            let listener = Box::into_raw(Box::new(Listener {
                on_event: Box::new(on_event),
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            }));

            // gpui creates a window with a caption, whose frame Windows draws
            // around the island.
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let style = style & !(WS_CAPTION.0 as isize) | WS_POPUP.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);

            SetWindowSubclass(hwnd, Some(window_procedure), 0, listener as usize)
                .expect("the window belongs to this thread");
            let order_hook = SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_REORDER,
                None,
                Some(on_window_order_change),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            let menu_hook = SetWinEventHook(
                EVENT_SYSTEM_MENUPOPUPSTART,
                EVENT_SYSTEM_MENUPOPUPEND,
                None,
                Some(on_menu_change),
                0,
                GetCurrentThreadId(),
                WINEVENT_OUTOFCONTEXT,
            );
            [order_hook, menu_hook]
        };
        Self { hwnd, hooks }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Shows the window at `bounds`, in epx of the main screen.
    pub fn place(&self, bounds: Bounds<Pixels>) {
        unsafe {
            let scale = scale(self.hwnd);
            let physical = |length: Pixels| (f32::from(length) * scale).round() as i32;
            SetWindowPos(
                self.hwnd,
                None,
                physical(bounds.left()),
                physical(bounds.top()),
                physical(bounds.size.width),
                physical(bounds.size.height),
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            )
            .expect("the window of the island can be moved");
        }
    }
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        for hook in self.hooks {
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    }
}

/// Physical pixels per epx.
fn scale(window: HWND) -> f32 {
    unsafe { GetDpiForWindow(window) as f32 / USER_DEFAULT_SCREEN_DPI as f32 }
}

unsafe extern "system" fn window_procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    listener: usize,
) -> LRESULT {
    if message == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    let listener = listener as *mut Listener;
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    if message == WM_NCDESTROY {
        drop(unsafe { Box::from_raw(listener) });
        return result;
    }
    let listener = unsafe { &*listener };
    match message {
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_TIMECHANGE => (listener.on_event)(Event::DataChange),
        WM_POWERBROADCAST if wparam.0 == PBT_APMRESUMEAUTOMATIC as usize => {
            (listener.on_event)(Event::DataChange)
        }
        NOTIFICATION_ICON_MESSAGE if low_word(lparam.0) as u32 == WM_RBUTTONUP => {
            let mut pointer = POINT {
                x: low_word(wparam.0 as isize).into(),
                y: low_word(wparam.0 as isize >> 16).into(),
            };
            let _ = unsafe { ScreenToClient(hwnd, &mut pointer) };
            let epx = |length: i32| px(length as f32 / scale(hwnd));
            (listener.on_event)(Event::NotificationIconRightClick(point(
                epx(pointer.x),
                epx(pointer.y),
            )));
        }
        _ if message == listener.taskbar_created => (listener.on_event)(Event::TaskbarRestart),
        _ => {}
    }
    result
}

/// Signed: the coordinates of a screen can be negative.
fn low_word(value: isize) -> i16 {
    value as i16
}

/// Whether `window` is the menu of the application.
fn is_menu(window: HWND) -> bool {
    let mut class = [0; 32];
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length]) == "#32768"
        && unsafe { GetWindowThreadProcessId(window, None) == GetCurrentThreadId() }
}

fn bring_below(window: HWND, above: HWND) {
    let _ = unsafe {
        SetWindowPos(
            window,
            Some(above),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    };
}

/// Tells gpui that the menu opens and closes: gpui then goes on running its
/// tasks, such as the clock, while the menu holds the thread. `NativeMenu`
/// opens the menu without these messages of Windows.
unsafe extern "system" fn on_menu_change(
    _: HWINEVENTHOOK,
    event: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let message = if event == EVENT_SYSTEM_MENUPOPUPSTART {
        WM_ENTERMENULOOP
    } else {
        WM_EXITMENULOOP
    };
    unsafe { SendMessageW(ISLAND.get(), message, Some(WPARAM(1)), None) };
}

/// Brings the island back above the windows that were placed above it, except
/// the menu, which stays above the island.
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
    let mut menu = None;
    let mut is_covered = false;
    let mut above = unsafe { GetWindow(island, GW_HWNDPREV) };
    while let Ok(window) = above {
        if is_menu(window) {
            menu = Some(window);
        } else if unsafe { IsWindowVisible(window) }.as_bool() {
            is_covered = true;
        }
        above = unsafe { GetWindow(window, GW_HWNDPREV) };
    }
    if !is_covered {
        return;
    }
    if let Some(menu) = menu {
        bring_below(menu, HWND_TOPMOST);
    }
    bring_below(island, menu.unwrap_or(HWND_TOPMOST));
}
