//! The application described in `specs-v2`.

pub mod clock;
pub mod island;
pub mod system;
mod window;

use std::rc::Rc;

use system::System;

/// Runs the application until the user quits it.
pub fn run(system: Rc<dyn System>) {
    gpui_kit::application().run(move |cx| {
        design_system::init(cx);
        cx.on_action(|_: &island::Quit, cx| cx.quit());
        let island = island::open(system, cx);
        cx.spawn(async move |_| {
            island.await.expect("the island opens");
        })
        .detach();
    });
}
