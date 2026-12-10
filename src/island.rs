//! Island window: creation, message loop, hover, components, tray.
//!
//! At rest, the thread sleeps in `GetMessageW`: no timer, no rendering.
//! The island switches shape in a single frame, without animation (SKL);
//! a component's timer only exists while that component is enabled.

use std::cell::{Cell, RefCell};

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

use crate::components::notifications::Notification;
use crate::components::tabs::ROW_HEIGHT as HEADER_HEIGHT;
use crate::components::{self, Components, Frame, Point, Response, SystemEvent, WM_COMPONENT};
use crate::fullscreen::{self, AppBar, WM_APPBAR};
use crate::github_updates::release::{self, Version};
use crate::github_updates::{self, Update, WM_GITHUB_UPDATES};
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
/// `height` is the minimum: the expanded shape grows to fit the component bodies.
const EXPANDED: Geometry = Geometry { width: 420.0, height: 110.0, radius: 28.0 };
/// Collapsed shape of the minimized island.
const LINE: Geometry = Geometry { width: 200.0, height: 4.0, radius: 0.0 };
/// Space between the row and the bodies, in DIPs.
const BODY_GAP: f32 = 4.0;
/// Horizontal inset of the bodies in the expanded shape, in DIPs.
const BODY_INSET: f32 = 20.0;
/// Space below the bodies, in DIPs.
const BODY_BOTTOM: f32 = 16.0;
/// Least space between a component tab and the monitor's edges, in DIPs (SKL AC41).
const TAB_MARGIN: f32 = 16.0;
/// End of a notification's display time. Component timers use ids from 100 up.
const PEEK_TIMER_ID: usize = 2;
/// Display time of a notification (spec NTF, AC1).
const PEEK_MS: u32 = 5_000;
/// `--measure-toggle`: expands and collapses the island by itself.
const MEASURE_TIMER_ID: usize = 3;
/// Time between two shape changes of the measurement, as a hover in then out.
const MEASURE_HALF_CYCLE_MS: u32 = 700;
/// `--measure-tabs`: expands, switches tabs and collapses by itself, then rests (SKL AC42).
const MEASURE_TABS_TIMER_ID: usize = 7;
/// Steps of one `--measure-tabs` cycle: expand, tab, "Home", tab, collapse.
const MEASURE_TABS_CYCLE: u32 = 5;
/// Cycles of `--measure-tabs`, `MEASURE_HALF_CYCLE_MS` apart: about 21 s.
const MEASURE_TABS_CYCLES: u32 = 6;
/// Debug builds: delay of a simulated new mail notification (spec SKL, AC16).
#[cfg(debug_assertions)]
const SIMULATE_TIMER_ID: usize = 4;
#[cfg(debug_assertions)]
const SIMULATE_DELAY_MS: u32 = 10_000;
/// Debug builds: steps of the simulated mail scenario (spec SKL, AC31).
#[cfg(debug_assertions)]
const SIMULATE_MAIL_TIMER_ID: usize = 6;
#[cfg(debug_assertions)]
const SIMULATE_MAIL_STEP_MS: u32 = 10_000;
/// Posted to itself to open the settings panel on a component's "Add account"
/// prompt, once the app state is no longer borrowed.
const WM_OPEN_PROMPT: u32 = WM_APP + 5;

struct App {
    hwnd: HWND,
    renderer: Renderer,
    /// Made at the first frame after each `Renderer::reset` (design D10).
    pill_brush: Option<ID2D1SolidColorBrush>,
    components: Components,
    tray: Option<Tray>,
    appbar: Option<AppBar>,
    expanded: bool,
    /// Minimized with the pin.
    minimized_by_user: bool,
    /// Minimized because an application is full screen on the island's monitor.
    minimized_by_fullscreen: bool,
    tracking_mouse: bool,
    /// The display time of the notification shown is running.
    peek_timer: bool,
    /// Update checks (spec UPD): their settings, whether this copy was put in
    /// place by the installer, and the worker while they run.
    updates: settings::store::Updates,
    installed: bool,
    update_worker: Option<github_updates::Worker>,
    dpi: u32,
    scale: f32,
    origin: POINT,
    canvas: SIZE,
    /// The width and height in DIPs of the expanded island on the component
    /// tab shown; `None` on "Home" (SKL "Tabs").
    tab_size: Option<(f32, f32)>,
    /// The prompt `WM_OPEN_PROMPT` opens: component, address, personal access token.
    prompt: Option<(usize, String, bool)>,
    /// The "Add account" result told in that prompt once it is open (spec GLB AC38).
    prompt_result: Option<std::result::Result<(), String>>,
    /// Steps done by `--measure-tabs`.
    measure_tabs_step: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut()
            && let Some(app) = guard.as_mut()
        {
            f(app);
        }
    });
}

impl App {
    /// Places the surface at the top, centered on the primary monitor, scaled
    /// for DPI, sized for the tab shown.
    fn layout(&mut self) -> Result<()> {
        unsafe {
            let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(monitor, &mut info);
            self.dpi = GetDpiForWindow(self.hwnd);
            self.scale = self.dpi as f32 / 96.0;

            let rc = info.rcMonitor;
            let work = info.rcWork;
            // A component tab stays within the work area (SKL AC41).
            let max = (
                (work.right - work.left) as f32 / self.scale - 2.0 * TAB_MARGIN,
                (work.bottom - work.top) as f32 / self.scale - COLLAPSED.height - HEADER_HEIGHT - BODY_BOTTOM,
            );
            self.tab_size = self.components.tab_size(max).map(|size| tab_canvas(size, max));
            let (width, height) = self
                .tab_size
                .unwrap_or((EXPANDED.width, self.expanded_height(false).max(self.expanded_height(true))));
            self.canvas = SIZE { cx: (width * self.scale).ceil() as i32, cy: (height * self.scale).ceil() as i32 };
            self.origin = POINT {
                x: rc.left + (rc.right - rc.left - self.canvas.cx) / 2,
                y: rc.top,
            };
        }
        self.renderer.resize(self.canvas)
    }

    /// Expanded shape height in DIPs on "Home": the row, the tab headers and
    /// the bodies; with a notification, the row and its card (no headers, SKL AC39).
    fn expanded_height(&self, notification: bool) -> f32 {
        let body = self.components.body_height(notification);
        if notification {
            return if body > 0.0 {
                EXPANDED.height.max(COLLAPSED.height + BODY_GAP + body + BODY_BOTTOM)
            } else {
                EXPANDED.height
            };
        }
        EXPANDED.height.max(COLLAPSED.height + HEADER_HEIGHT + body + BODY_BOTTOM)
    }

    /// A new Direct2D factory once a tab or a notification is gone, so that
    /// the memory software Direct2D kept for its text is given back (design
    /// D10). Every brush holds the previous factory: all are released first.
    /// What the previous factory freed is then given back to Windows (D15).
    fn reset_renderer(&mut self) {
        self.pill_brush = None;
        self.components.release_device_resources();
        if let Err(error) = self.renderer.reset() {
            crate::log::event(&format!("Drawing: new Direct2D factory failed: {error}"));
        }
        crate::memory::give_back();
    }

    fn draw(&mut self) -> Result<()> {
        let s = self.scale;
        let max_w = self.canvas.cx as f32;
        let max_h = self.canvas.cy as f32;
        let showing = self.components.notification_shown();
        let line = !self.expanded && self.minimized();
        let geometry = if self.expanded {
            &EXPANDED
        } else if line {
            &LINE
        } else {
            &COLLAPSED
        };
        let headers = shows_headers(self.expanded, showing);
        let tab = if headers { self.tab_size } else { None };
        let width = (tab.map_or(geometry.width, |(width, _)| width) * s).min(max_w);
        let height = match (self.expanded, tab) {
            (true, Some((_, height))) => height,
            (true, None) => self.expanded_height(showing),
            (false, _) => geometry.height,
        };
        let height = (height * s).min(max_h);
        let radius = geometry.radius * s;

        // Stuck to the top edge: the top of the rounded rectangle sits off-screen,
        // only the bottom corners stay visible.
        let left = (max_w - width) / 2.0;
        let pill = D2D_RECT_F { left, top: -radius, right: left + width, bottom: height };
        let shape = D2D1_ROUNDED_RECT { rect: pill, radiusX: radius, radiusY: radius };
        let visible = D2D_RECT_F { top: 0.0, ..pill };
        let row = D2D_RECT_F { bottom: (COLLAPSED.height * s).min(height), ..visible };
        let header_bottom = (COLLAPSED.height + HEADER_HEIGHT) * s;
        let header_row = D2D_RECT_F {
            left: left + BODY_INSET * s,
            top: row.bottom,
            right: left + width - BODY_INSET * s,
            bottom: header_bottom,
        };
        // Bodies are laid out for the fully expanded shape; the clip hides the rest.
        let body_left = (max_w - EXPANDED.width * s) / 2.0 + BODY_INSET * s;
        let body_top = if headers { header_bottom } else { (COLLAPSED.height + BODY_GAP) * s };
        let body = D2D_RECT_F { left: body_left, top: body_top, right: max_w - body_left, bottom: body_top };
        let tab_area = D2D_RECT_F { top: header_bottom, bottom: height - BODY_BOTTOM * s, ..header_row };
        let frame = Frame {
            row,
            slot: row,
            body,
            expanded: self.expanded,
            scale: s,
            headers: headers.then_some(header_row),
            // With the headers: on every tab, never on a notification (SKL AC45, AC51).
            pin: headers.then_some(!self.minimized()),
            tab: tab_area,
        };

        if self.pill_brush.is_none() {
            let black = D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
            self.pill_brush = Some(unsafe { self.renderer.target().CreateSolidColorBrush(&black, None)? });
        }
        let Self { renderer, pill_brush, components, hwnd, origin, .. } = self;
        renderer.draw(|target| unsafe {
            if let Some(brush) = pill_brush.as_ref() {
                target.FillRoundedRectangle(&shape, brush);
            }
            if !line {
                target.PushAxisAlignedClip(&visible, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                components.draw(target, &frame);
                target.PopAxisAlignedClip();
            }
        })?;
        renderer.present(*hwnd, *origin)
    }

    fn redraw(&mut self) {
        let _ = self.draw();
    }

    fn minimized(&self) -> bool {
        self.minimized_by_user || self.minimized_by_fullscreen
    }

    /// Click on the pin: the island stays expanded while the mouse is over it,
    /// the pin shows the new state (SKL AC46, AC47).
    fn toggle_minimized(&mut self) {
        (self.minimized_by_user, self.minimized_by_fullscreen) = toggle(self.minimized_by_user, self.minimized_by_fullscreen);
        self.redraw();
    }

    /// A full-screen application opened or closed (`ABN_FULLSCREENAPP`).
    fn set_fullscreen(&mut self, opening: bool) {
        let minimized = opening && fullscreen::foreground_on_primary();
        if minimized != self.minimized_by_fullscreen {
            self.minimized_by_fullscreen = minimized;
            self.redraw();
        }
    }

    fn click(&mut self, point: Point) {
        if self.components.pin_hit(point) {
            self.toggle_minimized();
        } else {
            let response = self.components.on_click(point);
            self.apply(response);
        }
    }

    /// Resizes the surface for the current body heights, then redraws.
    fn relayout(&mut self) {
        if self.layout().is_ok() {
            self.redraw();
        }
    }

    fn apply(&mut self, response: Response) {
        if response.relayout {
            self.relayout();
        } else if response.redraw {
            self.redraw();
        }
        if response.lists {
            self.components.sync_lists();
            self.save_settings();
        }
        if response.accounts {
            settings::window::set_accounts(&self.components.accounts());
            settings::window::set_items(&self.components.items());
            settings::window::set_sign_in_codes(&self.components.sign_in_codes());
            settings::window::set_entries(&self.components.entries());
            for (index, result) in self.components.take_entry_results() {
                settings::window::set_entry_result(index, result);
            }
            let (results, prompt) = self.components.take_panel_requests();
            for (index, result) in results {
                if result.is_err() && prompt.as_ref().is_some_and(|(prompted, _, _)| *prompted == index) {
                    self.prompt_result = Some(result);
                } else {
                    settings::window::set_add_result(index, result);
                }
            }
            if prompt.is_some() {
                self.prompt = prompt;
                unsafe {
                    let _ = PostMessageW(Some(self.hwnd), WM_OPEN_PROMPT, WPARAM(0), LPARAM(0));
                }
            }
        }
        self.next();
    }

    /// Shows a waiting notification when the island is free: mouse away and
    /// no display time running (spec NTF, AC1, AC4, AC5).
    fn next(&mut self) {
        if !self.tracking_mouse && !self.peek_timer {
            self.show_next();
        }
    }

    /// Shows the next waiting notification for its display time, in place of
    /// the current one and without a collapse. False when none waits.
    fn show_next(&mut self) -> bool {
        if !self.components.show_next() {
            return false;
        }
        // A notification shows without tab headers, on "Home" (SKL AC39).
        self.components.close_tab();
        self.peek_timer = true;
        unsafe {
            SetTimer(Some(self.hwnd), PEEK_TIMER_ID, PEEK_MS, None);
        }
        self.expanded = true;
        self.relayout();
        true
    }

    /// The notification shown ended: its display time is up or its sender
    /// was disabled. With the mouse over the island it stays (NTF AC3); otherwise
    /// the next one shows, or the island collapses (NTF AC1, AC5).
    fn end_notification(&mut self) {
        self.peek_timer = false;
        unsafe {
            let _ = KillTimer(Some(self.hwnd), PEEK_TIMER_ID);
        }
        if !self.tracking_mouse && !self.show_next() {
            self.set_expanded(false);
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

    /// Debug builds: the simulation delay ended (one shot). Like a real
    /// notification, it waits while the mouse is over the island.
    #[cfg(debug_assertions)]
    fn simulate(&mut self) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), SIMULATE_TIMER_ID);
        }
        self.components.simulate();
        self.next();
    }

    /// Debug builds: the next step of the simulated mail scenario; the timer
    /// stops after the last one.
    #[cfg(debug_assertions)]
    fn simulate_mail_step(&mut self) {
        let (response, last) = self.components.simulate_mail_step(self.scale);
        if last {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), SIMULATE_MAIL_TIMER_ID);
            }
        }
        self.apply(response);
    }

    fn save_settings(&self) {
        let _ = settings::store::save(&settings::store::Settings {
            enabled: self.components.states(),
            options: self.components.options().to_vec(),
            texts: self.components.texts().to_vec(),
            ignored: self.components.ignored().to_vec(),
            lists: self.components.lists().to_vec(),
            updates: self.updates.clone(),
        });
    }

    /// Runs the update worker only in an installed copy with "Check for
    /// updates" checked (UPD AC7, AC9).
    fn run_update_checks(&mut self) {
        if !(self.installed && self.updates.check) {
            self.update_worker = None;
        } else if self.update_worker.is_none() {
            self.update_worker = github_updates::Worker::start(self.hwnd).ok();
        }
    }

    /// An update posted by the worker; dropped once the worker is gone.
    fn on_update(&mut self, update: Update) {
        let Some(worker) = &self.update_worker else { return };
        let notification = match update {
            Update::Latest(latest) => {
                let notified = self.updates.notified.as_deref().and_then(Version::parse);
                if !Version::running().is_some_and(|running| release::should_notify(running, latest, notified)) {
                    return;
                }
                let click = worker.install_action(latest);
                self.updates.notified = Some(latest.to_string());
                self.save_settings();
                Notification {
                    title: format!("Notch {latest} is available"),
                    note: String::new(),
                    text: "Click to install".into(),
                    click: Some(click),
                }
            }
            Update::InstallFailed(version) => Notification {
                title: format!("Notch {version} could not be installed"),
                note: String::new(),
                text: String::new(),
                click: None,
            },
        };
        self.components.notify_update(notification);
        self.next();
    }

    /// One step of `--measure-tabs`; the timer stops after the last cycle.
    fn measure_tabs_step(&mut self) {
        match self.measure_tabs_step % MEASURE_TABS_CYCLE {
            0 => self.set_expanded(true),
            4 => self.set_expanded(false),
            _ => {
                let response = self.components.switch_tab();
                self.apply(response);
            }
        }
        self.measure_tabs_step += 1;
        if self.measure_tabs_step >= MEASURE_TABS_CYCLE * MEASURE_TABS_CYCLES {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), MEASURE_TABS_TIMER_ID);
            }
        }
    }

    /// Switches the shape in a single frame (SKL: no animation). A notification
    /// shown while expanded ends with the collapse.
    fn set_expanded(&mut self, expanded: bool) {
        if expanded == self.expanded {
            return;
        }
        self.expanded = expanded;
        // The surface shrinks when the card or a component tab went away; the
        // next expansion shows "Home" (SKL AC38, AC42).
        if !expanded {
            // Any collapse ends the notification's display time too (SKL AC20).
            if self.peek_timer {
                self.peek_timer = false;
                unsafe {
                    let _ = KillTimer(Some(self.hwnd), PEEK_TIMER_ID);
                }
            }
            let ended = self.components.end_notification();
            let closed = self.components.close_tab();
            if ended || closed {
                let _ = self.layout();
                self.reset_renderer();
            }
        }
        let _ = self.draw();
    }
}

/// Enables or disables a component and saves the settings.
/// Returns the component's actual state afterwards.
pub fn set_component(index: usize, enabled: bool) -> bool {
    let mut actual = !enabled;
    with_app(|app| {
        let showing = app.components.notification_shown();
        let changed = app.components.set_enabled(index, enabled, app.hwnd, app.scale, true).unwrap_or(false);
        let states = app.components.states();
        actual = states.get(index).copied().unwrap_or(false);
        if changed {
            app.save_settings();
            app.relayout();
        }
        // The notification shown came from the disabled component (NTF AC7).
        if showing && !app.components.notification_shown() {
            app.end_notification();
        }
    });
    actual
}

/// Sets a component option and saves the settings. Returns its actual state afterwards.
pub fn set_option(index: usize, option: usize, value: bool) -> bool {
    let mut actual = !value;
    with_app(|app| {
        if let Some(response) = app.components.set_option(index, option, value) {
            actual = value;
            app.save_settings();
            app.apply(response);
        }
    });
    actual
}

/// "Check for updates" in the settings panel (spec UPD, CMP AC20): saved,
/// then the worker starts and checks at once, or stops (UPD AC9).
pub fn set_check_updates(check: bool) {
    with_app(|app| {
        app.updates.check = check;
        app.save_settings();
        app.run_update_checks();
        if !check {
            let showing = app.components.notification_shown();
            app.components.drop_update_notifications();
            // The notification shown was an update one (NTF AC12).
            if showing && !app.components.notification_shown() {
                app.end_notification();
            }
        }
    });
}

/// "Add account" in the settings panel (spec CMP, AC18).
pub fn add_account(index: usize) {
    with_app(|app| {
        let response = app.components.add_account(index);
        app.apply(response);
    });
}

/// A text option left in the settings panel (spec GLB "Settings").
pub fn set_text(index: usize, text: usize, value: &str) {
    with_app(|app| {
        if let Some(response) = app.components.set_text(index, text, value) {
            app.save_settings();
            app.apply(response);
        }
    });
}

/// An item checked or unchecked in the settings panel (spec GLB AC23).
pub fn set_ignored(index: usize, ignored: Vec<String>) {
    with_app(|app| {
        if let Some(response) = app.components.set_ignored(index, ignored) {
            app.save_settings();
            app.apply(response);
        }
    });
}

/// The "Add account" prompt of the settings panel, filled (spec GLB).
pub fn add_account_with(index: usize, request: components::AccountRequest) {
    with_app(|app| {
        let response = app.components.add_account_with(index, request);
        app.apply(response);
    });
}

/// "Add" next to an editable list of the settings panel (spec GHB "Settings").
pub fn add_entry(index: usize, text: &str) {
    with_app(|app| {
        let response = app.components.add_entry(index, text);
        app.apply(response);
    });
}

/// "Remove" on an entry of an editable list.
pub fn remove_entry(index: usize, entry: &str) {
    with_app(|app| {
        let response = app.components.remove_entry(index, entry);
        app.apply(response);
    });
}

/// "Remove" in the settings panel (spec CMP, AC19).
pub fn remove_account(index: usize, address: &str) {
    with_app(|app| {
        let response = app.components.remove_account(index, address);
        app.apply(response);
    });
}

fn open_settings() {
    let states = APP.with(|cell| {
        cell.try_borrow().ok().and_then(|app| {
            app.as_ref().map(|a| {
                settings::window::Opening {
                    states: a.components.states(),
                    options: a.components.options().to_vec(),
                    accounts: a.components.accounts(),
                    texts: a.components.texts().to_vec(),
                    items: a.components.items(),
                    codes: a.components.sign_in_codes(),
                    entries: a.components.entries(),
                    updates: a.installed.then_some(a.updates.check),
                }
            })
        })
    });
    if let Some(opening) = states {
        settings::window::open(&opening);
    }
}

/// Shows the Settings / Quit menu. Must run without the app state borrowed:
/// the menu runs a modal loop that dispatches messages.
fn show_menu(hwnd: HWND) {
    match tray::show_menu(hwnd) {
        Some(MenuCommand::Settings) => open_settings(),
        Some(MenuCommand::OpenLog) => crate::log::open(),
        Some(MenuCommand::Quit) => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        // Choosing it again replaces the timer: the delay restarts.
        #[cfg(debug_assertions)]
        Some(MenuCommand::SimulateMail) => unsafe {
            SetTimer(Some(hwnd), SIMULATE_TIMER_ID, SIMULATE_DELAY_MS, None);
        },
        None => {}
    }
}

/// The tab headers show on the expanded island, except with a notification
/// (SKL AC39).
fn shows_headers(expanded: bool, notification: bool) -> bool {
    expanded && !notification
}

/// A click on the pin, from the flags (minimized by the user, by a full-screen
/// application) to the new ones: a minimized island, whatever minimized it,
/// goes back to its normal state (SKL AC47, AC48); otherwise the user
/// minimizes it (SKL AC46).
fn toggle(user: bool, fullscreen: bool) -> (bool, bool) {
    if user || fullscreen { (false, false) } else { (true, false) }
}

/// The island's size in DIPs for a component tab of `size` (width, content
/// height), within `max`: the work area less the margins (SKL AC41).
fn tab_canvas(size: (f32, f32), max: (f32, f32)) -> (f32, f32) {
    let (width, height) = size;
    (width.max(EXPANDED.width).min(max.0), COLLAPSED.height + HEADER_HEIGHT + height.min(max.1).max(0.0) + BODY_BOTTOM)
}

/// Client coordinates of a mouse message, in physical pixels.
fn point(lparam: LPARAM) -> Point {
    Point { x: (lparam.0 & 0xFFFF) as i16 as f32, y: ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 }
}

/// `measure_toggle`: expand and collapse every 700 ms, for
/// `scripts/measure.ps1`, which then needs no control of the mouse.
/// `measure_tabs`: expand, switch tabs and collapse a few times, then rest.
/// `simulate_mail`: debug builds play the simulated mail scenario (spec SKL,
/// AC30); release builds ignore it (AC33).
pub fn run(measure_toggle: bool, measure_tabs: bool, simulate_mail: bool) -> Result<()> {
    // LOG AC2, AC3.
    crate::log::event(&format!("Notch {} started", env!("CARGO_PKG_VERSION")));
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
        let saved = settings::store::load();
        let mut app = App {
            hwnd,
            renderer,
            pill_brush: None,
            components: Components::new(saved.options, saved.texts, saved.ignored, saved.lists),
            tray: None,
            appbar: None,
            expanded: false,
            minimized_by_user: false,
            minimized_by_fullscreen: false,
            tracking_mouse: false,
            peek_timer: false,
            updates: saved.updates,
            installed: github_updates::is_installed(),
            update_worker: None,
            dpi: 96,
            scale: 1.0,
            origin: POINT::default(),
            canvas: SIZE::default(),
            tab_size: None,
            prompt: None,
            prompt_result: None,
            measure_tabs_step: 0,
        };
        app.layout()?;
        for (index, enabled) in saved.enabled.into_iter().enumerate() {
            if enabled {
                let _ = app.components.set_enabled(index, true, hwnd, app.scale, false);
            }
        }
        app.layout()?;
        app.tray = Tray::new(hwnd, app.dpi).ok();
        app.appbar = Some(AppBar::new(hwnd));
        app.draw()?;
        app.run_update_checks();
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        TASKBAR_CREATED.set(tray::taskbar_created_message());

        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        if measure_toggle {
            SetTimer(Some(hwnd), MEASURE_TIMER_ID, MEASURE_HALF_CYCLE_MS, None);
        }
        if measure_tabs {
            SetTimer(Some(hwnd), MEASURE_TABS_TIMER_ID, MEASURE_HALF_CYCLE_MS, None);
        }
        #[cfg(debug_assertions)]
        if simulate_mail {
            with_app(App::simulate_mail_step);
            SetTimer(Some(hwnd), SIMULATE_MAIL_TIMER_ID, SIMULATE_MAIL_STEP_MS, None);
        }
        #[cfg(not(debug_assertions))]
        let _ = simulate_mail;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if settings::window::handle_dialog_message(&msg) {
                continue;
            }
            DispatchMessageW(&msg);
        }

        APP.with(|cell| cell.borrow_mut().take());
    }
    // LOG AC3.
    crate::log::quit();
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
                    app.set_expanded(true);
                }
                let response = app.components.on_hover(Some(point(lparam)));
                app.apply(response);
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                app.tracking_mouse = false;
                // Shows a waiting notification without a collapse (NTF AC4).
                let response = app.components.on_hover(None);
                app.apply(response);
                // A notification shown keeps the island expanded until its end.
                if !app.peek_timer {
                    app.set_expanded(false);
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            with_app(|app| app.click(point(lparam)));
            LRESULT(0)
        }
        WM_APPBAR => {
            if let Some(opening) = fullscreen::decode(wparam, lparam) {
                with_app(|app| app.set_fullscreen(opening));
            }
            LRESULT(0)
        }
        WM_COMPONENT => {
            // Taken back first, so that it is freed even when the app is busy.
            let mut payload = Some(unsafe { components::take_payload(lparam) });
            with_app(|app| {
                if let Some(payload) = payload.take() {
                    let response = app.components.on_message(wparam, payload);
                    app.apply(response);
                }
            });
            LRESULT(0)
        }
        WM_GITHUB_UPDATES => {
            // Taken back first, so that it is freed even when the app is busy.
            let update = unsafe { github_updates::take_update(lparam) };
            with_app(|app| app.on_update(update));
            LRESULT(0)
        }
        WM_TIMER => {
            let id = wparam.0;
            with_app(|app| {
                #[cfg(debug_assertions)]
                if id == SIMULATE_TIMER_ID {
                    app.simulate();
                    return;
                }
                #[cfg(debug_assertions)]
                if id == SIMULATE_MAIL_TIMER_ID {
                    app.simulate_mail_step();
                    return;
                }
                if id == MEASURE_TIMER_ID {
                    let expanded = !app.expanded;
                    app.set_expanded(expanded);
                } else if id == MEASURE_TABS_TIMER_ID {
                    app.measure_tabs_step();
                } else if id == PEEK_TIMER_ID {
                    app.end_notification();
                } else if let Some(response) = app.components.on_timer(id) {
                    app.apply(response);
                }
            });
            LRESULT(0)
        }
        WM_TIMECHANGE => {
            with_app(|app| {
                let response = app.components.on_event(SystemEvent::TimeChanged);
                app.apply(response);
            });
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            if wparam.0 as u32 == PBT_APMRESUMEAUTOMATIC {
                with_app(|app| {
                    let response = app.components.on_event(SystemEvent::Resumed);
                    app.apply(response);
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
        WM_OPEN_PROMPT => {
            let (mut prompt, mut result) = (None, None);
            with_app(|app| (prompt, result) = (app.prompt.take(), app.prompt_result.take()));
            if let Some((index, address, token)) = prompt {
                open_settings();
                settings::window::open_add_account(index, &address, token);
                if let Some(result) = result {
                    settings::window::set_add_result(index, result);
                }
            }
            LRESULT(0)
        }
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        // Windows ends the session: the process may be stopped before the
        // message loop ends (LOG design D6).
        WM_ENDSESSION if wparam.0 != 0 => {
            crate::log::quit();
            LRESULT(0)
        }
        WM_DESTROY => {
            with_app(|app| {
                app.tray = None;
                app.appbar = None;
            });
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        m if m != 0 && m == TASKBAR_CREATED.get() => {
            with_app(|app| {
                if let Some(tray) = &app.tray {
                    tray.add();
                }
                if let Some(appbar) = &app.appbar {
                    appbar.register();
                }
            });
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_headers_during_a_notification() {
        // SKL AC39: a notification shows the clock and its card, no header.
        assert!(!shows_headers(true, true));
        assert!(shows_headers(true, false));
        assert!(!shows_headers(false, false));
    }

    #[test]
    fn the_pin_minimizes_and_restores() {
        // SKL AC46: in its normal state, the pin minimizes the island.
        assert_eq!(toggle(false, false), (true, false));
        // SKL AC47: minimized with the pin, it restores it.
        assert_eq!(toggle(true, false), (false, false));
        // SKL AC48: minimized by a full-screen application, it restores it too.
        assert_eq!(toggle(false, true), (false, false));
        assert_eq!(toggle(true, true), (false, false));
    }

    #[test]
    fn a_tab_is_no_wider_than_the_monitor() {
        // SKL AC41: the GitLab tab (964 DIPs) on a monitor whose work area leaves 800 DIPs.
        let (width, _) = tab_canvas((964.0, 300.0), (800.0, 1_000.0));
        assert_eq!(width, 800.0);
        // On a wide monitor, the tab's own width; never narrower than the expanded island.
        assert_eq!(tab_canvas((964.0, 300.0), (2_528.0, 1_000.0)).0, 964.0);
        assert_eq!(tab_canvas((100.0, 300.0), (2_528.0, 1_000.0)).0, EXPANDED.width);
    }
}