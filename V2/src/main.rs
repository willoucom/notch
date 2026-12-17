#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::rc::Rc;

use notch::system::Windows;

fn main() {
    notch::run(Rc::new(Windows));
}
