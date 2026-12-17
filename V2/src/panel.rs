//! The panel: `specs-v2/structural/panel.md`.

use std::rc::Rc;

use design_system::{
    island,
    panel::{self, panel},
};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, MouseButton,
    MouseUpEvent, Pixels, Point, Render, Result, Task, Window, WindowHandle, point, size,
};

use crate::{
    island::Island,
    system::System,
    window::{self, Event, NativeWindow, WindowStack},
};

pub struct Panel {
    system: Rc<dyn System>,
    island: Entity<Island>,
    island_window: WindowHandle<Island>,
    window: NativeWindow,
    is_displayed: bool,
    _stack: WindowStack,
}

/// Creates the panel, which is displayed when the mouse pointer is over the
/// island.
pub fn open(
    system: Rc<dyn System>,
    island_window: WindowHandle<Island>,
    cx: &mut App,
) -> Task<Result<WindowHandle<Panel>>> {
    let options = window::options(bounds(system.as_ref(), cx));
    let island = match island_window.entity(cx) {
        Ok(island) => island,
        Err(error) => return Task::ready(Err(error)),
    };
    cx.open_window(options, move |window, cx| {
        cx.new(|cx| Panel::new(system, island, island_window, window, cx))
    })
}

fn bounds(system: &dyn System, cx: &App) -> Bounds<Pixels> {
    window::place_on_screen(size(panel::WIDTH, panel::HEIGHT), system, cx)
}

impl Panel {
    fn new(
        system: Rc<dyn System>,
        island: Entity<Island>,
        island_window: WindowHandle<Island>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_appearance(window, |_, _, cx| cx.notify())
            .detach();
        cx.subscribe(&island, |this, island, event, cx| {
            let source = island.read(cx).window();
            this.on_surface_event(event, source, cx);
        })
        .detach();

        let native = NativeWindow::new(window, Self::on_event, cx);
        native.place(bounds(system.as_ref(), cx));

        Self {
            _stack: WindowStack::new(island.read(cx).window(), native),
            system,
            island,
            island_window,
            window: native,
            is_displayed: false,
        }
    }

    fn on_event(&mut self, event: Event, _: &mut Window, cx: &mut Context<Self>) {
        self.on_surface_event(&event, self.window, cx);
    }

    /// `source` is the window, of the island or of the panel, that received
    /// `event`.
    fn on_surface_event(&mut self, event: &Event, source: NativeWindow, cx: &mut Context<Self>) {
        match event {
            Event::DataChange => {
                self.window.place(bounds(self.system.as_ref(), cx));
                self.update_display(cx);
            }
            Event::PointerMove => {
                self.update_display(cx);
            }
            Event::PointerLeave | Event::MenuClose => {
                let reached = self.update_display(cx);
                // The mouse pointer can leave the window it reached before this
                // window receives any message.
                if let Some(reached) = reached
                    && self.is_displayed
                    && (reached != source || matches!(event, Event::MenuClose))
                {
                    reached.track_pointer_leave();
                }
            }
            Event::NotificationIconRightClick(_) | Event::TaskbarRestart => {}
        }
    }

    /// Displays or hides the panel, and returns the window, of the island or of
    /// the panel, whose place holds the mouse pointer.
    fn update_display(&mut self, cx: &mut Context<Self>) -> Option<NativeWindow> {
        let island = self.island.read(cx);
        let island_window = island.window();
        let is_menu_open = island.is_surface_menu_open();
        // The place of the panel contains the one of the island.
        let pointed = self.system.mouse_pointer().and_then(|pointer| {
            [island_window, self.window]
                .into_iter()
                .find(|window| window.contains(pointer))
        });

        let is_displayed = pointed == Some(island_window)
            || self.is_displayed && (pointed.is_some() || is_menu_open);
        if is_displayed != self.is_displayed {
            self.is_displayed = is_displayed;
            let panel = self.window;
            // gpui draws the window while Windows shows it, which it cannot do
            // while the application is being updated.
            cx.spawn(async move |_, _| {
                if is_displayed {
                    panel.show_below(island_window);
                } else {
                    panel.hide();
                }
            })
            .detach();
        }
        pointed
    }

    /// Opens the menu at `pointer`, in the coordinates of the panel. The menu
    /// belongs to the window of the island: the panel is never active, so the
    /// focus does not move when it disappears.
    fn open_menu(&self, pointer: Point<Pixels>, cx: &mut App) {
        let island_left = (panel::WIDTH - island::WIDTH) / 2.;
        let pointer = point(pointer.x - island_left, pointer.y);
        self.island_window
            .update(cx, |island, window, cx| {
                island.open_surface_menu(pointer, window, cx);
            })
            .expect("the island is displayed as long as the application runs");
    }
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        panel(self.system.theme(cx), &self.system.accent()).on_mouse_up(
            MouseButton::Right,
            cx.listener(|this, event: &MouseUpEvent, _, cx| this.open_menu(event.position, cx)),
        )
    }
}
