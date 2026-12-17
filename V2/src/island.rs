//! The island: `specs-v2/structural/island.md`.

use std::rc::Rc;

use design_system::island::{self, island};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, EventEmitter, InteractiveElement, IntoElement,
    MouseButton, MouseUpEvent, ParentElement, Pixels, Point, Render, Result, Styled, Task, Window,
    WindowHandle, actions, component::native_menu::NativeMenu, size,
};
use windows::Win32::Foundation::HWND;

use crate::{
    clock::Clock,
    system::System,
    window::{self, Event, NativeWindow},
};

actions!(notch, [Quit]);

pub struct Island {
    system: Rc<dyn System>,
    clock: Entity<Clock>,
    icon: NotificationIcon,
    window: NativeWindow,
    is_surface_menu_open: bool,
}

/// What the island receives from Windows, for the panel.
impl EventEmitter<Event> for Island {}

/// The icon in the notification area, removed when it is dropped.
struct NotificationIcon {
    system: Rc<dyn System>,
    window: HWND,
}

impl NotificationIcon {
    fn new(system: Rc<dyn System>, window: HWND) -> Self {
        let icon = Self { system, window };
        icon.add();
        icon
    }

    fn add(&self) {
        self.system.add_notification_icon(self.window);
    }
}

impl Drop for NotificationIcon {
    fn drop(&mut self) {
        self.system.remove_notification_icon(self.window);
    }
}

/// Displays the island on the main screen.
pub fn open(system: Rc<dyn System>, cx: &mut App) -> Task<Result<WindowHandle<Island>>> {
    let options = window::options(bounds(system.as_ref(), cx));
    cx.open_window(options, |window, cx| {
        cx.new(|cx| Island::new(system, window, cx))
    })
}

fn bounds(system: &dyn System, cx: &App) -> Bounds<Pixels> {
    window::place_on_screen(size(island::WIDTH, island::HEIGHT), system, cx)
}

impl Island {
    fn new(system: Rc<dyn System>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();

        let native = NativeWindow::new(window, Self::on_event, cx);
        native.place(bounds(system.as_ref(), cx));
        native.show();

        Self {
            clock: cx.new(|cx| Clock::new(system.clone(), cx)),
            icon: NotificationIcon::new(system.clone(), native.hwnd()),
            system,
            window: native,
            is_surface_menu_open: false,
        }
    }

    pub(crate) fn window(&self) -> NativeWindow {
        self.window
    }

    /// Whether the menu is open, from the island or from the panel.
    pub(crate) fn is_surface_menu_open(&self) -> bool {
        self.is_surface_menu_open
    }

    fn on_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::DataChange => self.refresh(cx),
            Event::NotificationIconRightClick(pointer) => self.open_menu(pointer, window, cx),
            Event::TaskbarRestart => self.icon.add(),
            Event::MenuClose => self.is_surface_menu_open = false,
            Event::PointerMove | Event::PointerLeave => {}
        }
        cx.emit(event);
    }

    /// Opens the menu from the island or from the panel, at `pointer`, in the
    /// coordinates of the window of the island.
    pub(crate) fn open_surface_menu(
        &mut self,
        pointer: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.is_surface_menu_open = true;
        self.open_menu(pointer, window, cx);
    }

    /// Opens the menu at `pointer`, in the coordinates of the window.
    fn open_menu(&self, pointer: Point<Pixels>, window: &mut Window, cx: &mut App) {
        // The menu has the theme of the gpui-kit controls.
        self.system.theme(cx).apply(&self.system.accent(), cx);
        NativeMenu::new()
            .menu("Quit", Box::new(Quit))
            .show(pointer, window, cx);
    }

    /// Takes the current data of Windows into account.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.window.place(bounds(self.system.as_ref(), cx));
        self.clock.update(cx, Clock::refresh);
    }
}

impl Render for Island {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        island(self.system.theme(cx), &self.system.accent())
            .flex()
            .items_center()
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.open_surface_menu(event.position, window, cx);
                }),
            )
            .child(self.clock.clone())
    }
}
