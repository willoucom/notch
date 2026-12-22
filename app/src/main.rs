#![windows_subsystem = "windows"]

use std::rc::Rc;

use notch::{WindowsSystem, start};

fn main() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .select()?;
    // The island is displayed as long as it is held.
    let Some(_island) = start(Rc::new(WindowsSystem))? else {
        return Ok(());
    };
    slint::run_event_loop()
}
