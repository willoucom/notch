#![windows_subsystem = "windows"]

use std::rc::Rc;

use notch::{VERSION_NAME, WindowsSystem, email::Gmail, start};
use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;

fn main() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .backend_name("winit".into())
        // The installer finds the production version with it.
        .with_winit_window_attributes_hook(|attributes| attributes.with_class_name(VERSION_NAME))
        .select()?;
    // The island is displayed as long as it is held.
    let Some(_island) = start(Rc::new(WindowsSystem), Rc::new(Gmail))? else {
        return Ok(());
    };
    slint::run_event_loop()
}
