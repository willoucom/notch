//! The test bench: the data that it sets, and what it stands in for.

// Each test file uses a part of the test bench.
#![allow(dead_code)]

use std::{
    cell::{Cell, RefCell},
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    thread,
};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use notch::{IslandWindow, Palette, System, Theme, start};
use slint::{
    Color, ComponentHandle, LogicalPosition,
    language::ColorScheme,
    platform::{PointerEventButton, WindowEvent, update_timers_and_animations},
};
use windows::Win32::Foundation::SYSTEMTIME;

/// A window in the order of the windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stacked {
    Island,
    /// A topmost window of another application, by its name.
    Topmost(&'static str),
}

pub struct Bench {
    /// Another instance of the same version of the application runs.
    pub same_version_runs: Cell<bool>,
    pub local_time: Cell<SYSTEMTIME>,
    short_time_format: &'static str,
    /// The order of the windows, from front to back.
    pub order: RefCell<Vec<Stacked>>,
    foreground_came: RefCell<Option<Box<dyn Fn()>>>,
    /// The window region holds the panel, not only the island.
    pub panel_in_region: Cell<bool>,
    pub stopped: Cell<bool>,
    /// The path of the file that stands in for the settings file.
    pub settings_file: PathBuf,
    /// The startup entry is present.
    pub startup_entry: Cell<bool>,
}

impl Bench {
    /// No other instance; local time 2 March 2026 09:05:30; short time format
    /// `HH:mm`; settings file and its folder absent; startup entry absent; app
    /// mode light.
    pub fn new() -> Rc<Self> {
        i_slint_backend_testing::init_no_event_loop();
        set_app_mode(ColorScheme::Light);
        Rc::new(Self {
            same_version_runs: Cell::new(false),
            local_time: Cell::new(time(9, 5, 30)),
            short_time_format: "HH:mm",
            order: RefCell::default(),
            foreground_came: RefCell::default(),
            panel_in_region: Cell::new(false),
            stopped: Cell::new(false),
            settings_file: absent_settings_file(),
            startup_entry: Cell::new(false),
        })
    }

    /// Writes the settings file, in its folder.
    pub fn write_settings(&self, content: &str) {
        fs::create_dir_all(self.settings_file.parent().unwrap()).unwrap();
        fs::write(&self.settings_file, content).unwrap();
    }

    /// The content of the settings file.
    pub fn saved_settings(&self) -> serde_json::Value {
        let content = fs::read(&self.settings_file).unwrap();
        serde_json::from_slice(&content).unwrap()
    }

    /// Starts the application; `None` when it stops at once.
    pub fn start(self: &Rc<Self>) -> Option<IslandWindow> {
        start(self.clone()).expect("the application starts")
    }

    /// The topmost window `window` of another application comes to the
    /// foreground, in front of the other windows.
    pub fn bring_to_foreground(&self, window: &'static str) {
        self.to_front(Stacked::Topmost(window));
        let came = self.foreground_came.borrow();
        came.as_ref()
            .expect("the application watches the foreground window")();
    }

    fn to_front(&self, window: Stacked) {
        let mut order = self.order.borrow_mut();
        order.retain(|stacked| *stacked != window);
        order.insert(0, window);
    }
}

impl System for Bench {
    fn take_single_instance(&self) -> bool {
        !self.same_version_runs.get()
    }

    fn local_time(&self) -> SYSTEMTIME {
        self.local_time.get()
    }

    fn short_time_format(&self) -> String {
        self.short_time_format.into()
    }

    fn settings_file(&self) -> PathBuf {
        self.settings_file.clone()
    }

    fn write_startup_entry(&self) {
        self.startup_entry.set(true);
    }

    fn delete_startup_entry(&self) {
        self.startup_entry.set(false);
    }

    fn place(&self, _: &IslandWindow) {
        self.to_front(Stacked::Island);
    }

    fn set_region(&self, _: &IslandWindow, panel_displayed: bool) {
        self.panel_in_region.set(panel_displayed);
    }

    fn bring_to_front(&self, _: &IslandWindow) {
        self.to_front(Stacked::Island);
    }

    fn watch_foreground(&self, came: Box<dyn Fn()>) {
        self.foreground_came.replace(Some(came));
    }

    fn stop(&self) {
        self.stopped.set(true);
    }
}

/// The path of a settings file of the running test, absent with its folder.
fn absent_settings_file() -> PathBuf {
    let thread = thread::current();
    let test = thread.name().expect("the thread has the name of its test");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    folder.join("Notch").join("settings.json")
}

/// The app mode of the personalization settings of Windows, as Slint receives
/// it.
pub fn set_app_mode(app_mode: ColorScheme) {
    i_slint_core::with_existing_context(|context| context.set_color_scheme(app_mode))
        .expect("the test bench is started");
    update_timers_and_animations();
}

/// The theme in which the island and the panel are displayed.
pub fn theme(island: &IslandWindow) -> &'static str {
    let palette = island.global::<Palette>().get_background().color();
    let surface = island.global::<Theme>().get_surface_color().color();
    let (light, dark, black) = (
        Color::from_rgb_u8(0xFA, 0xFA, 0xFA),
        Color::from_rgb_u8(0x1C, 0x1C, 0x1C),
        Color::from_rgb_u8(0, 0, 0),
    );
    if (palette, surface) == (light, light) {
        "light"
    } else if (palette, surface) == (dark, dark) {
        "dark"
    } else if (palette, surface) == (dark, black) {
        "black"
    } else {
        panic!("no theme has the colors {palette:?} and {surface:?}");
    }
}

/// 2 March 2026, at `hour`:`minute`:`second`.
pub fn time(hour: u16, minute: u16, second: u16) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: 2026,
        wMonth: 3,
        wDayOfWeek: 1,
        wDay: 2,
        wHour: hour,
        wMinute: minute,
        wSecond: second,
        wMilliseconds: 0,
    }
}

/// The texts that the island displays: its clock.
pub fn clock(island: &IslandWindow) -> Vec<String> {
    let texts = ElementQuery::from_root(island)
        .match_accessible_role(AccessibleRole::Text)
        .find_all();
    labels(&texts)
}

pub fn right_click(island: &IslandWindow) {
    island.set_pointer_inside(true);
    ElementQuery::from_root(island)
        .match_id("IslandWindow::island-area")
        .find_first()
        .expect("the island is in its window")
        .mock_single_click(PointerEventButton::Right);
}

/// Moves the pointer over the island.
pub fn point_at_island(island: &IslandWindow) {
    move_pointer(island, 470., 16.);
}

/// Moves the pointer over the panel, outside the island.
pub fn point_at_panel(island: &IslandWindow) {
    move_pointer(island, 30., 60.);
}

pub fn move_pointer(island: &IslandWindow, x: f32, y: f32) {
    island.set_pointer_inside(true);
    dispatch(
        island,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        },
    );
}

/// Moves the pointer out of the island and of the panel.
pub fn point_outside(island: &IslandWindow) {
    island.set_pointer_inside(false);
    dispatch(island, WindowEvent::PointerExited);
}

fn dispatch(island: &IslandWindow, event: WindowEvent) {
    island.window().dispatch_event(event);
    update_timers_and_animations();
}

/// The panel of the design system, while it is displayed.
pub fn panel(island: &IslandWindow) -> Option<ElementHandle> {
    ElementQuery::from_root(island)
        .match_inherits("Panel")
        .find_first()
}

/// The tabs of the displayed panel, in their order.
pub fn tabs(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementQuery::from_root(island)
        .match_accessible_role(AccessibleRole::Tab)
        .find_all()
}

/// Displays the panel, then selects its tab of the options.
pub fn open_options(island: &IslandWindow) {
    point_at_island(island);
    tabs(island)[0].mock_single_click(PointerEventButton::Left);
}

/// The combo boxes that the panel displays.
pub fn combo_boxes(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_type_name(island, "ComboBox").collect()
}

/// The switches that the panel displays.
pub fn switches(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementQuery::from_root(island)
        .match_accessible_role(AccessibleRole::Switch)
        .find_all()
}

/// Whether the switch is on.
pub fn switch_is_on(island: &IslandWindow) -> bool {
    switches(island)[0].accessible_checked().unwrap()
}

/// Turns the switch on or off.
pub fn click_switch(island: &IslandWindow) {
    switches(island)[0].mock_single_click(PointerEventButton::Left);
    update_timers_and_animations();
}

/// The items of the open list of the combo box.
pub fn list_items(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_type_name(island, "ListItem").collect()
}

/// The title of the selected item of the combo box.
pub fn selected_item(island: &IslandWindow) -> String {
    combo_boxes(island)[0].accessible_value().unwrap().into()
}

/// Opens the list of the combo box.
pub fn open_list(island: &IslandWindow) {
    combo_boxes(island)[0].mock_single_click(PointerEventButton::Left);
    update_timers_and_animations();
}

/// Selects the item of this title in the combo box.
pub fn select_item(island: &IslandWindow, title: &str) {
    open_list(island);
    list_items(island)
        .iter()
        .find(|item| item.accessible_label().unwrap() == title)
        .expect("the list has the item")
        .mock_single_click(PointerEventButton::Left);
    update_timers_and_animations();
}

/// The titles of the items of the open context menu, which Slint draws itself
/// in the test bench.
pub fn context_menu(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_id(island, "MenuItemBase::label").collect()
}

pub fn labels(elements: &[ElementHandle]) -> Vec<String> {
    elements
        .iter()
        .filter_map(|element| element.accessible_label())
        .map(Into::into)
        .collect()
}
