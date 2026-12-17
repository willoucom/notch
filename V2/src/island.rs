//! The island: `specs-v2/structural/island.md`.

use std::rc::Rc;

use design_system::island::{self, island};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, MouseButton,
    MouseUpEvent, ParentElement, Pixels, Point, Render, Result, Styled, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, actions,
    component::native_menu::NativeMenu, point, size,
};
use windows::Win32::Foundation::HWND;

use crate::{
    clock::Clock,
    system::System,
    window::{Event, NativeWindow},
};

actions!(notch, [Quit]);

pub struct Island {
    system: Rc<dyn System>,
    clock: Entity<Clock>,
    icon: NotificationIcon,
    window: NativeWindow,
}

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
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds(system.as_ref(), cx))),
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
    };
    cx.open_window(options, |window, cx| {
        cx.new(|cx| Island::new(system, window, cx))
    })
}

/// The place of the island: the middle of the top edge of the main screen.
fn bounds(system: &dyn System, cx: &App) -> Bounds<Pixels> {
    let screen = system
        .screens(cx)
        .into_iter()
        .find(|screen| screen.is_main)
        .expect("Windows has a main screen")
        .bounds;
    let left = screen.center().x - island::WIDTH / 2.;
    Bounds::new(
        point(left, screen.top()),
        size(island::WIDTH, island::HEIGHT),
    )
}

impl Island {
    fn new(system: Rc<dyn System>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();

        let this = cx.weak_entity();
        let async_cx = cx.to_async();
        let handle = window.window_handle();
        let native = NativeWindow::new(window, move |event| {
            let this = this.clone();
            // Windows can send a message while the application is being updated.
            async_cx
                .spawn(async move |cx| {
                    cx.update_window(handle, |_, window, cx| {
                        this.update(cx, |this, cx| this.on_event(event, window, cx))
                    })
                })
                .detach();
        });
        native.place(bounds(system.as_ref(), cx));

        Self {
            clock: cx.new(|cx| Clock::new(system.clone(), cx)),
            icon: NotificationIcon::new(system.clone(), native.hwnd()),
            system,
            window: native,
        }
    }

    fn on_event(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::DataChange => self.refresh(cx),
            Event::NotificationIconRightClick(pointer) => self.open_menu(pointer, window, cx),
            Event::TaskbarRestart => self.icon.add(),
        }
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
                    this.open_menu(event.position, window, cx);
                }),
            )
            .child(self.clock.clone())
    }
}
