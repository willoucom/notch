//! The test bench: runs the application on fixed data and checks the tests of
//! `specs-v2/structural/island.md` and `specs-v2/domain/clock.md`.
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

use design_system::{Accent, Color, Theme, island::island, typography::CAPTION};
use gpui_kit::{
    AnyWindowHandle, App, AppContext, AsyncApp, Bounds, Context, IntoElement, ParentElement,
    QuitMode, Render, Styled, Task, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, div, point, px, rgb, size,
};
use notch::{
    island::{Island, open},
    system::{LocalTime, NOTIFICATION_ICON_MESSAGE, Screen, System},
};
use windows::{
    Win32::{
        Foundation::{GENERIC_ALL, HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Gdi::{IntersectRect, ScreenToClient},
        System::StationsAndDesktops::{
            CreateDesktopW, DESKTOP_CONTROL_FLAGS, EnumDesktopWindows, SetThreadDesktop,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                GetActiveWindow, GetFocus, SetActiveWindow, SetFocus, VK_DOWN, VK_RETURN,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, EndMenu, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE,
                GetClassNameW, GetMenuItemCount, GetMenuStringW, GetWindow, GetWindowLongPtrW,
                GetWindowRect, HMENU, HTCLIENT, HWND_TOPMOST, IsWindowVisible, MA_ACTIVATE,
                MA_ACTIVATEANDEAT, MF_BYPOSITION, MN_GETHMENU, PostMessageW,
                RegisterWindowMessageW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageW,
                SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE, WM_KEYDOWN, WM_LBUTTONDOWN,
                WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMECHANGE,
                WS_CAPTION, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW,
                WS_VISIBLE, WindowFromPoint,
            },
        },
    },
    core::{BOOL, w},
};

const SCREEN_WIDTH: f32 = 1920.;
const SCREEN_HEIGHT: f32 = 1080.;

/// The window classes of gpui and of the menus of Windows.
const ISLAND: &str = "Zed::Window";
const MENU: &str = "#32768";

/// The argument that makes the bench run the application alone, on fixed data.
const APPLICATION: &str = "application";

/// Set by `FixedData::end_minute`, read by the tasks of `minute_end`.
#[derive(Default)]
struct Minute {
    ended: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

struct FixedData {
    time: Cell<LocalTime>,
    theme: Theme,
    minute: Rc<Minute>,
    /// The notification area: the window of each icon.
    icons: RefCell<Vec<HWND>>,
}

impl FixedData {
    fn new(hour: u16, minute: u16, theme: Theme) -> Rc<Self> {
        Rc::new(Self {
            time: Cell::new(LocalTime { hour, minute }),
            theme,
            minute: Rc::default(),
            icons: RefCell::default(),
        })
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

type Image = Vec<u8>;

fn capture(window: AnyWindowHandle, cx: &mut AsyncApp) -> Image {
    cx.update_window(window, |_, window, _| window.render_to_image())
        .expect("the window is open")
        .expect("the window is drawn")
        .into_raw()
}

async fn expected_image(time: &'static str, theme: Theme, cx: &mut AsyncApp) -> Image {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(200.), px(32.)),
        ))),
        titlebar: None,
        focus: false,
        kind: WindowKind::PopUp,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx
        .open_window(options, move |_, cx| cx.new(|_| Expected { time, theme }))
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

async fn close(window: AnyWindowHandle, cx: &mut AsyncApp) {
    cx.update_window(window, |_, window, _| window.remove_window())
        .expect("the window is open");
    until("the window closes", cx, |_| {
        visible_windows(ISLAND).is_empty()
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

/// The running application.
struct RunningIsland {
    window: WindowHandle<Island>,
    hwnd: HWND,
}

impl RunningIsland {
    async fn start(data: &Rc<FixedData>, cx: &mut AsyncApp) -> Self {
        let before = visible_windows(ISLAND);
        let data = data.clone();
        let window = cx
            .update(|cx| open(data, cx))
            .await
            .expect("the application starts");
        let new = visible_windows(ISLAND)
            .into_iter()
            .filter(|window| !before.contains(window))
            .collect::<Vec<_>>();
        assert_eq!(new.len(), 1, "a single island is displayed");
        Self {
            window,
            hwnd: new[0],
        }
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

/// Left-clicks in the middle of `place` as Windows does, without moving the
/// mouse: returns the window that receives the click.
fn click(place: RECT) -> HWND {
    let hit = LPARAM((WM_LBUTTONDOWN as isize) << 16 | HTCLIENT as isize);
    let (window, position) = target(middle(place));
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
        let visible = unsafe { IsWindowVisible(other) }.as_bool();
        let mut common = RECT::default();
        if visible && unsafe { IntersectRect(&mut common, &place, &rect(other)) }.as_bool() {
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
    let place = rect(app.hwnd);
    let scale = unsafe { GetDpiForWindow(app.hwnd) } as f32 / 96.;
    let screen_right = (SCREEN_WIDTH * scale).round() as i32;
    assert_eq!(place.top, 0);
    assert_eq!(place.left, screen_right - place.right);
    close(app.window.into(), cx).await;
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
    close(app.window.into(), cx).await;
}

async fn island_t3(cx: &mut AsyncApp) {
    let expected = expected_image("09:05", Theme::Light, cx).await;
    let other = OtherWindow::active();
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    app.displays("09:05", &expected, cx).await;
    other.assert_has_focus();
    drop(other);
    close(app.window.into(), cx).await;
}

async fn island_t4(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    let place = rect(app.hwnd);
    let below = OtherWindow::new(WINDOW_EX_STYLE(0), WINDOW_STYLE(0), place);
    let active = OtherWindow::active();
    assert_eq!(click(place), app.hwnd, "the island receives the click");
    active.assert_has_focus();
    drop(active);
    drop(below);
    close(app.window.into(), cx).await;
}

async fn island_t5(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    assert_is_tool_window(app.hwnd);
    close(app.window.into(), cx).await;
}

async fn island_t8(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    assert_eq!(*data.icons.borrow(), [app.hwnd]);
    close(app.window.into(), cx).await;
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
    unsafe {
        SetWindowPos(
            below.0,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
    }
    .expect("the window below the island can be moved");
    until("the island comes back to the front", cx, |_| {
        is_above(app.hwnd, below.0)
    })
    .await;
    assert!(is_above(menu, app.hwnd), "the menu is above the island");
    assert!(!is_covered(menu), "the menu is displayed in full");
    assert_is_tool_window(app.hwnd);

    close_menu(cx).await;
    drop(below);
    close(app.window.into(), cx).await;
}

async fn island_t10(cx: &mut AsyncApp) {
    let data = FixedData::new(9, 5, Theme::Light);
    let app = RunningIsland::start(&data, cx).await;
    let icon = data.icons.borrow()[0];
    let pointer = POINT { x: 400, y: 300 };
    right_click_icon(icon, pointer);
    opened_menu(pointer, cx).await;
    close_menu(cx).await;
    close(app.window.into(), cx).await;
}

/// Tests T11 and T12: `right_click` opens the menu of the island it is given,
/// and returns the place of the mouse pointer.
async fn quits(right_click: impl Fn(HWND) -> POINT, cx: &mut AsyncApp) {
    let mut application = Command::new(env::current_exe().expect("the bench has a path"))
        .arg(APPLICATION)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the application starts");
    until("the island is displayed", cx, |_| {
        !visible_windows(ISLAND).is_empty()
    })
    .await;
    let island = visible_windows(ISLAND)[0];
    let pointer = right_click(island);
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
    assert!(visible_windows(ISLAND).is_empty());
    let mut output = String::new();
    application
        .stdout
        .take()
        .expect("the output is piped")
        .read_to_string(&mut output)
        .expect("the output can be read");
    assert_eq!(output.trim(), "0 notification icons");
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
    close(app.window.into(), cx).await;
}

/// Tests T6 and T7 of the island, T1 and T2 of the clock.
async fn displays_0905(theme: Theme, cx: &mut AsyncApp) {
    let expected = expected_image("09:05", theme, cx).await;
    let other_time = expected_image("09:06", theme, cx).await;
    assert_ne!(expected, other_time, "the images tell two times apart");

    let app = RunningIsland::start(&FixedData::new(9, 5, theme), cx).await;
    app.displays("09:05", &expected, cx).await;
    // The frame that Windows gives to a window with a caption is not part of
    // the images.
    let style = unsafe { GetWindowLongPtrW(app.hwnd, GWL_STYLE) } as u32;
    assert_eq!(style & WS_CAPTION.0, 0);
    let scale = unsafe { GetDpiForWindow(app.hwnd) } as f32 / 96.;
    let place = rect(app.hwnd);
    assert_eq!(place.right - place.left, (200. * scale).round() as i32);
    assert_eq!(place.bottom - place.top, (32. * scale).round() as i32);
    close(app.window.into(), cx).await;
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
    close(app.window.into(), cx).await;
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
            |island| {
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
            |island| {
                let pointer = POINT { x: 400, y: 300 };
                right_click_icon(island, pointer);
                pointer
            },
            cx
        )
    );
    check!("island T13", island_t13(cx));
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
