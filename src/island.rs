//! Island window: creation, message loop, hover, animation.
//!
//! At rest, the thread sleeps in `GetMessageW`: no timer, no rendering.
//! The timer only exists during an animation.

use std::cell::RefCell;
use std::time::Instant;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

use crate::anim::Spring;
use crate::render::{Pill, Renderer};

/// Dimensions in DIPs (logical pixels at 96 dpi).
struct Geometry {
    width: f32,
    height: f32,
    radius: f32,
}

const COLLAPSED: Geometry = Geometry { width: 200.0, height: 32.0, radius: 14.0 };
const EXPANDED: Geometry = Geometry { width: 420.0, height: 110.0, radius: 28.0 };
/// Surface margin around the expanded shape, to absorb the spring overshoot.
const MARGIN: f32 = 24.0;

/// Lives in `Win32_UI_Controls` in the `windows` crate: redeclared here to
/// avoid enabling a whole feature for one constant.
const WM_MOUSELEAVE: u32 = 0x02A3;

const TIMER_ID: usize = 1;
const FRAME_MS: u32 = 16;

struct App {
    hwnd: HWND,
    renderer: Renderer,
    spring: Spring,
    last_tick: Instant,
    animating: bool,
    tracking_mouse: bool,
    scale: f32,
    origin: POINT,
    canvas: SIZE,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(app) = guard.as_mut() {
                f(app);
            }
        }
    });
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl App {
    /// Places the surface at the top, centered on the primary monitor, scaled for DPI.
    fn layout(&mut self) -> Result<()> {
        unsafe {
            let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(monitor, &mut info);
            self.scale = GetDpiForWindow(self.hwnd) as f32 / 96.0;

            let rc = info.rcMonitor;
            self.canvas = SIZE {
                cx: ((EXPANDED.width + 2.0 * MARGIN) * self.scale).ceil() as i32,
                cy: ((EXPANDED.height + MARGIN) * self.scale).ceil() as i32,
            };
            self.origin = POINT {
                x: rc.left + (rc.right - rc.left - self.canvas.cx) / 2,
                y: rc.top,
            };
        }
        self.renderer.resize(self.canvas)
    }

    fn draw(&mut self) -> Result<()> {
        let t = self.spring.value;
        let s = self.scale;
        let max_w = self.canvas.cx as f32;
        let max_h = self.canvas.cy as f32;
        let width = (lerp(COLLAPSED.width, EXPANDED.width, t) * s).min(max_w);
        let height = (lerp(COLLAPSED.height, EXPANDED.height, t) * s).min(max_h);
        let radius = lerp(COLLAPSED.radius, EXPANDED.radius, t) * s;

        // Stuck to the top edge: the top of the rounded rectangle sits off-screen,
        // only the bottom corners stay visible.
        let left = (max_w - width) / 2.0;
        let pill = Pill { left, top: -radius, right: left + width, bottom: height, radius };
        self.renderer.present(self.hwnd, self.origin, &pill)
    }

    fn set_target(&mut self, target: f32) {
        self.spring.target = target;
        if !self.animating {
            self.animating = true;
            self.last_tick = Instant::now();
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_ID, FRAME_MS, None);
            }
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        // Clamp dt to keep the simulation stable after the thread was blocked.
        let dt = (now - self.last_tick).as_secs_f32().min(1.0 / 30.0);
        self.last_tick = now;
        let moving = self.spring.step(dt);
        let _ = self.draw();
        if !moving {
            self.animating = false;
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_ID);
            }
        }
    }
}

pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let instance = GetModuleHandleW(None)?;
        let class_name = w!("NotchIsland");
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 {
            return Err(E_FAIL.into());
        }

        let hwnd = CreateWindowExW(
            // Layered: per-pixel alpha. Toolwindow: hidden from the taskbar.
            // Noactivate: never steals focus.
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name,
            w!("Notch"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?;

        let mut app = App {
            hwnd,
            renderer: Renderer::new()?,
            spring: Spring::new(0.0),
            last_tick: Instant::now(),
            animating: false,
            tracking_mouse: false,
            scale: 1.0,
            origin: POINT::default(),
            canvas: SIZE::default(),
        };
        app.layout()?;
        app.draw()?;
        APP.with(|cell| *cell.borrow_mut() = Some(app));

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }

        APP.with(|cell| cell.borrow_mut().take());
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            with_app(|app| {
                if !app.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if unsafe { TrackMouseEvent(&mut tme) }.is_ok() {
                        app.tracking_mouse = true;
                    }
                    app.set_target(1.0);
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                app.tracking_mouse = false;
                app.set_target(0.0);
            });
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_ID => {
            with_app(App::tick);
            LRESULT(0)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            with_app(|app| {
                if app.layout().is_ok() {
                    let _ = app.draw();
                }
            });
            LRESULT(0)
        }
        // Right click: quit (until there is a tray icon).
        WM_RBUTTONUP => {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
