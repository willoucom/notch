//! The application described in `specs-v2`.

pub mod clock;
pub mod island;
pub mod panel;
pub mod system;
mod window;

use std::rc::Rc;

use gpui_kit::{App, Result, Task, WindowHandle};
use island::Island;
use panel::Panel;
use system::System;
use windows::{Win32::System::Threading::CreateMutexW, core::w};

/// Opens the windows of the application.
pub fn open(
    system: Rc<dyn System>,
    cx: &mut App,
) -> Task<Result<(WindowHandle<Island>, WindowHandle<Panel>)>> {
    let island = island::open(system.clone(), cx);
    cx.spawn(async move |cx| {
        let island = island.await?;
        let panel = cx.update(|cx| panel::open(system, island, cx)).await?;
        Ok((island, panel))
    })
}

/// Runs the application until the user quits it.
pub fn run(system: Rc<dyn System>) {
    // The installer knows from the mutex `Notch` that the application runs. The
    // handle stays open: Windows closes it when the process ends.
    unsafe { CreateMutexW(None, false, w!("Notch")) }.expect("the mutex Notch is created");
    gpui_kit::application().run(move |cx| {
        design_system::init(cx);
        cx.on_action(|_: &island::Quit, cx| cx.quit());
        let windows = open(system, cx);
        cx.spawn(async move |_| {
            windows.await.expect("the island and the panel open");
        })
        .detach();
    });
}
