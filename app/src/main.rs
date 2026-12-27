#![windows_subsystem = "windows"]

use std::rc::Rc;

use notch::{
    GitHub, WindowsSystem,
    calendar::{GoogleCalendar, OutlookCalendar},
    email::{Gmail, Outlook},
    start, window_attributes,
};

fn main() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(window_attributes)
        .select()?;
    // The island is displayed as long as it is held.
    let Some(_island) = start(
        Rc::new(WindowsSystem),
        vec![Rc::new(Gmail), Rc::new(Outlook)],
        vec![Rc::new(GoogleCalendar), Rc::new(OutlookCalendar)],
        Rc::new(GitHub),
    )?
    else {
        return Ok(());
    };
    slint::run_event_loop()
}
