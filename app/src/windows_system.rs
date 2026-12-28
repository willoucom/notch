use std::{
    cell::{Cell, RefCell},
    env,
    ffi::{OsString, c_void},
    panic,
    path::PathBuf,
    ptr,
    sync::atomic::{AtomicBool, Ordering},
    thread::LocalKey,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use arboard::Clipboard;
use slint::{
    ComponentHandle, PhysicalPosition, PlatformError, Timer,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            event::WindowEvent,
            platform::windows::{CornerPreference, WindowAttributesExtWindows, WindowExtWindows},
            raw_window_handle::{HasWindowHandle, RawWindowHandle},
            window::{Window, WindowAttributes},
        },
    },
};
use windows::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, FILETIME, GetLastError, HANDLE, HWND,
            LPARAM, LRESULT, RECT, SYSTEMTIME, WPARAM,
        },
        Globalization::{GetLocaleInfoEx, LOCALE_SSHORTDATE, LOCALE_SSHORTTIME},
        Graphics::Gdi::{
            CreateRectRgn, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromWindow, SetWindowRgn,
        },
        NetworkManagement::IpHelper::NotifyNetworkConnectivityHintChange,
        Networking::WinSock::{
            NL_NETWORK_CONNECTIVITY_HINT, NetworkConnectivityLevelHintInternetAccess,
        },
        System::{
            Power::{DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification},
            Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW},
            SystemInformation::GetLocalTime,
            Threading::CreateMutexW,
            Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx},
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW},
            WindowsAndMessaging::{
                CHILDID_SELF, DEVICE_NOTIFY_CALLBACK, ENDSESSION_CLOSEAPP,
                EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, GWL_EXSTYLE, GWL_STYLE,
                GWLP_HWNDPARENT, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW,
                GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST, IsZoomed,
                MONITORINFOF_PRIMARY, OBJID_WINDOW, PBT_APMRESUMEAUTOMATIC, STYLESTRUCT,
                SW_SHOWNORMAL, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, USER_DEFAULT_SCREEN_DPI,
                WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_DISPLAYCHANGE, WM_ENDSESSION,
                WM_NCACTIVATE, WM_STYLECHANGING, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::{IslandWindow, KeptSignIn, NotificationWindow, Panicked, Screen, System, credentials};

/// Whether this is the development version: Cargo enables the debug assertions
/// in its `dev` profile, and not in its `release` profile.
const DEVELOPMENT_VERSION: bool = cfg!(debug_assertions);

/// The name that tells this version from the other one: the one of its folder
/// of settings and of its log file, of its startup entry, of its credentials and
/// of the class of its windows.
pub const VERSION_NAME: &str = if DEVELOPMENT_VERSION {
    "Notch-dev"
} else {
    "Notch"
};

/// The registry key of the startup entries of the user.
const STARTUP_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

/// The distance between the top edge of the main screen and the notification,
/// in epx.
const NOTIFICATION_TOP: f32 = 32.;

/// The classes of the windows of Windows itself that can cover a screen: the
/// desktop, the views of the open windows, then the start menu, the search and
/// the lock screen. In the foreground, the window of an application of the
/// Microsoft Store has another class, the one of its frame.
const SHELL_CLASSES: [&str; 4] = [
    "Progman",
    "WorkerW",
    "XamlExplorerHostIslandWindow",
    "Windows.UI.Core.CoreWindow",
];

/// The attributes with which the application creates each of its windows.
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    // The installer finds the production version with it.
    let attributes = attributes.with_class_name(VERSION_NAME);
    if CREATING_NOTIFICATION.get() {
        // It does not take the focus when it is displayed, and the notification
        // draws its own corners.
        attributes
            .with_active(false)
            .with_corner_preference(CornerPreference::DoNotRound)
    } else {
        attributes
    }
}

/// Windows itself, through its API.
pub struct WindowsSystem;

impl System for WindowsSystem {
    fn take_single_instance(&self) -> bool {
        let mutex = if DEVELOPMENT_VERSION {
            w!("Local\\Notch-dev")
        } else {
            w!("Local\\Notch")
        };
        // Never closed: Windows releases the mutex when the process ends.
        unsafe { CreateMutexW(None, false, mutex) }
            .expect("Windows creates or opens the mutex of this version");
        let error = unsafe { GetLastError() };
        error != ERROR_ALREADY_EXISTS
    }

    fn local_time(&self) -> SYSTEMTIME {
        unsafe { GetLocalTime() }
    }

    fn short_time_format(&self) -> String {
        regional_format(LOCALE_SSHORTTIME)
    }

    fn short_date_format(&self) -> String {
        regional_format(LOCALE_SSHORTDATE)
    }

    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn to_local_time(&self, time: SystemTime) -> SYSTEMTIME {
        let since_1970 = time
            .duration_since(UNIX_EPOCH)
            .expect("the time is after 1970");
        // Windows counts the time in units of 100 ns.
        let intervals =
            (SECONDS_FROM_1601_TO_1970 * 10_000_000) + (since_1970.as_nanos() / 100) as u64;
        let time = FILETIME {
            dwLowDateTime: intervals as u32,
            dwHighDateTime: (intervals >> 32) as u32,
        };
        let mut universal = SYSTEMTIME::default();
        let mut local = SYSTEMTIME::default();
        unsafe {
            FileTimeToSystemTime(&time, &mut universal).expect("Windows converts the time");
            SystemTimeToTzSpecificLocalTimeEx(None, &universal, &mut local)
                .expect("Windows converts the time to its time zone");
        }
        local
    }

    fn settings_file(&self) -> PathBuf {
        version_folder().join("settings.json")
    }

    fn log_file(&self) -> PathBuf {
        version_folder().join("notch.log")
    }

    fn watch_panics(&self, panicked: Panicked) {
        let default_hook = panic::take_hook();
        panic::set_hook(Box::new(move |panic| {
            panicked(unsafe { GetLocalTime() }, panic);
            default_hook(panic);
        }));
    }

    fn write_startup_entry(&self) {
        let executable = env::current_exe().expect("Windows gives the path of the executable");
        let mut command = OsString::from("\"");
        command.push(executable);
        command.push("\"");
        let command = HSTRING::from(command);
        // With the final zero, which a string of the registry holds.
        let size = (command.len() + 1) * size_of::<u16>();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                STARTUP_KEY,
                &HSTRING::from(VERSION_NAME),
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                size as u32,
            )
        }
        .ok()
        .expect("Windows writes the startup entry");
    }

    fn delete_startup_entry(&self) {
        let error = unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, STARTUP_KEY, &HSTRING::from(VERSION_NAME))
        };
        if error != ERROR_FILE_NOT_FOUND {
            error.ok().expect("Windows deletes the startup entry");
        }
    }

    fn kept_sign_ins(&self, source: &str) -> Vec<KeptSignIn> {
        credentials::read_all(source)
    }

    fn keep_sign_in(&self, source: &str, kept: &KeptSignIn) {
        credentials::write(source, kept);
    }

    fn delete_sign_in(&self, source: &str, address: &str) {
        credentials::delete(source, address);
    }

    fn open_in_browser(&self, url: &str) {
        // When it fails, Windows itself tells the user.
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                &HSTRING::from(url),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
    }

    fn copy_to_clipboard(&self, text: &str) {
        // It fails while another application keeps the clipboard open: the text
        // stays displayed, and the user can copy it again.
        let _ = Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text));
    }

    fn place(&self, island: &IslandWindow) {
        let weak = island.as_weak();
        slint::spawn_local(async move {
            let island = weak.unwrap();
            let window = island
                .window()
                .winit_window()
                .await
                .expect("the window is a winit window");
            // The island draws its own corners.
            window.set_corner_preference(CornerPreference::DoNotRound);
            window.set_skip_taskbar(true);
            hide_from_alt_tab(hwnd(&window));
            prevent_frame_drawing(hwnd(&window));
            fit_main_screen(&window, &island);
            let weak = island.as_weak();
            PLACE_CHANGED.set(Some(Box::new(move || {
                if let Some(island) = weak.upgrade() {
                    island
                        .window()
                        .with_winit_window(|window| fit_main_screen(window, &island));
                }
            })));
            watch_window(&island);
            watch_screens(hwnd(&window));
        })
        .expect("the event loop is available");
    }

    fn set_region(&self, island: &IslandWindow, panel_displayed: bool) {
        // Before Windows has created the window, there is no region to set:
        // `place` sets it once the window exists.
        island
            .window()
            .with_winit_window(|window| set_window_region(window, island, panel_displayed));
    }

    fn bring_to_front(&self, island: &IslandWindow) {
        put_in_front(island.window());
    }

    fn create_notification(
        &self,
        island: &IslandWindow,
    ) -> Result<NotificationWindow, PlatformError> {
        CREATING_NOTIFICATION.set(true);
        let notification = NotificationWindow::new();
        CREATING_NOTIFICATION.set(false);
        let notification = notification?;
        let (weak, weak_island) = (notification.as_weak(), island.as_weak());
        slint::spawn_local(async move {
            let (notification, island) = (weak.unwrap(), weak_island.unwrap());
            let owner = island
                .window()
                .winit_window()
                .await
                .expect("the window is a winit window");
            let window = notification
                .window()
                .winit_window()
                .await
                .expect("the window is a winit window");
            // Windows keeps an owned window in front of its owner.
            unsafe { SetWindowLongPtrW(hwnd(&window), GWLP_HWNDPARENT, hwnd(&owner).0 as isize) };
            keep_tool_window(hwnd(&window));
            prevent_frame_drawing(hwnd(&window));
        })
        .expect("the event loop is available");
        Ok(notification)
    }

    fn place_notification(&self, island: &IslandWindow, notification: &NotificationWindow) {
        // The island is centered in its window, whose top edge is the one of
        // the main screen.
        let origin = island.window().position();
        let scale = island.window().scale_factor();
        let width = island.window().size().width as f32;
        let left = (width - notification.get_notification_width() * scale) / 2.;
        let top = NOTIFICATION_TOP * scale;
        notification.window().set_position(PhysicalPosition::new(
            origin.x + left.round() as i32,
            origin.y + top.round() as i32,
        ));
    }

    fn bring_notification_to_front(&self, notification: &NotificationWindow) {
        put_in_front(notification.window());
    }

    fn watch_foreground(&self, came: Box<dyn Fn()>) {
        FOREGROUND_CAME.set(Some(came));
        // Windows calls an out-of-context hook from the event loop of this
        // thread.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_came),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        assert!(
            !hook.is_invalid(),
            "Windows lets the application watch the foreground window"
        );
    }

    fn full_screen_application(&self) -> Option<Screen> {
        let window = unsafe { GetForegroundWindow() };
        // Windows has no foreground window while the focus changes, and the
        // one it had can be closed at any time.
        if window.is_invalid() || SHELL_CLASSES.contains(&class_name(window).as_str()) {
            return None;
        }
        let mut place = RECT::default();
        unsafe { GetWindowRect(window, &mut place) }.ok()?;
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
        }
        .ok()
        .ok()?;
        let screen = monitor.rcMonitor;
        let covers = place.left <= screen.left
            && place.top <= screen.top
            && place.right >= screen.right
            && place.bottom >= screen.bottom;
        // The borders of a maximized window are outside the screen: without a
        // taskbar, it covers the screen, but it is not in full screen.
        let maximized = unsafe { IsZoomed(window) }.as_bool() && place != screen;
        if !covers || maximized {
            None
        } else if monitor.dwFlags & MONITORINFOF_PRIMARY != 0 {
            Some(Screen::Main)
        } else {
            Some(Screen::Other)
        }
    }

    fn watch_full_screen(&self, changed: Box<dyn Fn()>) {
        FULL_SCREEN_CHANGED.set(Some(changed));
        // The windows of this process too: when one of them comes to the
        // foreground, the full-screen application leaves it.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(foreground_changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        assert!(
            !hook.is_invalid(),
            "Windows lets the application watch the foreground window"
        );
        watch_foreground_place();
    }

    fn watch_resume(&self, resumed: Box<dyn Fn()>) {
        RESUMED.set(Some(resumed));
        // Never freed: Windows calls the callback until the process ends.
        let parameters = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(power_changed),
            Context: ptr::null_mut(),
        }));
        let mut registration = ptr::null_mut();
        unsafe {
            PowerRegisterSuspendResumeNotification(
                DEVICE_NOTIFY_CALLBACK,
                HANDLE(ptr::from_mut(parameters).cast()),
                &mut registration,
            )
        }
        .ok()
        .expect("Windows lets the application watch the sleep");
    }

    fn watch_network(&self, returned: Box<dyn Fn()>) {
        NETWORK_RETURNED.set(Some(returned));
        let mut registration = HANDLE::default();
        unsafe {
            NotifyNetworkConnectivityHintChange(
                Some(connectivity_changed),
                None,
                // Windows first gives the current connectivity.
                1,
                &mut registration,
            )
        }
        .ok()
        .expect("Windows lets the application watch the network");
    }

    fn watch_session_end(&self, island: &IslandWindow, ended: Box<dyn Fn()>) {
        SESSION_ENDED.set(Some(ended));
        let weak = island.as_weak();
        slint::spawn_local(async move {
            let window = weak
                .unwrap()
                .window()
                .winit_window()
                .await
                .expect("the window is a winit window");
            watch_session(hwnd(&window));
        })
        .expect("the event loop is available");
    }

    fn stop(&self) {
        slint::quit_event_loop().expect("the event loop runs");
    }
}

thread_local! {
    /// Whether the window under creation is the one of the notification: the
    /// attributes do not tell which window they are for.
    static CREATING_NOTIFICATION: Cell<bool> = const { Cell::new(false) };
    /// The callback of `watch_foreground`: a hook of Windows carries no data.
    static FOREGROUND_CAME: Callback = const { RefCell::new(None) };
    /// Fits the island to the main screen again: the messages of Windows carry
    /// no data of the application.
    static PLACE_CHANGED: Callback = const { RefCell::new(None) };
    /// The callback of `watch_full_screen`.
    static FULL_SCREEN_CHANGED: Callback = const { RefCell::new(None) };
    /// The hook of `watch_foreground_place`.
    static PLACE_HOOK: Cell<HWINEVENTHOOK> = const { Cell::new(HWINEVENTHOOK(ptr::null_mut())) };
    /// The callback of `watch_resume`, which Windows does not call from the
    /// thread of the event loop.
    static RESUMED: Callback = const { RefCell::new(None) };
    /// The callback of `watch_network`, for the same reason.
    static NETWORK_RETURNED: Callback = const { RefCell::new(None) };
    /// The callback of `watch_session_end`.
    static SESSION_ENDED: Callback = const { RefCell::new(None) };
}

type Callback = RefCell<Option<Box<dyn Fn()>>>;

/// Whether the computer has access to the Internet. True until Windows gives
/// the current connectivity: the access can only return once it is lost.
static INTERNET_ACCESS: AtomicBool = AtomicBool::new(true);

/// Runs the callback in the thread of the event loop, from any thread.
fn call_from_event_loop(callback: &'static LocalKey<Callback>) {
    // It fails only once the event loop has stopped, with the application.
    let _ = slint::invoke_from_event_loop(|| {
        callback.with_borrow(|callback| {
            if let Some(callback) = callback {
                callback();
            }
        });
    });
}

unsafe extern "system" fn power_changed(_: *const c_void, event: u32, _: *const c_void) -> u32 {
    if event == PBT_APMRESUMEAUTOMATIC {
        call_from_event_loop(&RESUMED);
    }
    0
}

unsafe extern "system" fn connectivity_changed(
    _: *const c_void,
    connectivity: NL_NETWORK_CONNECTIVITY_HINT,
) {
    let access = connectivity.ConnectivityLevel == NetworkConnectivityLevelHintInternetAccess;
    let had_access = INTERNET_ACCESS.swap(access, Ordering::Relaxed);
    if access && !had_access {
        call_from_event_loop(&NETWORK_RETURNED);
    }
}

/// The folder of the files of this version, whether it exists or not.
fn version_folder() -> PathBuf {
    let app_data = env::var_os("APPDATA").expect("Windows sets APPDATA");
    PathBuf::from(app_data).join(VERSION_NAME)
}

/// The time between the origin of the clock of Windows and the Unix one.
const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;

/// This format of the regional settings of Windows.
fn regional_format(format: u32) -> String {
    // The longest format that Windows accepts, with its final zero.
    let mut text = [0u16; 80];
    let length = unsafe { GetLocaleInfoEx(PCWSTR::null(), format, Some(&mut text)) };
    assert!(length > 0, "Windows gives its regional formats");
    String::from_utf16_lossy(&text[..length as usize - 1])
}

unsafe extern "system" fn foreground_came(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    FOREGROUND_CAME.with_borrow(|came| {
        if let Some(came) = came {
            came();
        }
    });
}

unsafe extern "system" fn foreground_changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    watch_foreground_place();
    full_screen_changed();
}

unsafe extern "system" fn place_changed(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    // Windows also gives the moves of the caret and of the controls.
    if object == OBJID_WINDOW.0
        && child == CHILDID_SELF as i32
        && window == unsafe { GetForegroundWindow() }
    {
        full_screen_changed();
    }
}

fn full_screen_changed() {
    FULL_SCREEN_CHANGED.with_borrow(|changed| {
        if let Some(changed) = changed {
            changed();
        }
    });
}

/// Watches the place of the windows of the process in the foreground, in place
/// of the previous one: an application enters and leaves full screen without
/// leaving the foreground. The hook is limited to this process, because Windows
/// gives the moves of every object, the pointer included.
fn watch_foreground_place() {
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    let hook = if process == 0 {
        // No foreground window: 0 would watch every process.
        HWINEVENTHOOK::default()
    } else {
        unsafe {
            SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(place_changed),
                process,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        }
    };
    let previous = PLACE_HOOK.replace(hook);
    if !previous.is_invalid() {
        // It fails only when Windows has already removed the hook.
        let _ = unsafe { UnhookWinEvent(previous) };
    }
}

fn class_name(window: HWND) -> String {
    // The longest name that Windows accepts, with its final zero.
    let mut name = [0u16; 257];
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..length as usize])
}

/// Makes the window a tool window, which Alt+Tab does not list.
fn hide_from_alt_tab(hwnd: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let style = style & !(WS_EX_APPWINDOW.0 as isize) | WS_EX_TOOLWINDOW.0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
    }
}

/// Makes the window a tool window, and keeps it one: winit writes its own
/// styles each time it displays or hides the window.
fn keep_tool_window(hwnd: HWND) {
    unsafe extern "system" fn handle_message(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        if message == WM_STYLECHANGING && wparam.0 as i32 == GWL_EXSTYLE.0 {
            // Windows takes the styles that the window leaves there.
            let styles = unsafe { &mut *(lparam.0 as *mut STYLESTRUCT) };
            styles.styleNew = styles.styleNew & !WS_EX_APPWINDOW.0 | WS_EX_TOOLWINDOW.0;
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
    assert!(
        unsafe { SetWindowSubclass(hwnd, Some(handle_message), 0, 0) }.as_bool(),
        "Windows lets the window handle its messages"
    );
    hide_from_alt_tab(hwnd);
}

/// Prevents Windows from drawing the frame of the window: winit covers the
/// frame with the content of the window, but Windows still draws it, over this
/// content, when the window region or the focus changes.
fn prevent_frame_drawing(hwnd: HWND) {
    unsafe extern "system" fn handle_message(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        // With -1, Windows changes the focus without drawing the title bar,
        // which it draws even on a window without WS_CAPTION.
        let lparam = if message == WM_NCACTIVATE {
            LPARAM(-1)
        } else {
            lparam
        };
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) & !(WS_CAPTION.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        // Windows applies the new style to the frame.
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
        .expect("Windows removes the title bar");
    }
    assert!(
        unsafe { SetWindowSubclass(hwnd, Some(handle_message), 0, 0) }.as_bool(),
        "Windows lets the window handle its messages"
    );
}

/// Fits the island to the main screen each time the screens change: their
/// number, their resolution or which one is the main screen.
fn watch_screens(hwnd: HWND) {
    unsafe extern "system" fn handle_message(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        if message == WM_DISPLAYCHANGE {
            call_from_event_loop(&PLACE_CHANGED);
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
    assert!(
        unsafe { SetWindowSubclass(hwnd, Some(handle_message), 0, 0) }.as_bool(),
        "Windows lets the window handle its messages"
    );
}

/// Runs the callback of `watch_session_end` when Windows ends the session.
fn watch_session(hwnd: HWND) {
    unsafe extern "system" fn handle_message(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        // Without wparam, the end of the session is canceled. With
        // ENDSESSION_CLOSEAPP, an installer closes the application, and the
        // session goes on.
        if message == WM_ENDSESSION && wparam.0 != 0 && lparam.0 as u32 & ENDSESSION_CLOSEAPP == 0 {
            // At once: Windows can stop the process after this message.
            SESSION_ENDED.with_borrow(|ended| {
                if let Some(ended) = ended {
                    ended();
                }
            });
        }
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
    assert!(
        unsafe { SetWindowSubclass(hwnd, Some(handle_message), 0, 0) }.as_bool(),
        "Windows lets the window handle its messages"
    );
}

/// Tells Slint each time the pointer leaves the window: Slint ignores it while
/// it believes a button pressed, and the context menu can keep for itself the
/// release of the right button that opened it. Tells the island too, whether
/// the pointer enters or leaves. Fits the island to the main screen each time
/// Windows moves the window, or changes its size or its scale.
fn watch_window(island: &IslandWindow) {
    let weak = island.as_weak();
    island.window().on_winit_window_event(move |_, event| {
        let Some(island) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        match event {
            WindowEvent::CursorEntered { .. } => island.set_pointer_inside(true),
            WindowEvent::CursorLeft { .. } => {
                island.set_pointer_inside(false);
                let weak = weak.clone();
                // Once the event is over: Slint first handles the last move
                // of the pointer, which it holds back.
                Timer::single_shot(Duration::ZERO, move || {
                    if let Some(island) = weak.upgrade()
                        && !island.get_pointer_inside()
                    {
                        island
                            .window()
                            .dispatch_event(slint::platform::WindowEvent::PointerExited);
                    }
                });
            }
            // Once the event is over: Slint has then taken the new size and
            // the new scale.
            WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. } => call_from_event_loop(&PLACE_CHANGED),
            _ => {}
        }
        EventResult::Propagate
    });
}

/// Centers the window at the top of the main screen, adapts the window region
/// to its scale, and gives the island the height of the main screen.
fn fit_main_screen(window: &Window, island: &IslandWindow) {
    let scale =
        f64::from(unsafe { GetDpiForWindow(hwnd(window)) }) / f64::from(USER_DEFAULT_SCREEN_DPI);
    // Windows has not given its new scale to the window yet: a move would make
    // the window keep the wrong one. The change of scale calls this function
    // again.
    if window.scale_factor() != scale {
        return;
    }
    set_window_region(window, island, island.get_panel_displayed());
    let screen = window.primary_monitor().expect("Windows has a main screen");
    island.set_main_screen_height(screen.size().to_logical::<f32>(scale).height);
    let width = island.window().size().width as i32;
    let x = screen.position().x + (screen.size().width as i32 - width) / 2;
    let place = PhysicalPosition::new(x, screen.position().y);
    // Each move calls this function again.
    if island.window().position() != place {
        island.window().set_position(place);
    }
}

/// Makes the island the window region while the panel is not displayed, and
/// the whole window otherwise.
fn set_window_region(window: &Window, island: &IslandWindow, panel_displayed: bool) {
    let region = (!panel_displayed).then(|| {
        let island_width = island.get_island_width();
        let scale = window.scale_factor() as f32;
        let physical = |length: f32| (length * scale).round() as i32;
        let width = island.window().size().to_logical(scale).width;
        let left = (width - island_width) / 2.;
        unsafe {
            CreateRectRgn(
                physical(left),
                0,
                physical(left + island_width),
                physical(island.get_island_height()),
            )
        }
    });
    // Windows owns the region once it is set.
    assert!(
        unsafe { SetWindowRgn(hwnd(window), region, true) } != 0,
        "Windows sets the window region"
    );
}

/// Puts the window in front of the other ones, without giving it the focus.
fn put_in_front(window: &slint::Window) {
    // Before Windows has created the window, there is nothing to bring to the
    // front.
    let Some(hwnd) = window.with_winit_window(hwnd) else {
        return;
    };
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .expect("Windows puts the window in front");
}

/// The window of the island, once Windows has created it.
pub fn window_of(island: &IslandWindow) -> Option<HWND> {
    island.window().with_winit_window(hwnd)
}

fn hwnd(window: &Window) -> HWND {
    let handle = window.window_handle().expect("the window has a handle");
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        unreachable!("a window on Windows is a Win32 window");
    };
    HWND(handle.hwnd.get() as _)
}
