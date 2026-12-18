//! The test bench: runs the application on fixed data and checks the tests of
//! `specs-v2/structural/island.md`, `specs-v2/structural/panel.md`,
//! `specs-v2/structural/installer.md` and `specs-v2/domain/clock.md`.
//!
//! The windows are real, on a desktop of their own: the bench shows nothing on
//! the screen of the user and takes neither their focus nor their mouse.

use std::{
    cell::{Cell, RefCell},
    env,
    future::poll_fn,
    io::{self, Read},
    process::{self, Command, Stdio},
    rc::Rc,
    task::{Poll, Waker},
    thread,
    time::{Duration, Instant},
};

use design_system::{Accent, Color, Theme, island::island, panel::panel, typography::CAPTION};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, AsyncApp, Bounds, Context, IntoElement, ParentElement,
    Pixels, QuitMode, Render, Size, Styled, Task, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, div, point, px, rgb, size,
};
use notch::{
    island::Island,
    open,
    panel::Panel,
    system::{LocalTime, NOTIFICATION_ICON_MESSAGE, Screen, System},
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::{
    Win32::{
        Foundation::{CloseHandle, GENERIC_ALL, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Gdi::{IntersectRect, ScreenToClient},
        System::{
            StationsAndDesktops::{
                CreateDesktopW, DESKTOP_CONTROL_FLAGS, EnumDesktopWindows, SetThreadDesktop,
            },
            Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE},
        },
        UI::{
            Controls::WM_MOUSELEAVE,
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                GetActiveWindow, GetFocus, SetActiveWindow, SetFocus, VK_DOWN, VK_ESCAPE, VK_RETURN,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, EndMenu, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE,
                GetClassNameW, GetMenuItemCount, GetMenuStringW, GetWindow, GetWindowLongPtrW,
                GetWindowRect, HMENU, HTCLIENT, HWND_TOPMOST, IsWindowVisible, MA_ACTIVATE,
                MA_ACTIVATEANDEAT, MF_BYPOSITION, MN_GETHMENU, PostMessageW,
                RegisterWindowMessageW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW,
                SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE, WM_KEYDOWN, WM_LBUTTONDOWN,
                WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP,
                WM_TIMECHANGE, WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_OVERLAPPEDWINDOW, WS_VISIBLE, WindowFromPoint,
            },
        },
    },
    core::{BOOL, w},
};

const SCREEN_WIDTH: f32 = 1920.;
const SCREEN_HEIGHT: f32 = 1080.;

/// The window classes of gpui, for the island and the panel, and of the menus of
/// Windows.
const SURFACE: &str = "Zed::Window";
const MENU: &str = "#32768";

/// A position of the mouse pointer outside the island and the panel.
const OUTSIDE: POINT = POINT { x: 400, y: 300 };

/// The argument that makes the bench run the application alone, on fixed data.
const APPLICATION: &str = "application";

/// Set by `FixedData::end_minute`, read by the tasks of `minute_end`.
#[derive(Default)]
struct Minute {
    ended: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

#[derive(Clone, Copy)]
enum Pointer {
    At(POINT),
    OverIsland,
}

struct FixedData {
    time: Cell<LocalTime>,
    theme: Theme,
    minute: Rc<Minute>,
    pointer: Cell<Pointer>,
    /// The window, of the island or of the panel, that received the last move
    /// of the mouse pointer.
    pointed: Cell<Option<HWND>>,
    /// The notification area: the window of each icon.
    icons: RefCell<Vec<HWND>>,
}

impl FixedData {
    fn new(hour: u16, minute: u16, theme: Theme) -> Rc<Self> {
        Rc::new(Self {
            time: Cell::new(LocalTime { hour, minute }),
            theme,
            minute: Rc::default(),
            pointer: Cell::new(Pointer::At(OUTSIDE)),
            pointed: Cell::default(),
            icons: RefCell::default(),
        })
    }

    /// Moves the mouse pointer of the test bench, and sends what Windows sends
    /// when the one of the user moves.
    fn move_pointer(&self, to: POINT) {
        self.pointer.set(Pointer::At(to));
        let reached = surface_at(to);
        let left = self.pointed.replace(reached);
        unsafe {
            if let Some(left) = left
                && Some(left) != reached
            {
                SendMessageW(left, WM_MOUSELEAVE, None, None);
            }
            if let Some(reached) = reached {
                SendMessageW(reached, WM_MOUSEMOVE, None, Some(target(to).1));
            }
        }
    }

    fn end_minute(&self) {
        self.minute.ended.set(true);
        if let Some(waker) = self.minute.waker.take() {
            waker.wake();
        }
    }
}

impl System for FixedData {
    fn screens(&self, _: &App) -> Vec<Screen> {
        let screen_size = size(px(SCREEN_WIDTH), px(SCREEN_HEIGHT));
        vec![
            Screen {
                bounds: Bounds::new(point(px(SCREEN_WIDTH), px(0.)), screen_size),
                is_main: false,
            },
            Screen {
                bounds: Bounds::new(point(px(0.), px(0.)), screen_size),
                is_main: true,
            },
        ]
    }

    fn local_time(&self) -> LocalTime {
        self.time.get()
    }

    fn minute_end(&self, cx: &App) -> Task<()> {
        let minute = self.minute.clone();
        cx.foreground_executor().spawn(poll_fn(move |context| {
            if minute.ended.take() {
                return Poll::Ready(());
            }
            minute.waker.replace(Some(context.waker().clone()));
            Poll::Pending
        }))
    }

    fn theme(&self, _: &App) -> Theme {
        self.theme
    }

    fn accent(&self) -> Accent {
        accent()
    }

    fn mouse_pointer(&self) -> Option<POINT> {
        match self.pointer.get() {
            Pointer::At(position) => Some(position),
            // The notification icon belongs to the window of the island.
            Pointer::OverIsland => {
                let icons = self.icons.borrow();
                icons.first().map(|island| middle(rect(*island)))
            }
        }
    }

    fn add_notification_icon(&self, window: HWND) {
        self.icons.borrow_mut().push(window);
    }

    fn remove_notification_icon(&self, window: HWND) {
        self.icons.borrow_mut().retain(|icon| *icon != window);
    }
}

fn accent() -> Accent {
    Accent {
        light1: rgb(0x0091F8),
        light2: rgb(0x4CC2FF),
        light3: rgb(0x99EBFF),
        dark1: rgb(0x0067C0),
        dark2: rgb(0x003E92),
        dark3: rgb(0x001A68),
    }
}

/// What the specs expect: the shape of the island and the time in the middle,
/// built from the design system alone.
struct Expected {
    time: &'static str,
    theme: Theme,
}

impl Render for Expected {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = CAPTION
            .apply(div())
            .absolute()
            .top(px(8.))
            .left(px(0.))
            .right(px(0.))
            .text_center()
            .text_color(Color::TextFillColorPrimary.resolve(self.theme, &accent()))
            .child(self.time);
        island(self.theme, &accent()).relative().child(text)
    }
}

/// What the spec of the panel expects, built from the design system alone.
struct ExpectedPanel {
    theme: Theme,
}

impl Render for ExpectedPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        panel(self.theme, &accent())
    }
}

type Image = Vec<u8>;

fn capture(window: AnyWindowHandle, cx: &mut AsyncApp) -> Image {
    cx.update_window(window, |_, window, _| window.render_to_image())
        .expect("the window is open")
        .expect("the window is drawn")
        .into_raw()
}

async fn expected_image(time: &'static str, theme: Theme, cx: &mut AsyncApp) -> Image {
    image(Expected { time, theme }, size(px(200.), px(32.)), cx).await
}

async fn expected_panel(theme: Theme, cx: &mut AsyncApp) -> Image {
    image(ExpectedPanel { theme }, size(px(400.), px(96.)), cx).await
}

async fn image(view: impl Render, size: Size<Pixels>, cx: &mut AsyncApp) -> Image {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size,
        ))),
        titlebar: None,
        focus: false,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx
        .open_window(options, move |_, cx| cx.new(|_| view))
        .await
        .expect("the reference window opens");
    let image = capture(window.into(), cx);
    close(window.into(), cx).await;
    image
}

/// Lets Windows deliver its events until `condition` is met. The deadline only
/// ends a test that fails.
async fn until(what: &str, cx: &mut AsyncApp, mut condition: impl FnMut(&mut AsyncApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition(cx) {
        assert!(Instant::now() < deadline, "never happened: {what}");
        cx.background_executor()
            .timer(Duration::from_millis(1))
            .await;
    }
}

/// Lets the application handle the events it has already received: it handles
/// each of them in a few successive tasks.
async fn settle(cx: &mut AsyncApp) {
    for _ in 0..10 {
        cx.spawn(async |_| {}).await;
    }
}

async fn close(window: AnyWindowHandle, cx: &mut AsyncApp) {
    cx.update_window(window, |_, window, _| window.remove_window())
        .expect("the window is open");
    until("the window closes", cx, |_| {
        visible_windows(SURFACE).is_empty()
    })
    .await;
}

unsafe extern "system" fn collect(window: HWND, windows: LPARAM) -> BOOL {
    if unsafe { IsWindowVisible(window) }.as_bool() {
        unsafe { (*(windows.0 as *mut Vec<HWND>)).push(window) };
    }
    true.into()
}

fn class(window: HWND) -> String {
    let mut class = [0; 32];
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    String::from_utf16_lossy(&class[..length])
}

/// The visible windows of `class`.
fn visible_windows(of_class: &str) -> Vec<HWND> {
    let mut windows = Vec::new();
    // Fails on a desktop without any window.
    let _ = unsafe { EnumDesktopWindows(None, Some(collect), LPARAM(&raw mut windows as isize)) };
    windows.retain(|window| class(*window) == of_class);
    windows
}

fn rect(window: HWND) -> RECT {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(window, &mut rect) }.expect("the window exists");
    rect
}

fn is_visible(window: HWND) -> bool {
    unsafe { IsWindowVisible(window) }.as_bool()
}

fn native(window: AnyWindowHandle, cx: &mut AsyncApp) -> HWND {
    let handle = cx
        .update_window(window, |_, window, _| {
            HasWindowHandle::window_handle(window).map(|handle| handle.as_raw())
        })
        .expect("the window is open")
        .expect("an open window has a handle");
    let RawWindowHandle::Win32(handle) = handle else {
        unreachable!("the application runs on Windows");
    };
    HWND(handle.hwnd.get() as *mut _)
}

/// The running application.
struct RunningIsland {
    window: WindowHandle<Island>,
    hwnd: HWND,
    panel_window: WindowHandle<Panel>,
    panel: HWND,
}

impl RunningIsland {
    async fn start(data: &Rc<FixedData>, cx: &mut AsyncApp) -> Self {
        let before = visible_windows(SURFACE);
        let data = data.clone();
        let (window, panel_window) = cx
            .update(|cx| open(data, cx))
            .await
            .expect("the application starts");
        let new = visible_windows(SURFACE)
            .into_iter()
            .filter(|window| !before.contains(window))
            .collect::<Vec<_>>();
        assert_eq!(new.len(), 1, "a single island is displayed");
        Self {
            window,
            hwnd: new[0],
            panel_window,
            panel: native(panel_window.into(), cx),
        }
    }

    async fn close(self, cx: &mut AsyncApp) {
        cx.update_window(self.panel_window.into(), |_, window, _| {
            window.remove_window()
        })
        .expect("the panel is open");
        close(self.window.into(), cx).await;
    }

    /// Moves the mouse pointer over the island, which displays the panel.
    async fn display_panel(&self, data: &FixedData, cx: &mut AsyncApp) {
        assert!(!is_visible(self.panel), "the panel is not displayed");
        data.move_pointer(middle(rect(self.hwnd)));
        let panel = self.panel;
        until("the panel is displayed", cx, |_| is_visible(panel)).await;
    }

    async fn displays_panel(&self, expected: &Image, cx: &mut AsyncApp) {
        let window = self.panel_window.into();
        until("the panel has its appearance", cx, |cx| {
            capture(window, cx) == *expected
        })
        .await;
        assert_has_place_and_no_frame(self.panel, 400., 96.);
    }

    async fn displays(&self, time: &'static str, expected: &Image, cx: &mut AsyncApp) {
        let window = self.window.into();
        until(&format!("the island displays {time}"), cx, |cx| {
            capture(window, cx) == *expected
        })
        .await;
    }
}

fn middle(place: RECT) -> POINT {
    POINT {
        x: (place.left + place.right) / 2,
        y: (place.top + place.bottom) / 2,
    }
}

/// A point of the panel: the island does not cover it.
fn panel_point(panel: HWND) -> POINT {
    let place = rect(panel);
    POINT {
        x: middle(place).x,
        y: place.bottom - 10,
    }
}

/// The window of the island or of the panel at `position`.
fn surface_at(position: POINT) -> Option<HWND> {
    let window = unsafe { WindowFromPoint(position) };
    (class(window) == SURFACE).then_some(window)
}

/// Checks the size of `window`, in epx, and that it has no frame: the images do
/// not contain the frame that Windows gives to a window with a caption.
fn assert_has_place_and_no_frame(window: HWND, width: f32, height: f32) {
    let style = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32;
    assert_eq!(style & WS_CAPTION.0, 0);
    let scale = unsafe { GetDpiForWindow(window) } as f32 / 96.;
    let place = rect(window);
    assert_eq!(place.right - place.left, (width * scale).round() as i32);
    assert_eq!(place.bottom - place.top, (height * scale).round() as i32);
}

/// Checks that `window` touches the top edge of the main screen, at the same
/// distance from its left and right edges.
fn assert_is_centered(window: HWND) {
    let place = rect(window);
    let scale = unsafe { GetDpiForWindow(window) } as f32 / 96.;
    let screen_right = (SCREEN_WIDTH * scale).round() as i32;
    assert_eq!(place.top, 0);
    assert_eq!(place.left, screen_right - place.right);
}

/// A position as the messages of the mouse hold it.
fn packed(position: POINT) -> isize {
    (position.y as isize) << 16 | position.x as isize
}

/// The window that a click at `pointer` reaches, and the place of the click in
/// this window.
fn target(pointer: POINT) -> (HWND, LPARAM) {
    let window = unsafe { WindowFromPoint(pointer) };
    let mut client = pointer;
    assert!(unsafe { ScreenToClient(window, &mut client) }.as_bool());
    (window, LPARAM(packed(client)))
}

/// Left-clicks at `pointer` as Windows does, without moving the mouse: returns
/// the window that receives the click.
fn click(pointer: POINT) -> HWND {
    let hit = LPARAM((WM_LBUTTONDOWN as isize) << 16 | HTCLIENT as isize);
    let (window, position) = target(pointer);
    unsafe {
        let answer = SendMessageW(
            window,
            WM_MOUSEACTIVATE,
            Some(WPARAM(window.0 as usize)),
            Some(hit),
        );
        if [MA_ACTIVATE as isize, MA_ACTIVATEANDEAT as isize].contains(&answer.0) {
            SetActiveWindow(window).expect("the window can be activated");
        }
        SendMessageW(window, WM_LBUTTONDOWN, Some(WPARAM(1)), Some(position));
        SendMessageW(window, WM_LBUTTONUP, None, Some(position));
        window
    }
}

/// The messages are posted: an open menu holds the thread of the application.
fn post(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) {
    unsafe { PostMessageW(Some(window), message, wparam, lparam) }
        .expect("the window receives the message");
}

/// Right-clicks at `pointer` without moving the mouse: returns the window that
/// receives the click.
fn right_click(pointer: POINT) -> HWND {
    let (window, position) = target(pointer);
    post(window, WM_RBUTTONDOWN, WPARAM(2), position);
    post(window, WM_RBUTTONUP, WPARAM(0), position);
    window
}

/// Right-clicks, at `pointer`, the notification icon added with `window`.
fn right_click_icon(window: HWND, pointer: POINT) {
    post(
        window,
        NOTIFICATION_ICON_MESSAGE,
        WPARAM(packed(pointer) as usize),
        LPARAM(WM_RBUTTONUP as isize),
    );
}

/// Waits for the menu, then checks its place and its single item.
async fn opened_menu(pointer: POINT, cx: &mut AsyncApp) -> HWND {
    until("the menu opens", cx, |_| !visible_windows(MENU).is_empty()).await;
    let menus = visible_windows(MENU);
    assert_eq!(menus.len(), 1, "a single menu is open");
    let place = rect(menus[0]);
    assert_eq!((place.left, place.top), (pointer.x, pointer.y));

    let mut text = [0; 32];
    let text = unsafe {
        let menu = HMENU(SendMessageW(menus[0], MN_GETHMENU, None, None).0 as *mut _);
        assert_eq!(GetMenuItemCount(Some(menu)), 1);
        let length = GetMenuStringW(menu, 0, Some(&mut text), MF_BYPOSITION);
        String::from_utf16_lossy(&text[..length as usize])
    };
    assert_eq!(text, "Quit");
    menus[0]
}

async fn close_menu(cx: &mut AsyncApp) {
    unsafe { EndMenu() }.expect("a menu is open");
    until("the menu closes", cx, |_| visible_windows(MENU).is_empty()).await;
}

struct OtherWindow(HWND);

impl OtherWindow {
    fn new(ex_style: WINDOW_EX_STYLE, style: WINDOW_STYLE, place: RECT) -> Self {
        let window = unsafe {
            CreateWindowExW(
                ex_style,
                // Unlike a static control, a button receives the clicks.
                w!("BUTTON"),
                w!("Another window"),
                style | WS_VISIBLE,
                place.left,
                place.top,
                place.right - place.left,
                place.bottom - place.top,
                None,
                None,
                None,
                None,
            )
        };
        Self(window.expect("another window opens"))
    }

    fn active() -> Self {
        let place = RECT {
            left: 100,
            top: 200,
            right: 500,
            bottom: 500,
        };
        let window = Self::new(WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW, place);
        unsafe {
            let _ = SetActiveWindow(window.0);
            let _ = SetFocus(Some(window.0));
        }
        window.assert_has_focus();
        window
    }

    /// Places the window above all the others, without activating it.
    fn raise(&self) {
        unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            )
        }
        .expect("the other window can be moved");
    }

    fn assert_has_focus(&self) {
        assert_eq!(unsafe { GetActiveWindow() }, self.0);
        assert_eq!(unsafe { GetFocus() }, self.0);
    }
}

impl Drop for OtherWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// Whether a visible window hides a part of `window`.
fn is_covered(window: HWND) -> bool {
    let place = rect(window);
    let mut above = unsafe { GetWindow(window, GW_HWNDPREV) };
    while let Ok(other) = above {
        let mut common = RECT::default();
        if is_visible(other)
            && unsafe { IntersectRect(&mut common, &place, &rect(other)) }.as_bool()
        {
            return true;
        }
        above = unsafe { GetWindow(other, GW_HWNDPREV) };
    }
    false
}

/// Whether `window` is above `other`.
fn is_above(window: HWND, other: HWND) -> bool {
    let mut above = unsafe { GetWindow(other, GW_HWNDPREV) };
    while let Ok(current) = above {
        if current == window {
            return true;
        }
        above = unsafe { GetWindow(current, GW_HWNDPREV) };
    }
    false
}

/// Windows leaves the tool windows out of the taskbar and of Alt+Tab.
fn assert_is_tool_window(window: HWND) {
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
    assert_ne!(style & WS_EX_TOOLWINDOW.0, 0);
    assert_eq!(style & WS_EX_APPWINDOW.0, 0);
}

async fn island_t1(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    assert_is_centered(app.hwnd);
    app.close(cx).await;
}

async fn island_t2(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    let other = OtherWindow::new(WS_EX_TOPMOST, WINDOW_STYLE(0), rect(app.hwnd));
    assert!(is_covered(app.hwnd), "the other window covers the island");
    until("the island is displayed in full", cx, |_| {
        !is_covered(app.hwnd)
    })
    .await;
    drop(other);
    app.close(cx).await;
}

async fn island_t3(cx: &mut AsyncApp) {
    let expected = expected_image("09:05", Theme::Light, cx).await;
    let other = OtherWindow::active();
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    app.displays("09:05", &expected, cx).await;
    other.assert_has_focus();
    drop(other);
    app.close(cx).await;
}

async fn island_t4(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    let place = rect(app.hwnd);
    let below = OtherWindow::new(WINDOW_EX_STYLE(0), WINDOW_STYLE(0), place);
    let active = OtherWindow::active();
    assert_eq!(
        click(middle(place)),
        app.hwnd,
        "the island receives the click"
    );
    active.assert_has_focus();
    drop(active);
    drop(below);
    app.close(cx).await;
}

async fn island_t5(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    assert_is_tool_window(app.hwnd);
    app.close(cx).await;
}

async fn island_t8(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    assert_eq!(*data.icons.borrow(), [app.hwnd]);
    app.close(cx).await;
}

async fn island_t9(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    let place = rect(app.hwnd);
    let below = OtherWindow::new(WINDOW_EX_STYLE(0), WINDOW_STYLE(0), place);
    let pointer = middle(place);
    assert_eq!(
        right_click(pointer),
        app.hwnd,
        "the island receives the click"
    );
    let menu = opened_menu(pointer, cx).await;

    // The order of the windows is only final once the island has reacted to a
    // window placed above it. Activating this window would close the menu.
    below.raise();
    until("the island comes back to the front", cx, |_| {
        is_above(app.hwnd, below.0)
    })
    .await;
    assert!(is_above(menu, app.hwnd), "the menu is above the island");
    assert!(!is_covered(menu), "the menu is displayed in full");
    assert_is_tool_window(app.hwnd);

    close_menu(cx).await;
    drop(below);
    app.close(cx).await;
}

async fn island_t10(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    let icon = data.icons.borrow()[0];
    let pointer = POINT { x: 400, y: 300 };
    right_click_icon(icon, pointer);
    opened_menu(pointer, cx).await;
    close_menu(cx).await;
    app.close(cx).await;
}

/// Tests T11 and T12 of the island, T13 of the panel: `right_click` opens the
/// menu of the application whose island it is given, and returns the place of
/// the mouse pointer.
async fn quits(right_click: impl AsyncFn(HWND, &mut AsyncApp) -> POINT, cx: &mut AsyncApp) {
    let mut application = Command::new(env::current_exe().expect("the bench has a path"))
        .arg(APPLICATION)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the application starts");
    until("the island is displayed", cx, |_| {
        !visible_windows(SURFACE).is_empty()
    })
    .await;
    let island = visible_windows(SURFACE)[0];
    let pointer = right_click(island, cx).await;
    opened_menu(pointer, cx).await;
    for key in [VK_DOWN, VK_RETURN] {
        post(island, WM_KEYDOWN, WPARAM(key.0.into()), LPARAM(0));
    }

    until("the process ends", cx, |_| {
        let status = application.try_wait().expect("the process can be read");
        status.is_some_and(|status| {
            assert!(status.success(), "{status}");
            true
        })
    })
    .await;
    assert!(visible_windows(SURFACE).is_empty());
    let mut output = String::new();
    application
        .stdout
        .take()
        .expect("the output is piped")
        .read_to_string(&mut output)
        .expect("the output can be read");
    assert_eq!(output.trim(), "0 notification icons");
}

/// Whether the Windows mutex `Notch` exists.
fn mutex_exists() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Notch")) }
        .map(|mutex| unsafe { CloseHandle(mutex) }.expect("the mutex is closed"))
        .is_ok()
}

async fn installer_t1(cx: &mut AsyncApp) {
    assert!(!mutex_exists(), "the application does not run");
    let mut application = Command::new(env::current_exe().expect("the bench has a path"))
        .arg(APPLICATION)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the application starts");
    until("the island is displayed", cx, |_| {
        !visible_windows(SURFACE).is_empty()
    })
    .await;
    assert!(mutex_exists());
    application.kill().expect("the application ends");
    application.wait().expect("the process can be read");
}

/// Runs the application for `quits`, then prints what is left in the
/// notification area.
fn run_application() {
    // The process does not outlive a bench that fails.
    thread::spawn(|| {
        let _ = io::stdin().read_to_end(&mut Vec::new());
        process::exit(1);
    });
    let data = FixedData::new(9, 5, Theme::Light);
    data.pointer.set(Pointer::OverIsland);
    notch::run(data.clone());
    println!("{} notification icons", data.icons.borrow().len());
}

async fn island_t13(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    data.icons.borrow_mut().clear();
    unsafe {
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        SendMessageW(app.hwnd, taskbar_created, None, None);
    }
    until("the icon is displayed again", cx, |_| {
        !data.icons.borrow().is_empty()
    })
    .await;
    assert_eq!(*data.icons.borrow(), [app.hwnd]);
    app.close(cx).await;
}

/// Tests T6 and T7 of the island, T1 and T2 of the clock.
async fn displays_0905(theme: Theme, cx: &mut AsyncApp) {
    let expected = expected_image("09:05", theme, cx).await;
    let other_time = expected_image("09:06", theme, cx).await;
    assert_ne!(expected, other_time, "the images tell two times apart");

    let app = RunningIsland::start(&FixedData::new(9, 5, theme), cx).await;
    app.displays("09:05", &expected, cx).await;
    assert_has_place_and_no_frame(app.hwnd, 200., 32.);
    app.close(cx).await;
}

async fn panel_t1(cx: &mut AsyncApp) {
    let expected = expected_panel(Theme::Light, cx).await;
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    let other = OtherWindow::active();
    let island_place = rect(app.hwnd);
    app.display_panel(&data, cx).await;
    app.displays_panel(&expected, cx).await;
    assert_is_centered(app.panel);
    assert!(is_above(app.hwnd, app.panel));
    assert!(!is_covered(app.hwnd), "the island is displayed in full");
    assert_eq!(rect(app.hwnd), island_place);
    other.assert_has_focus();
    assert_is_tool_window(app.panel);
    drop(other);
    app.close(cx).await;
}

async fn panel_t2(cx: &mut AsyncApp) {
    let expected = expected_panel(Theme::Dark, cx).await;
    let data = FixedData::new(9, 5, Theme::Dark);
    let app = RunningIsland::start(&data, cx).await;
    app.display_panel(&data, cx).await;
    app.displays_panel(&expected, cx).await;
    app.close(cx).await;
}

async fn panel_t3(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    app.display_panel(&data, cx).await;
    data.move_pointer(panel_point(app.panel));
    settle(cx).await;
    assert!(is_visible(app.panel));
    app.close(cx).await;
}

async fn panel_t4(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    let other = OtherWindow::active();
    let island_place = rect(app.hwnd);
    app.display_panel(&data, cx).await;
    data.move_pointer(panel_point(app.panel));
    settle(cx).await;
    data.move_pointer(OUTSIDE);
    until("the panel disappears", cx, |_| !is_visible(app.panel)).await;
    assert!(is_visible(app.hwnd));
    assert_eq!(rect(app.hwnd), island_place);
    other.assert_has_focus();
    assert_is_tool_window(app.panel);
    drop(other);
    app.close(cx).await;
}

async fn panel_t5(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    data.move_pointer(panel_point(app.panel));
    settle(cx).await;
    assert!(!is_visible(app.panel));
    app.close(cx).await;
}

/// Tests T6, T7 and T8: the menu is opened at the point of the application that
/// `pointer` gives.
async fn panel_stays_with_menu(pointer: impl Fn(&RunningIsland) -> POINT, cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    app.display_panel(&data, cx).await;
    let pointer = pointer(&app);
    data.move_pointer(pointer);
    right_click(pointer);
    opened_menu(pointer, cx).await;
    data.move_pointer(OUTSIDE);
    settle(cx).await;
    assert!(is_visible(app.panel));

    post(app.hwnd, WM_KEYDOWN, WPARAM(VK_ESCAPE.0.into()), LPARAM(0));
    until("the menu closes", cx, |_| visible_windows(MENU).is_empty()).await;
    until("the panel disappears", cx, |_| !is_visible(app.panel)).await;
    app.close(cx).await;
}

async fn panel_t9(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    right_click_icon(app.hwnd, OUTSIDE);
    opened_menu(OUTSIDE, cx).await;
    settle(cx).await;
    assert!(!is_visible(app.panel));
    close_menu(cx).await;
    app.close(cx).await;
}

async fn panel_t10(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    app.display_panel(&data, cx).await;
    let other = OtherWindow::new(WS_EX_TOPMOST, WINDOW_STYLE(0), rect(app.panel));
    assert!(is_above(other.0, app.panel), "the window covers the panel");
    until("the panel comes back to the front", cx, |_| {
        is_above(app.panel, other.0)
    })
    .await;
    assert!(is_visible(app.panel));
    assert!(is_above(app.hwnd, app.panel));
    assert!(!is_covered(app.hwnd), "the island is displayed in full");
    drop(other);
    app.close(cx).await;
}

async fn panel_t11(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    app.display_panel(&data, cx).await;
    let below = OtherWindow::new(WINDOW_EX_STYLE(0), WINDOW_STYLE(0), rect(app.panel));
    let active = OtherWindow::active();
    let pointer = panel_point(app.panel);
    data.move_pointer(pointer);
    assert_eq!(click(pointer), app.panel, "the panel receives the click");
    settle(cx).await;
    active.assert_has_focus();
    drop(active);
    drop(below);
    app.close(cx).await;
}

async fn panel_t12(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    app.display_panel(&data, cx).await;
    let below = OtherWindow::new(WINDOW_EX_STYLE(0), WINDOW_STYLE(0), rect(app.panel));
    let pointer = panel_point(app.panel);
    data.move_pointer(pointer);
    assert_eq!(
        right_click(pointer),
        app.panel,
        "the panel receives the click"
    );
    let menu = opened_menu(pointer, cx).await;

    // As in T9 of the island, the order of the windows is only final after this.
    below.raise();
    until("the panel comes back to the front", cx, |_| {
        is_above(app.panel, below.0)
    })
    .await;
    assert!(is_above(menu, app.panel), "the menu is above the panel");
    assert!(!is_covered(menu), "the menu is displayed in full");

    close_menu(cx).await;
    drop(below);
    app.close(cx).await;
}

async fn clock_t3(change: impl Fn(&FixedData, HWND), cx: &mut AsyncApp) {
    let before = expected_image("14:32", Theme::Light, cx).await;
    let after = expected_image("14:33", Theme::Light, cx).await;
    let data = FixedData::new(14, 32, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    app.displays("14:32", &before, cx).await;
    data.time.set(LocalTime {
        hour: 14,
        minute: 33,
    });
    change(&data, app.hwnd);
    app.displays("14:33", &after, cx).await;
    app.close(cx).await;
}

async fn run(cx: &mut AsyncApp) {
    macro_rules! check {
        ($name:literal, $test:expr) => {
            print!("{} ... ", $name);
            $test.await;
            println!("ok");
        };
    }
    check!("island T1", island_t1(cx));
    check!("island T2", island_t2(cx));
    check!("island T3", island_t3(cx));
    check!("island T4", island_t4(cx));
    check!("island T5", island_t5(cx));
    check!("island T6, clock T1", displays_0905(Theme::Light, cx));
    check!("island T7, clock T2", displays_0905(Theme::Dark, cx));
    check!("island T8", island_t8(cx));
    check!("island T9", island_t9(cx));
    check!("island T10", island_t10(cx));
    check!(
        "island T11",
        quits(
            async |island, _| {
                let pointer = middle(rect(island));
                assert_eq!(right_click(pointer), island);
                pointer
            },
            cx
        )
    );
    check!(
        "island T12",
        quits(
            async |island, _| {
                let pointer = POINT { x: 400, y: 300 };
                right_click_icon(island, pointer);
                pointer
            },
            cx
        )
    );
    check!("island T13", island_t13(cx));
    check!("panel T1", panel_t1(cx));
    check!("panel T2", panel_t2(cx));
    check!("panel T3", panel_t3(cx));
    check!("panel T4", panel_t4(cx));
    check!("panel T5", panel_t5(cx));
    check!(
        "panel T6",
        panel_stays_with_menu(|app| middle(rect(app.hwnd)), cx)
    );
    check!(
        "panel T7, T8",
        panel_stays_with_menu(|app| panel_point(app.panel), cx)
    );
    check!("panel T9", panel_t9(cx));
    check!("panel T10", panel_t10(cx));
    check!("panel T11", panel_t11(cx));
    check!("panel T12", panel_t12(cx));
    check!(
        "panel T13",
        quits(
            async |island, cx| {
                post(island, WM_MOUSEMOVE, WPARAM(0), LPARAM(0));
                until("the panel is displayed", cx, |_| {
                    visible_windows(SURFACE).len() == 2
                })
                .await;
                let windows = visible_windows(SURFACE);
                let panel = windows.into_iter().find(|window| *window != island);
                let panel = panel.expect("the panel is displayed");
                let pointer = panel_point(panel);
                assert_eq!(right_click(pointer), panel);
                pointer
            },
            cx
        )
    );
    check!("installer T1", installer_t1(cx));
    check!(
        "clock T3, the minute ends",
        clock_t3(|data, _| data.end_minute(), cx)
    );
    check!(
        "clock T3, the clock of Windows is set",
        clock_t3(
            |_, island| {
                unsafe { SendMessageW(island, WM_TIMECHANGE, None, None) };
            },
            cx
        )
    );
}

fn main() {
    unsafe {
        let desktop = CreateDesktopW(
            w!("notch-test-bench"),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            GENERIC_ALL.0,
            None,
        )
        .expect("the bench creates its desktop");
        SetThreadDesktop(desktop).expect("the bench moves to its desktop");
    }
    if env::args().nth(1).as_deref() == Some(APPLICATION) {
        return run_application();
    }
    // `until` cannot end a test that blocks the thread of the application.
    thread::spawn(|| {
        thread::sleep(Duration::from_secs(60));
        eprintln!("the bench is blocked");
        process::exit(1);
    });
    gpui_kit::application().run(|cx| {
        cx.set_quit_mode(QuitMode::Explicit);
        design_system::init(cx);
        cx.spawn(async move |cx| {
            run(cx).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
