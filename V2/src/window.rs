//! What the island and the panel need from their windows and gpui does not
//! provide: a place, the front of the screen, clicks that leave the focus where
//! it is, and the messages of Windows.

use std::cell::Cell;

use gpui_kit::{
    App, AppContext, Bounds, Context, Pixels, Point, Size, Window, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, point, px,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{PtInRect, ScreenToClient},
        System::Threading::GetCurrentThreadId,
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Controls::WM_MOUSELEAVE,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::{
                EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_SYSTEM_MENUPOPUPEND,
                EVENT_SYSTEM_MENUPOPUPSTART, GW_HWNDPREV, GWL_STYLE, GetClassNameW, GetWindow,
                GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST,
                IsWindowVisible, MA_NOACTIVATE, PBT_APMRESUMEAUTOMATIC, RegisterWindowMessageW,
                SET_WINDOW_POS_FLAGS, SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SendMessageW, SetWindowLongPtrW,
                SetWindowPos, USER_DEFAULT_SCREEN_DPI, WINEVENT_OUTOFCONTEXT, WM_DISPLAYCHANGE,
                WM_DPICHANGED, WM_ENTERMENULOOP, WM_EXITMENULOOP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
                WM_NCDESTROY, WM_POWERBROADCAST, WM_RBUTTONUP, WM_TIMECHANGE, WM_TIMER, WS_CAPTION,
                WS_POPUP,
            },
        },
    },
    core::w,
};

use crate::system::{NOTIFICATION_ICON_MESSAGE, System};

/// The place of a surface of `size`: the middle of the top edge of the main
/// screen.
pub fn place_on_screen(size: Size<Pixels>, system: &dyn System, cx: &App) -> Bounds<Pixels> {
    let screen = system
        .screens(cx)
        .into_iter()
        .find(|screen| screen.is_main)
        .expect("Windows has a main screen")
        .bounds;
    let left = screen.center().x - size.width / 2.;
    Bounds::new(point(left, screen.top()), size)
}

pub fn options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: false,
        // `NativeWindow` shows the window, once it is in its place.
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

pub enum Event {
    /// The mouse pointer may have moved.
    PointerMove,
    PointerLeave,
    MenuClose,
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

#[derive(Clone, Copy, PartialEq)]
pub struct NativeWindow {
    hwnd: HWND,
}

impl NativeWindow {
    pub fn new<V: 'static>(
        window: &Window,
        on_event: fn(&mut V, Event, &mut Window, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Self {
        let this = cx.weak_entity();
        let async_cx = cx.to_async();
        let window_handle = window.window_handle();
        let on_event = move |event| {
            let this = this.clone();
            // Windows can send a message while the application is being updated.
            async_cx
                .spawn(async move |cx| {
                    cx.update_window(window_handle, |_, window, cx| {
                        this.update(cx, |this, cx| on_event(this, event, window, cx))
                    })
                })
                .detach();
        };

        let handle = HasWindowHandle::window_handle(window)
            .expect("an open window has a handle")
            .as_raw();
        let RawWindowHandle::Win32(handle) = handle else {
            unreachable!("the application runs on Windows");
        };
        let hwnd = HWND(handle.hwnd.get() as *mut _);

        unsafe {
            let listener = Box::into_raw(Box::new(Listener {
                on_event: Box::new(on_event),
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            }));

            // gpui creates a window with a caption, whose frame Windows draws
            // around the surface.
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let style = style & !(WS_CAPTION.0 as isize) | WS_POPUP.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);

            SetWindowSubclass(hwnd, Some(window_procedure), 0, listener as usize)
                .expect("the window belongs to this thread");
        }
        Self { hwnd }
    }

    pub fn hwnd(self) -> HWND {
        self.hwnd
    }

    /// Moves the window to `bounds`, in epx of the main screen.
    pub fn place(self, bounds: Bounds<Pixels>) {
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
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            )
            .expect("the window can be moved");
        }
    }

    pub fn show(self) {
        self.change(None, SWP_NOZORDER | SWP_SHOWWINDOW);
    }

    pub fn show_below(self, above: NativeWindow) {
        self.change(Some(above.hwnd), SWP_SHOWWINDOW);
    }

    pub fn hide(self) {
        self.change(None, SWP_NOZORDER | SWP_HIDEWINDOW);
    }

    fn bring_below(self, above: HWND) {
        self.change(Some(above), SET_WINDOW_POS_FLAGS(0));
    }

    /// Changes the window without moving or activating it.
    fn change(self, above: Option<HWND>, flags: SET_WINDOW_POS_FLAGS) {
        // Fails on a window that has just been closed.
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                above,
                0,
                0,
                0,
                0,
                flags | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        };
    }

    fn is_visible(self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) }.as_bool()
    }

    /// Whether `pointer`, in physical pixels, is in the place of the window.
    pub fn contains(self, pointer: POINT) -> bool {
        let mut place = RECT::default();
        unsafe {
            GetWindowRect(self.hwnd, &mut place).is_ok() && PtInRect(&place, pointer).as_bool()
        }
    }

    /// Asks for `Event::PointerLeave`, which comes at once when the mouse
    /// pointer has already left the window.
    pub fn track_pointer_leave(self) {
        let mut request = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd,
            dwHoverTime: 0,
        };
        // Fails on a window that has just been closed.
        let _ = unsafe { TrackMouseEvent(&mut request) };
    }
}

thread_local! {
    /// The windows of the island and of the panel, for the event hooks, which
    /// carry no data.
    static STACK: Cell<Option<(NativeWindow, NativeWindow)>> = const { Cell::new(None) };
}

/// Keeps the menu above the island, the island above the panel and the panel
/// above the other windows.
pub struct WindowStack {
    hooks: [HWINEVENTHOOK; 2],
}

impl WindowStack {
    pub fn new(island: NativeWindow, panel: NativeWindow) -> Self {
        STACK.set(Some((island, panel)));
        let hooks = unsafe {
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
        Self { hooks }
    }
}

impl Drop for WindowStack {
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
        // The menu keeps the moves of the mouse pointer for itself, but not the
        // timer that gpui runs while it is open.
        WM_MOUSEMOVE | WM_TIMER => (listener.on_event)(Event::PointerMove),
        WM_MOUSELEAVE => (listener.on_event)(Event::PointerLeave),
        WM_EXITMENULOOP => (listener.on_event)(Event::MenuClose),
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
    let Some((island, _)) = STACK.get() else {
        return;
    };
    let message = if event == EVENT_SYSTEM_MENUPOPUPSTART {
        WM_ENTERMENULOOP
    } else {
        WM_EXITMENULOOP
    };
    unsafe { SendMessageW(island.hwnd, message, Some(WPARAM(1)), None) };
}

/// Brings the island and the panel back above the windows that were placed
/// above them, except the menu, which stays above the island.
unsafe extern "system" fn on_window_order_change(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let Some((island, panel)) = STACK.get() else {
        return;
    };
    let lowest = if panel.is_visible() { panel } else { island };
    let mut menu = None;
    let mut is_covered = false;
    let mut above = unsafe { GetWindow(lowest.hwnd, GW_HWNDPREV) };
    while let Ok(hwnd) = above {
        let window = NativeWindow { hwnd };
        if is_menu(hwnd) {
            menu = Some(window);
        } else if window != island && window.is_visible() {
            is_covered = true;
        }
        above = unsafe { GetWindow(hwnd, GW_HWNDPREV) };
    }
    if !is_covered {
        return;
    }
    if let Some(menu) = menu {
        menu.bring_below(HWND_TOPMOST);
    }
    island.bring_below(menu.map_or(HWND_TOPMOST, |menu| menu.hwnd));
    panel.bring_below(island.hwnd);
}
