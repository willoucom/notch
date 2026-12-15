//! The test bench: runs the application on fixed data and checks the tests of
//! `specs-v2/structural/island.md` and `specs-v2/domain/clock.md`.
//!
//! The windows are real, on a desktop of their own: the bench shows nothing on
//! the screen of the user and takes neither their focus nor their mouse.

use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    rc::Rc,
    task::{Poll, Waker},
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
    system::{LocalTime, Screen, System},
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
            Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, SetActiveWindow, SetFocus},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GW_HWNDPREV, GWL_EXSTYLE, GWL_STYLE, GetClassNameW,
                GetWindow, GetWindowLongPtrW, GetWindowRect, HTCLIENT, IsWindowVisible,
                MA_ACTIVATE, MA_ACTIVATEANDEAT, SendMessageW, WINDOW_EX_STYLE, WINDOW_STYLE,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_TIMECHANGE, WS_CAPTION,
                WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
                WindowFromPoint,
            },
        },
    },
    core::{BOOL, w},
};

const SCREEN_WIDTH: f32 = 1920.;
const SCREEN_HEIGHT: f32 = 1080.;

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
}

impl FixedData {
    fn new(hour: u16, minute: u16, theme: Theme) -> Rc<Self> {
        Rc::new(Self {
            time: Cell::new(LocalTime { hour, minute }),
            theme,
            minute: Rc::default(),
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
                bounds: Bounds::new(point(px(SCREEN_WIDTH), px(200.)), screen_size),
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
    until("the window closes", cx, |_| visible_windows().is_empty()).await;
}

unsafe extern "system" fn collect(window: HWND, windows: LPARAM) -> BOOL {
    let mut class = [0; 32];
    let length = unsafe { GetClassNameW(window, &mut class) } as usize;
    let of_gpui = String::from_utf16_lossy(&class[..length]) == "Zed::Window";
    if of_gpui && unsafe { IsWindowVisible(window) }.as_bool() {
        unsafe { (*(windows.0 as *mut Vec<HWND>)).push(window) };
    }
    true.into()
}

/// The visible windows that gpui opened: Windows adds its own input indicator to
/// the desktop of the bench.
fn visible_windows() -> Vec<HWND> {
    let mut windows = Vec::new();
    // Fails on a desktop without any window.
    let _ = unsafe { EnumDesktopWindows(None, Some(collect), LPARAM(&raw mut windows as isize)) };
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
        let before = visible_windows();
        let data = data.clone();
        let window = cx
            .update(|cx| open(data, cx))
            .await
            .expect("the application starts");
        let new = visible_windows()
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

/// Clicks in the middle of `place` as Windows does, without moving the mouse:
/// returns the window that receives the click.
fn click(place: RECT) -> HWND {
    let middle = POINT {
        x: (place.left + place.right) / 2,
        y: (place.top + place.bottom) / 2,
    };
    let hit = LPARAM((WM_LBUTTONDOWN as isize) << 16 | HTCLIENT as isize);
    unsafe {
        let window = WindowFromPoint(middle);
        let mut client = middle;
        assert!(ScreenToClient(window, &mut client).as_bool());
        let position = LPARAM((client.y as isize) << 16 | client.x as isize);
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
    assert_eq!(click(place), below.0, "the window below receives the click");
    below.assert_has_focus();
    assert!(!is_covered(app.hwnd), "the island is displayed in full");
    drop(active);
    drop(below);
    close(app.window.into(), cx).await;
}

async fn island_t5(cx: &mut AsyncApp) {
    let app = RunningIsland::start(&FixedData::new(9, 5, Theme::Light), cx).await;
    // Windows leaves the tool windows out of the taskbar and of Alt+Tab.
    let style = unsafe { GetWindowLongPtrW(app.hwnd, GWL_EXSTYLE) } as u32;
    assert_ne!(style & WS_EX_TOOLWINDOW.0, 0);
    assert_eq!(style & WS_EX_APPWINDOW.0, 0);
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
