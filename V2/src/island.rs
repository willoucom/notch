//! The island: `specs-v2/structural/island.md`.

use std::rc::Rc;

use design_system::island::{self, island};
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Pixels, Render, Result,
    Styled, Task, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, point, size,
};

use crate::{clock::Clock, system::System, window::NativeWindow};

pub struct Island {
    system: Rc<dyn System>,
    clock: Entity<Clock>,
    window: NativeWindow,
}

/// Displays the island on the main screen.
pub fn open(system: Rc<dyn System>, cx: &mut App) -> Task<Result<WindowHandle<Island>>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds(system.as_ref(), cx))),
        titlebar: None,
        focus: false,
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
        let native = NativeWindow::new(window, move || {
            let this = this.clone();
            // Windows can send a message while the application is being updated.
            async_cx
                .spawn(async move |cx| this.update(cx, Self::refresh).ok())
                .detach();
        });
        native.place(bounds(system.as_ref(), cx));

        Self {
            clock: cx.new(|cx| Clock::new(system.clone(), cx)),
            system,
            window: native,
        }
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
            .child(self.clock.clone())
    }
}
