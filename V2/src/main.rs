#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::rc::Rc;

use notch::{island, system::Windows};

fn main() {
    gpui_kit::application().run(|cx| {
        design_system::init(cx);
        let island = island::open(Rc::new(Windows), cx);
        cx.spawn(async move |_| {
            island.await.expect("the island opens");
        })
        .detach();
    });
}
