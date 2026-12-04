//! One DirectWrite factory shared by the enabled components (spec 005, D5).
//!
//! Isolated, so that its font caches belong to Notch alone and are freed
//! with it: created with the first component that draws text, released with
//! the last one. With every component disabled, no factory exists (002 AC10).

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_ISOLATED, DWriteCreateFactory, IDWriteFactory};
use windows::core::Result;

thread_local! {
    static FACTORY: RefCell<Weak<IDWriteFactory>> = const { RefCell::new(Weak::new()) };
}

/// The shared factory, created when no component holds it.
pub fn factory() -> Result<Rc<IDWriteFactory>> {
    FACTORY.with(|cell| {
        if let Some(factory) = cell.borrow().upgrade() {
            return Ok(factory);
        }
        let factory = Rc::new(unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_ISOLATED)? });
        *cell.borrow_mut() = Rc::downgrade(&factory);
        Ok(factory)
    })
}
