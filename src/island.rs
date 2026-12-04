//! Island window: creation, message loop, hover, animation, components, tray.
//!
//! At rest, the thread sleeps in `GetMessageW`: no timer, no rendering.
//! The animation timer only exists during an animation; a component's timer
//! only exists while that component is enabled.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

use crate::anim::Spring;
use crate::components::{Components, Frame, SystemEvent};
use crate::render::Renderer;
use crate::settings;
use crate::tray::{self, MenuCommand, Tray};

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

/// Island animation timer. Component timers use ids from 100 up.
const TIMER_ID: usize = 1;
const FRAME_MS: u32 = 16;

struct App {
    hwnd: HWND,
    renderer: Renderer,
    pill_brush: ID2D1SolidColorBrush,
    components: Components,
    tray: Option<Tray>,
    spring: Spring,
    last_tick: Instant,
    animating: bool,
    tracking_mouse: bool,
    dpi: u32,
    scale: f32,
    origin: POINT,
    canvas: SIZE,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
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
            self.dpi = GetDpiForWindow(self.hwnd);
            self.scale = self.dpi as f32 / 96.0;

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
        let pill = D2D_RECT_F { left, top: -radius, right: left + width, bottom: height };
        let shape = D2D1_ROUNDED_RECT { rect: pill, radiusX: radius, radiusY: radius };
        let visible = D2D_RECT_F { top: 0.0, ..pill };
        let frame = Frame { pill };

        let Self { renderer, pill_brush, components, hwnd, origin, .. } = self;
        renderer.draw(|target| unsafe {
            target.FillRoundedRectangle(&shape, &*pill_brush);
            target.PushAxisAlignedClip(&visible, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            components.draw(target, &frame);
            target.PopAxisAlignedClip();
        })?;
        renderer.present(*hwnd, *origin)
    }

    /// Redraws now, unless an animation runs (its next frame covers it).
    fn redraw(&mut self) {
        if !self.animating {
            let _ = self.draw();
        }
    }

    fn rescale(&mut self) {
        if self.layout().is_err() {
            return;
        }
        self.components.on_event(SystemEvent::ScaleChanged(self.scale));
        if let Some(tray) = self.tray.as_mut() {
            tray.set_dpi(self.dpi);
        }
        let _ = self.draw();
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

/// Enables or disables a component and saves the settings.
/// Returns the component's actual state afterwards.
pub fn set_component(index: usize, enabled: bool) -> bool {
    let mut actual = !enabled;
    with_app(|app| {
        let changed = app.components.set_enabled(index, enabled, app.hwnd, app.scale).unwrap_or(false);
        let states = app.components.states();
        actual = states.get(index).copied().unwrap_or(false);
        if changed {
            let _ = settings::store::save(&states);
            app.redraw();
        }
    });
    actual
}

fn open_settings() {
    let states = APP.with(|cell| cell.try_borrow().ok().and_then(|app| app.as_ref().map(|a| a.components.states())));
    if let Some(states) = states {
        settings::window::open(&states);
    }
}

/// Shows the Settings / Quit menu. Must run without the app state borrowed:
/// the menu runs a modal loop that dispatches messages.
fn show_menu(hwnd: HWND) {
    match tray::show_menu(hwnd) {
        Some(MenuCommand::Settings) => open_settings(),
        Some(MenuCommand::Quit) => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        None => {}
    }
}

pub fn run() -> Result<()> {
    unsafe {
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

        let renderer = Renderer::new()?;
        let black = D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
        let pill_brush = renderer.target().CreateSolidColorBrush(&black, None)?;
        let mut app = App {
            hwnd,
            renderer,
            pill_brush,
            components: Components::new(),
            tray: None,
            spring: Spring::new(0.0),
            last_tick: Instant::now(),
            animating: false,
            tracking_mouse: false,
            dpi: 96,
            scale: 1.0,
            origin: POINT::default(),
            canvas: SIZE::default(),
        };
        app.layout()?;
        for (index, enabled) in settings::store::load().into_iter().enumerate() {
            if enabled {
                let _ = app.components.set_enabled(index, true, hwnd, app.scale);
            }
        }
        app.tray = Tray::new(hwnd, app.dpi).ok();
        app.draw()?;
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        TASKBAR_CREATED.set(tray::taskbar_created_message());

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if settings::window::handle_dialog_message(&msg) {
                continue;
            }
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
        WM_TIMER => {
            let id = wparam.0;
            with_app(|app| {
                if id == TIMER_ID {
                    app.tick();
                } else if app.components.on_timer(id) == Some(true) {
                    app.redraw();
                }
            });
            LRESULT(0)
        }
        WM_TIMECHANGE => {
            with_app(|app| {
                if app.components.on_event(SystemEvent::TimeChanged) {
                    app.redraw();
                }
            });
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if wparam.0 as u32 == PBT_APMRESUMEAUTOMATIC {
                with_app(|app| {
                    if app.components.on_event(SystemEvent::Resumed) {
                        app.redraw();
                    }
                });
            }
            LRESULT(1)
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            with_app(App::rescale);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            show_menu(hwnd);
            LRESULT(0)
        }
        tray::WM_TRAY => {
            match (lparam.0 & 0xFFFF) as u32 {
                NIN_SELECT | tray::NIN_KEYSELECT => open_settings(),
                WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_DESTROY => {
            with_app(|app| app.tray = None);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        m if m != 0 && m == TASKBAR_CREATED.get() => {
            with_app(|app| {
                if let Some(tray) = &app.tray {
                    tray.add();
                }
            });
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
