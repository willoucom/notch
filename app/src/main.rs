#![windows_subsystem = "windows"]

use std::rc::Rc;

use notch::{
    GitHub, WindowsSystem, add_error,
    calendar::{GoogleCalendar, OutlookCalendar},
    code_review,
    email::{Gmail, Outlook},
    start, window_attributes,
};

fn main() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(window_attributes)
        .select()?;
    let system = Rc::new(WindowsSystem);
    // The island is displayed as long as it is held.
    let Some(_island) = start(
        system.clone(),
        vec![Rc::new(Gmail), Rc::new(Outlook)],
        vec![Rc::new(GoogleCalendar), Rc::new(OutlookCalendar)],
        Rc::new(code_review::GitHub),
        Rc::new(code_review::GitLab),
        Rc::new(GitHub),
    )?
    else {
        return Ok(());
    };
    match slint::run_event_loop() {
        Ok(()) => Ok(()),
        Err(error) => {
            add_error(&*system, &error);
            Err(error)
        }
    }
}
