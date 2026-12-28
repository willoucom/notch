//! The showcase described in `README.md`: the island and the panel of the
//! design system, working as in the application, in a transparent window
//! without frame at the top of the main screen, and the notification, in a
//! second one below the island. Both are out of the taskbar.

use std::{cell::Cell, rc::Rc, time::Duration};

use slint::{
    PhysicalPosition, SharedString, Timer,
    platform::Key,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{
            event::WindowEvent,
            platform::windows::{CornerPreference, WindowAttributesExtWindows, WindowExtWindows},
            raw_window_handle::{HasWindowHandle, RawWindowHandle},
            window::Window,
        },
    },
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{CreateRectRgn, SetWindowRgn},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongPtrW, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WM_NCACTIVATE, WS_CAPTION,
        },
    },
};

slint::include_modules!();

/// The delay between the click on `Send a notification` and the notification.
const NOTIFICATION_DELAY: Duration = Duration::from_secs(10);

/// The distance between the top edge of the main screen and the notification,
/// in epx.
const NOTIFICATION_TOP: f32 = 32.;

/// The handle of the window for Windows.
fn hwnd(window: &Window) -> isize {
    let handle = window.window_handle().expect("the window has a handle");
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        unreachable!("a window on Windows is a Win32 window");
    };
    handle.hwnd.get()
}

/// Prevents Windows from drawing the frame of the window: winit covers the
/// frame with the content of the window, but Windows still draws it, over this
/// content, when the window region or the focus changes.
fn prevent_frame_drawing(window: &Window) {
    unsafe extern "system" fn handle_message(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        // With -1, Windows changes the focus without drawing the title bar,
        // which it draws even on a window without WS_CAPTION.
        let lparam = if message == WM_NCACTIVATE {
            LPARAM(-1)
        } else {
            lparam
        };
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }
    let hwnd = HWND(hwnd(window) as _);
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) & !(WS_CAPTION.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        // Windows applies the new style to the frame.
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        )
        .expect("Windows removes the title bar");
    }
    assert!(
        unsafe { SetWindowSubclass(hwnd, Some(handle_message), 0, 0) }.as_bool(),
        "Windows lets the window handle its messages"
    );
}

/// Makes the island the window region while the panel is not displayed, and
/// the whole window otherwise: outside the window region, the pointer reaches
/// the windows behind.
fn set_region(window: &Window, showcase: &Showcase) {
    let region = (!showcase.get_panel_displayed()).then(|| {
        let island_width = showcase.get_island_width();
        let scale = window.scale_factor() as f32;
        let physical = |length: f32| (length * scale).round() as i32;
        let width = showcase.window().size().to_logical(scale).width;
        let left = (width - island_width) / 2.;
        unsafe {
            CreateRectRgn(
                physical(left),
                0,
                physical(left + island_width),
                physical(showcase.get_island_height()),
            )
        }
    });
    // Windows owns the region once it is set.
    assert!(
        unsafe { SetWindowRgn(HWND(hwnd(window) as _), region, true) } != 0,
        "Windows sets the window region"
    );
}

/// Tells Slint each time the pointer leaves the window: Slint ignores it while
/// it believes a button pressed, and the context menu can keep for itself the
/// release of the right button that opened it. Tells the showcase too, whether
/// the pointer enters or leaves.
fn watch_pointer(showcase: &Showcase) {
    let weak = showcase.as_weak();
    showcase.window().on_winit_window_event(move |_, event| {
        let Some(showcase) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        match event {
            WindowEvent::CursorEntered { .. } => showcase.set_pointer_inside(true),
            WindowEvent::CursorLeft { .. } => {
                showcase.set_pointer_inside(false);
                let weak = weak.clone();
                // Once the event is over: Slint first handles the last move
                // of the pointer, which it holds back.
                Timer::single_shot(Duration::ZERO, move || {
                    if let Some(showcase) = weak.upgrade()
                        && !showcase.get_pointer_inside()
                    {
                        showcase
                            .window()
                            .dispatch_event(slint::platform::WindowEvent::PointerExited);
                    }
                });
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

/// Closes the list of the combo box: Slint keeps it open, and in front, when
/// the panel is no longer displayed. Without an open list, this does nothing.
fn close_list(showcase: &Showcase) {
    let text = SharedString::from(Key::Escape);
    let window = showcase.window();
    window.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
}

/// Displays the notification below the island.
fn notify(showcase: &Showcase, notification: &NotificationWindow) {
    if !notification.window().is_visible() {
        // The island is centered in the window of the panel, whose top edge
        // is the one of the main screen.
        let origin = showcase.window().position();
        let scale = showcase.window().scale_factor();
        let panel_width = showcase.window().size().width as f32;
        let left = (panel_width - notification.get_notification_width() * scale) / 2.;
        let top = NOTIFICATION_TOP * scale;
        notification.window().set_position(PhysicalPosition::new(
            origin.x + left.round() as i32,
            origin.y + top.round() as i32,
        ));
        notification.show().expect("the notification has a window");
    }
    let notification = notification.clone_strong();
    slint::spawn_local(async move {
        // The first time, Windows creates the window after `show`: the opening
        // starts once there is a window to draw it.
        notification
            .window()
            .winit_window()
            .await
            .expect("the window is a winit window");
        notification.invoke_notify();
    })
    .expect("the event loop runs");
}

/// Gives the notification the theme that the user chooses in the showcase:
/// each window has its own `Palette` and its own `Theme`.
fn share_theme(showcase: &Showcase, notification: &NotificationWindow) {
    let notification = notification.clone_strong();
    showcase.on_theme_changed(move |color_scheme, black| {
        notification
            .global::<Palette>()
            .set_color_scheme(color_scheme);
        notification.global::<Theme>().set_black(black);
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The window of the island and of the panel, once it exists.
    let owner = Rc::new(Cell::new(None));
    let notification_owner = owner.clone();
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .with_winit_window_attributes_hook(move |attributes| match notification_owner.get() {
            None => attributes,
            // The window of the notification: Windows keeps an owned window in
            // front of its owner and out of the taskbar. It does not take the
            // focus when it is displayed, and the notification draws its own
            // corners.
            Some(owner) => attributes
                .with_owner_window(owner)
                .with_active(false)
                .with_corner_preference(CornerPreference::DoNotRound),
        })
        .select()?;
    let showcase = Showcase::new()?;
    showcase.on_quit(|| slint::quit_event_loop().expect("the event loop runs"));
    let weak = showcase.as_weak();
    showcase.on_panel_displayed_changed(move || {
        let showcase = weak.unwrap();
        if !showcase.get_panel_displayed() {
            close_list(&showcase);
        }
        showcase
            .window()
            .with_winit_window(|window| set_region(window, &showcase))
            .expect("the window is a winit window");
    });
    let weak = showcase.as_weak();
    slint::spawn_local(async move {
        let showcase = weak.unwrap();
        let window = showcase
            .window()
            .winit_window()
            .await
            .expect("the window is a winit window");
        // The island and the panel draw their own corners.
        window.set_corner_preference(CornerPreference::DoNotRound);
        window.set_skip_taskbar(true);
        prevent_frame_drawing(&window);
        set_region(&window, &showcase);
        watch_pointer(&showcase);
        let screen = window.primary_monitor().expect("Windows has a main screen");
        let screen_height = screen
            .size()
            .to_logical::<f32>(screen.scale_factor())
            .height;
        showcase.set_main_screen_height(screen_height);
        let width = showcase.window().size().width as i32;
        let x = screen.position().x + (screen.size().width as i32 - width) / 2;
        showcase
            .window()
            .set_position(PhysicalPosition::new(x, screen.position().y));

        owner.set(Some(hwnd(&window)));
        let notification = NotificationWindow::new().expect("the notification is created");
        let weak = notification.as_weak();
        notification.on_closed(move || {
            weak.unwrap().hide().expect("the notification has a window");
        });
        share_theme(&showcase, &notification);
        let weak = showcase.as_weak();
        showcase.on_send_notification(move || {
            let (weak, notification) = (weak.clone(), notification.clone_strong());
            Timer::single_shot(NOTIFICATION_DELAY, move || {
                notify(&weak.unwrap(), &notification);
            });
        });
    })?;
    showcase.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
    use slint::{
        LogicalPosition, Model,
        language::ColorScheme,
        platform::{PointerEventButton, WindowEvent},
    };

    #[test]
    fn panel_stays_displayed_while_the_pointer_is_over_the_island_or_the_panel() {
        i_slint_backend_testing::init_no_event_loop();
        let showcase = Showcase::new().unwrap();
        showcase.show().unwrap();
        let dispatch = |event| {
            showcase.window().dispatch_event(event);
            slint::platform::update_timers_and_animations();
        };
        // From the island to the padding of the panel, then over its controls.
        for (x, y) in [
            (470., 16.),
            (470., 40.),
            (30., 60.),
            (470., 80.),
            (60., 120.),
        ] {
            dispatch(WindowEvent::PointerMoved {
                position: LogicalPosition::new(x, y),
            });
            assert!(showcase.get_panel_displayed(), "panel closed at ({x}, {y})");
        }
        dispatch(WindowEvent::PointerExited);
        assert!(!showcase.get_panel_displayed());
    }

    #[test]
    fn button_sends_a_notification() {
        i_slint_backend_testing::init_no_event_loop();
        let showcase = Showcase::new().unwrap();
        showcase.show().unwrap();
        let sent = Rc::new(Cell::new(0));
        let count = sent.clone();
        showcase.on_send_notification(move || count.set(count.get() + 1));
        // The button is displayed while the pointer is over the island.
        showcase.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(470., 16.),
        });
        slint::platform::update_timers_and_animations();
        ElementHandle::find_by_accessible_label(&showcase, "Send a notification")
            .next()
            .unwrap()
            .mock_single_click(PointerEventButton::Left);
        assert_eq!(sent.get(), 1);
    }

    /// The theme that these colors display.
    fn theme(palette: Palette, added: Theme) -> &'static str {
        let color = |value| slint::Color::from_rgb_u8(value, value, value);
        let (light, dark, black) = (color(0xFA), color(0x1C), color(0));
        let background = palette.get_background().color();
        let surface = added.get_surface_color().color();
        if (background, surface) == (light, light) {
            "light"
        } else if (background, surface) == (dark, dark) {
            "dark"
        } else if (background, surface) == (dark, black) {
            "black"
        } else {
            panic!("no theme has the colors {background:?} and {surface:?}");
        }
    }

    #[test]
    fn combo_box_of_the_options_gives_the_theme() {
        let showcase = showcase_on("Options");
        let notification = NotificationWindow::new().unwrap();
        share_theme(&showcase, &notification);
        let assert_theme = |app_mode, expected| {
            set_app_mode(app_mode);
            for (palette, added) in [
                (showcase.global::<Palette>(), showcase.global::<Theme>()),
                (
                    notification.global::<Palette>(),
                    notification.global::<Theme>(),
                ),
            ] {
                assert_eq!(theme(palette, added), expected);
            }
        };
        // Before the first choice, the theme follows the app mode.
        assert_theme(ColorScheme::Dark, "dark");
        assert_theme(ColorScheme::Light, "light");

        // The index of the item, its title, then its theme in the light app
        // mode and in the dark one.
        for (index, title, in_light, in_dark) in [
            (3, "Black", "black", "black"),
            (1, "Light", "light", "light"),
            (2, "Dark", "dark", "dark"),
            (3, "Black", "black", "black"),
            (0, "Auto", "light", "dark"),
        ] {
            let combo_box = combo_box(&showcase);
            combo_box.mock_single_click(PointerEventButton::Left);
            click_at(&showcase, item_center(&showcase, index));
            assert_eq!(combo_box.accessible_value().unwrap(), title);
            assert_theme(ColorScheme::Light, in_light);
            assert_theme(ColorScheme::Dark, in_dark);
        }
    }

    #[test]
    fn switch_reduces_the_island_while_the_panel_is_not_displayed() {
        let showcase = showcase_on("Options");
        let point_at = |y| {
            showcase.window().dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(470., y),
            });
            slint::platform::update_timers_and_animations();
        };
        let leave = || {
            showcase.set_pointer_inside(false);
            showcase.window().dispatch_event(WindowEvent::PointerExited);
            slint::platform::update_timers_and_animations();
        };
        let island = || {
            (
                showcase.get_island_width(),
                showcase.get_island_height(),
                elements(&showcase, "Island::clock-text").len(),
                elements(&showcase, "CounterItem::content").len(),
            )
        };
        let (full, reduced) = (island(), (64., 6., 0, 0));
        assert_eq!((full.1, full.2, full.3), (24., 1, 4));
        let switch = ElementHandle::find_by_accessible_label(&showcase, "Reduced island")
            .next()
            .unwrap();
        assert_eq!(switch.accessible_checked(), Some(false));

        switch.mock_single_click(PointerEventButton::Left);
        slint::platform::update_timers_and_animations();
        assert_eq!(switch.accessible_checked(), Some(true));
        assert!(showcase.get_panel_displayed());
        assert_eq!(island(), full);
        leave();
        assert_eq!(island(), reduced);

        // Below the reduced island, then over it.
        point_at(16.);
        assert!(!showcase.get_panel_displayed());
        point_at(3.);
        assert!(showcase.get_panel_displayed());
        assert_eq!(island(), full);

        switch.mock_single_click(PointerEventButton::Left);
        leave();
        assert_eq!(switch.accessible_checked(), Some(false));
        assert_eq!(island(), full);
    }

    /// Checks the numbers displayed on each side of the clock, from the
    /// nearest counter to the farthest one, and the sizes of the island.
    fn assert_counters(showcase: &Showcase, left: &[&str], right: &[&str]) {
        let icons = elements(showcase, "CounterItem::counter-icon");
        let numbers = elements(showcase, "CounterItem::number-text");
        assert_eq!(icons.len(), left.len() + right.len());
        assert_eq!(numbers.len(), icons.len());
        let [clock_left, _, clock_right, _] = edges(&elements(showcase, "Island::clock-text")[0]);
        assert_close((clock_left + clock_right) / 2., 470.);

        let mut counters: Vec<_> = icons.iter().map(edges).zip(&numbers).collect();
        counters.sort_by(|(a, _), (b, _)| a[0].total_cmp(&b[0]));
        let (left_counters, right_counters) = counters.split_at(left.len());
        let assert_counter = |(icon, number): &([f32; 4], &ElementHandle), text: &str| {
            assert_eq!(number.accessible_label().unwrap(), text);
            let [number_left, number_top, number_right, number_bottom] = edges(number);
            assert_close(icon[2] - icon[0], 16.);
            assert_close(number_left, icon[2] + 4.);
            for (top, bottom) in [(icon[1], icon[3]), (number_top, number_bottom)] {
                assert_close((top + bottom) / 2., 12.);
            }
            (icon[0], number_right)
        };
        let mut left_edge = clock_left;
        for (counter, text) in left_counters.iter().rev().zip(left) {
            let (start, end) = assert_counter(counter, text);
            assert_close(end, left_edge - 12.);
            left_edge = start;
        }
        let mut right_edge = clock_right;
        for (counter, text) in right_counters.iter().zip(right) {
            let (start, end) = assert_counter(counter, text);
            assert_close(start, right_edge + 12.);
            right_edge = end;
        }
        let wider_side = (clock_left - left_edge).max(right_edge - clock_right);
        let width = clock_right - clock_left + 2. * wider_side + 2. * 8.;
        assert_close(showcase.get_island_width(), width.max(64.));
    }

    #[test]
    fn displayed_counters_alternate_between_the_sides_of_the_clock() {
        i_slint_backend_testing::init_no_event_loop();
        let showcase = Showcase::new().unwrap();
        showcase.show().unwrap();
        assert_counters(&showcase, &["12", "7"], &["3", "99+"]);

        let cases: [(&[i32], &[&str], &[&str]); 6] = [
            (&[], &[], &[]),
            (&[0, 0], &[], &[]),
            (&[5], &[], &["5"]),
            (&[0, 99, 0, 0, 100, 1], &["99+"], &["99", "1"]),
            (&[1, 0, 2, 3, 0, 4, 5], &["2", "4"], &["1", "3", "5"]),
            (&[1, 1000, 2, 1000], &["99+", "99+"], &["1", "2"]),
        ];
        for (numbers, left, right) in cases {
            let counters: Vec<_> = numbers
                .iter()
                .map(|&number| Counter {
                    number,
                    ..Default::default()
                })
                .collect();
            showcase.set_counters(slint::ModelRc::new(slint::VecModel::from(counters)));
            assert_counters(&showcase, left, right);
        }

        // A counter whose number becomes 0 leaves its place to the next ones.
        let counters = showcase.get_counters();
        let mut first = counters.row_data(0).unwrap();
        first.number = 0;
        counters.set_row_data(0, first);
        assert_counters(&showcase, &["2"], &["99+", "99+"]);
    }

    /// The names of the tabs, in their order.
    const TABS: [&str; 7] = [
        "Options", "Home", "Controls", "Email", "Calendar", "Kanban", "Empty",
    ];

    /// The tabs, in their order.
    fn tabs(showcase: &Showcase) -> Vec<ElementHandle> {
        let mut tabs = ElementQuery::from_root(showcase)
            .match_accessible_role(AccessibleRole::Tab)
            .find_all();
        tabs.sort_by_key(|tab| tab.accessible_item_index().unwrap());
        tabs
    }

    fn click_tab(showcase: &Showcase, name: &str) {
        let index = TABS.iter().position(|tab| *tab == name).unwrap();
        tabs(showcase)[index].mock_single_click(PointerEventButton::Left);
    }

    /// The showcase, on a main screen 1080 epx high, the tab of this name
    /// selected.
    fn showcase_on(tab: &str) -> Showcase {
        i_slint_backend_testing::init_no_event_loop();
        let showcase = Showcase::new().unwrap();
        showcase.set_main_screen_height(1080.);
        showcase.show().unwrap();
        showcase.set_pointer_inside(true);
        showcase.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(470., 16.),
        });
        slint::platform::update_timers_and_animations();
        click_tab(&showcase, tab);
        showcase
    }

    fn elements(showcase: &Showcase, id: &str) -> Vec<ElementHandle> {
        ElementHandle::find_by_element_id(showcase, id).collect()
    }

    #[test]
    fn click_anywhere_on_an_email_item_opens_its_url() {
        let showcase = showcase_on("Email");
        let opened = Rc::new(RefCell::new(Vec::new()));
        let urls = opened.clone();
        showcase.on_open_url(move |url| urls.borrow_mut().push(url.to_string()));
        for id in ["EmailItem::area", "EmailItem::bar"] {
            for element in elements(&showcase, id) {
                element.mock_single_click(PointerEventButton::Left);
            }
            let expected: Vec<_> = (1..=5)
                .map(|n| format!("https://example.com/{n}"))
                .collect();
            assert_eq!(opened.take(), expected, "clicks on {id}");
        }
    }

    #[test]
    fn email_items_have_the_sizes_of_the_design_system() {
        let showcase = showcase_on("Email");
        let areas = elements(&showcase, "EmailItem::area");
        let [subjects, dates, senders, mailboxes] = ["subject", "date", "sender", "mailbox"]
            .map(|name| elements(&showcase, &format!("EmailItem::{name}-text")));
        assert_eq!(areas.len(), 5);
        let column_width = (908. - 8.) / 2.;
        for (i, area) in areas.iter().enumerate() {
            let (left, top) = (area.absolute_position().x, area.absolute_position().y);
            let right = left + area.size().width;
            let bounds = |text: &ElementHandle| {
                let x = text.absolute_position().x;
                (x, x + text.size().width)
            };
            assert_eq!((area.size().width, area.size().height), (column_width, 56.));
            // From left to right, then from top to bottom.
            let (row, column) = (i / 2, i % 2);
            assert_eq!(left, 16. + (column_width + 8.) * column as f32);
            assert_eq!(top, areas[0].absolute_position().y + 64. * row as f32);
            for (start, end) in [(&subjects[i], &dates[i]), (&senders[i], &mailboxes[i])] {
                assert_eq!(bounds(start).0, left + 12.);
                assert!((bounds(end).0 - bounds(start).1 - 8.).abs() < 0.01);
                assert!((bounds(end).1 - (right - 8.)).abs() < 0.01);
            }
            assert!((senders[i].size().width - mailboxes[i].size().width).abs() < 0.01);
        }
    }

    /// The app mode of the personalization settings of Windows, as Slint
    /// receives it.
    fn set_app_mode(app_mode: ColorScheme) {
        i_slint_core::with_existing_context(|context| context.set_color_scheme(app_mode))
            .expect("the testing backend is started");
        slint::platform::update_timers_and_animations();
    }

    #[test]
    fn item_colors_follow_the_app_mode_while_no_theme_is_chosen() {
        let showcase = showcase_on("Email");
        showcase
            .global::<Palette>()
            .set_color_scheme(ColorScheme::Unknown);
        for (app_mode, dark) in [(ColorScheme::Dark, true), (ColorScheme::Light, false)] {
            set_app_mode(app_mode);
            assert_eq!(showcase.global::<Theme>().get_dark(), dark);
        }
    }

    #[test]
    fn click_anywhere_on_an_event_item_opens_its_url() {
        let showcase = showcase_on("Calendar");
        let opened = Rc::new(RefCell::new(Vec::new()));
        let urls = opened.clone();
        showcase.on_open_url(move |url| urls.borrow_mut().push(url.to_string()));
        for id in ["EventItem::area", "EventItem::bar"] {
            for element in elements(&showcase, id) {
                element.mock_single_click(PointerEventButton::Left);
            }
            let expected: Vec<_> = (6..=10)
                .map(|n| format!("https://example.com/{n}"))
                .collect();
            assert_eq!(opened.take(), expected, "clicks on {id}");
        }
    }

    #[test]
    fn event_items_have_the_sizes_of_the_design_system() {
        let showcase = showcase_on("Calendar");
        let areas = elements(&showcase, "EventItem::area");
        let [titles, times_left, calendars] = ["title", "time-left", "calendar"]
            .map(|name| elements(&showcase, &format!("EventItem::{name}-text")));
        assert_eq!(areas.len(), 5);
        for (i, area) in areas.iter().enumerate() {
            let (left, top) = (area.absolute_position().x, area.absolute_position().y);
            let right = left + area.size().width;
            let bounds = |text: &ElementHandle| {
                let x = text.absolute_position().x;
                (x, x + text.size().width)
            };
            assert_eq!((area.size().width, area.size().height), (908., 56.));
            assert_eq!(top, areas[0].absolute_position().y + 64. * i as f32);
            assert_eq!(bounds(&titles[i]).0, left + 12.);
            assert!((bounds(&times_left[i]).0 - bounds(&titles[i]).1 - 8.).abs() < 0.01);
            assert!((bounds(&times_left[i]).1 - (right - 8.)).abs() < 0.01);
            assert_eq!(bounds(&calendars[i]).0, left + 12.);
            assert!((bounds(&calendars[i]).1 - (right - 8.)).abs() < 0.01);
        }
    }

    /// The left, top, right and bottom edges of the element.
    fn edges(element: &ElementHandle) -> [f32; 4] {
        let (position, size) = (element.absolute_position(), element.size());
        [
            position.x,
            position.y,
            position.x + size.width,
            position.y + size.height,
        ]
    }

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.01,
            "{actual} instead of {expected}"
        );
    }

    #[test]
    fn controls_is_selected_at_start_among_the_seven_tabs() {
        i_slint_backend_testing::init_no_event_loop();
        let showcase = Showcase::new().unwrap();
        showcase.show().unwrap();
        showcase.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(470., 16.),
        });
        slint::platform::update_timers_and_animations();
        let tabs = tabs(&showcase);
        assert_eq!(tabs.len(), TABS.len());
        for (tab, name) in tabs.iter().zip(TABS) {
            // `Options` has no title.
            let title = if name == "Options" { "" } else { name };
            assert_eq!(tab.accessible_label().unwrap(), title);
            assert_eq!(
                tab.accessible_item_selected(),
                Some(name == "Controls"),
                "{name}"
            );
        }
        assert_eq!(elements(&showcase, "Showcase::inputs").len(), 1);
    }

    #[test]
    fn tabs_have_the_sizes_of_the_design_system() {
        let showcase = showcase_on("Email");
        let mut icons = elements(&showcase, "TabItem::tab-icon").into_iter();
        let mut titles = elements(&showcase, "TabItem::title-text").into_iter();
        // The left edge of the panel, inside its padding.
        let mut next_left = 16.;
        for (tab, name) in tabs(&showcase).iter().zip(TABS) {
            let [left, top, right, bottom] = edges(tab);
            assert_close(left, next_left);
            assert_close(top, 24. + 12.);
            assert_close(bottom - top, 32.);
            let mut content_right = left + 12.;
            let has_icon = !["Controls", "Empty"].contains(&name);
            if has_icon {
                let [icon_left, icon_top, icon_right, icon_bottom] = edges(&icons.next().unwrap());
                assert_close(icon_left, content_right);
                assert_close(icon_right - icon_left, 16.);
                assert_close(icon_top, top + 8.);
                assert_close(icon_bottom, bottom - 8.);
                content_right = icon_right;
            }
            if name != "Options" {
                let [title_left, title_top, title_right, title_bottom] =
                    edges(&titles.next().unwrap());
                assert_close(title_left, content_right + if has_icon { 8. } else { 0. });
                assert_close(title_top - top, bottom - title_bottom);
                content_right = title_right;
            }
            assert_close(right, content_right + 12.);
            next_left = right + 4.;
        }
        assert!(icons.next().is_none() && titles.next().is_none());

        let [left, top, right, _] = edges(&elements(&showcase, "TabWidget::content")[0]);
        assert_close(left, 16.);
        assert_close(top, 24. + 12. + 32. + 12.);
        assert_close(right, 940. - 16.);
        assert_close(edges(&elements(&showcase, "EmailItem::area")[0])[1], top);
    }

    #[test]
    fn click_anywhere_on_a_tab_selects_it_alone() {
        let showcase = showcase_on("Controls");
        let selected = || -> Vec<bool> {
            tabs(&showcase)
                .iter()
                .map(|tab| tab.accessible_item_selected().unwrap())
                .collect()
        };
        // Near the left edge, then near the right one.
        for right_side in [false, true] {
            for (i, tab) in tabs(&showcase).iter().enumerate() {
                let [left, top, right, _] = edges(tab);
                let x = if right_side { right - 2. } else { left + 2. };
                let position = LogicalPosition::new(x, top + 16.);
                let button = PointerEventButton::Left;
                for event in [
                    WindowEvent::PointerMoved { position },
                    WindowEvent::PointerPressed { position, button },
                    WindowEvent::PointerReleased { position, button },
                ] {
                    showcase.window().dispatch_event(event);
                }
                let expected: Vec<_> = (0..TABS.len()).map(|index| index == i).collect();
                assert_eq!(selected(), expected);
            }
        }
    }

    #[test]
    fn tab_widget_has_the_height_of_its_highest_content_whichever_tab_is_selected() {
        let showcase = showcase_on("Kanban");
        // The two kanbans are the highest content.
        let [_, _, _, kanbans_bottom] = edges(&elements(&showcase, "Kanban::layout")[1]);
        for name in TABS {
            click_tab(&showcase, name);
            let [_, _, _, bottom] = edges(&elements(&showcase, "TabWidget::content")[0]);
            assert_close(bottom, kanbans_bottom);
            let [_, _, _, panel_bottom] = edges(&elements(&showcase, "Panel::area")[0]);
            assert_close(panel_bottom, bottom + 16.);
        }
    }

    /// Checks that the tab shows these group boxes, from the left column to
    /// the right one, each with its title and the types and the texts of its
    /// controls, from top to bottom.
    fn assert_group_boxes(tab: &str, expected: &[(&str, &[(&str, &str)])]) {
        let showcase = showcase_on(tab);
        let mut group_boxes: Vec<_> =
            ElementHandle::find_by_element_type_name(&showcase, "GroupBox").collect();
        group_boxes.sort_by(|a, b| edges(a)[0].total_cmp(&edges(b)[0]));
        assert_eq!(group_boxes.len(), expected.len());
        let controls: Vec<_> = ["Button", "CheckBox", "ComboBox", "LineEdit", "Switch"]
            .iter()
            .flat_map(|name| {
                ElementHandle::find_by_element_type_name(&showcase, name)
                    .map(move |control| (*name, control))
            })
            .collect();
        assert_eq!(
            controls.len(),
            expected.iter().map(|(_, names)| names.len()).sum::<usize>()
        );
        let column_width = (908. - 16.) / 2.;
        let [_, first_top, _, _] = edges(&group_boxes[0]);
        let mut spaces_below = Vec::new();
        for (i, (group_box, (title, names))) in group_boxes.iter().zip(expected).enumerate() {
            assert_eq!(group_box.accessible_label().unwrap(), *title);
            let [left, top, right, bottom] = edges(group_box);
            assert_close(left, 16. + i as f32 * (column_width + 16.));
            assert_close(right, left + column_width);
            assert_close(top, first_top);

            let mut column: Vec<_> = controls
                .iter()
                .filter(|(_, control)| (edges(control)[0] - left).abs() < 0.01)
                .collect();
            column.sort_by(|(_, a), (_, b)| edges(a)[1].total_cmp(&edges(b)[1]));
            let found: Vec<_> = column
                .iter()
                .map(|(name, control)| (*name, control.accessible_label().unwrap_or_default()))
                .collect();
            let names: Vec<_> = names
                .iter()
                .map(|&(name, text)| (name, text.into()))
                .collect();
            assert_eq!(found, names);
            for (_, control) in &column {
                assert_eq!(control.accessible_enabled(), Some(true));
            }
            for pair in column.windows(2) {
                assert_close(edges(&pair[1].1)[1], edges(&pair[0].1)[3] + 12.);
            }
            spaces_below.push(bottom - edges(&column.last().unwrap().1)[3]);
        }
        // Each group box has the height of its own controls.
        for space in &spaces_below {
            assert_close(*space, spaces_below[0]);
        }
    }

    #[test]
    fn options_shows_its_group_box_in_the_left_column() {
        assert_group_boxes(
            "Options",
            &[(
                "Showcase",
                &[("ComboBox", ""), ("Switch", "Reduced island")],
            )],
        );
    }

    #[test]
    fn controls_shows_its_group_boxes_in_two_columns() {
        assert_group_boxes(
            "Controls",
            &[
                (
                    "Inputs",
                    &[
                        ("CheckBox", "Label"),
                        ("Switch", "Label"),
                        ("LineEdit", ""),
                        ("ComboBox", ""),
                    ],
                ),
                (
                    "Buttons",
                    &[
                        ("Button", "Label"),
                        ("Button", ""),
                        ("Button", "Send a notification"),
                    ],
                ),
            ],
        );
    }

    /// The combo box of the selected tab.
    fn combo_box(showcase: &Showcase) -> ElementHandle {
        ElementHandle::find_by_element_type_name(showcase, "ComboBox")
            .next()
            .unwrap()
    }

    /// The items of the open list of the combo box.
    fn list_items(showcase: &Showcase) -> Vec<ElementHandle> {
        ElementHandle::find_by_element_type_name(showcase, "ListItem").collect()
    }

    /// The center of the item of the open list, in the window. The list is
    /// 4 epx above the combo box, moved up when it is lower than the panel
    /// allows; its items, 40 epx high, are inside its padding of 4 epx.
    fn item_center(showcase: &Showcase, index: usize) -> LogicalPosition {
        let [left, top, right, _] = edges(&combo_box(showcase));
        let [_, _, _, panel_bottom] = edges(&elements(showcase, "Panel::area")[0]);
        let list_height = list_items(showcase).len() as f32 * 40. + 8.;
        let list_top = (top - 4.).min(panel_bottom - list_height);
        LogicalPosition::new(
            (left + right) / 2.,
            list_top + 4. + 40. * index as f32 + 20.,
        )
    }

    fn click_at(showcase: &Showcase, position: LogicalPosition) {
        let button = PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            showcase.window().dispatch_event(event);
        }
    }

    fn labels(elements: &[ElementHandle]) -> Vec<String> {
        elements
            .iter()
            .map(|element| element.accessible_label().unwrap().into())
            .collect()
    }

    /// Checks the items of the combo box of the tab, and that the first one is
    /// selected at start.
    fn assert_combo_box(tab: &str, items: &[&str]) {
        let showcase = showcase_on(tab);
        let combo_box = combo_box(&showcase);
        assert_eq!(combo_box.accessible_value().unwrap(), items[0]);
        combo_box.mock_single_click(PointerEventButton::Left);
        assert_eq!(labels(&list_items(&showcase)), items);
    }

    #[test]
    fn combo_box_of_the_options_has_the_themes_as_items() {
        assert_combo_box("Options", &["Auto", "Light", "Dark", "Black"]);
    }

    #[test]
    fn combo_box_of_the_controls_has_three_items() {
        assert_combo_box("Controls", &["Item 1", "Item 2", "Item 3"]);
    }

    #[test]
    fn panel_stays_displayed_with_the_list_until_the_pointer_leaves_it() {
        let showcase = showcase_on("Controls");
        let weak = showcase.as_weak();
        showcase.on_panel_displayed_changed(move || {
            let showcase = weak.unwrap();
            if !showcase.get_panel_displayed() {
                close_list(&showcase);
            }
        });
        combo_box(&showcase).mock_single_click(PointerEventButton::Left);
        // Over an item of the list, then over the panel, outside the list.
        for position in [item_center(&showcase, 1), LogicalPosition::new(900., 60.)] {
            showcase
                .window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            slint::platform::update_timers_and_animations();
            assert!(
                showcase.get_panel_displayed(),
                "panel closed at {position:?}"
            );
            assert_eq!(list_items(&showcase).len(), 3);
        }

        showcase.window().dispatch_event(WindowEvent::PointerExited);
        showcase.set_pointer_inside(false);
        slint::platform::update_timers_and_animations();
        assert!(!showcase.get_panel_displayed());
        showcase.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(470., 16.),
        });
        slint::platform::update_timers_and_animations();
        assert!(showcase.get_panel_displayed());
        assert!(list_items(&showcase).is_empty());
    }

    #[test]
    fn click_on_a_ticket_opens_its_url() {
        let showcase = showcase_on("Kanban");
        // Every ticket is in sight: none has to be scrolled to.
        showcase.set_main_screen_height(3000.);
        let opened = Rc::new(RefCell::new(Vec::new()));
        let urls = opened.clone();
        showcase.on_open_url(move |url| urls.borrow_mut().push(url.to_string()));
        for area in elements(&showcase, "TicketItem::area") {
            area.mock_single_click(PointerEventButton::Left);
        }
        let expected: Vec<_> = (11..=22)
            .map(|n| format!("https://example.com/{n}"))
            .collect();
        assert_eq!(opened.take(), expected);
    }

    #[test]
    fn kanbans_have_the_sizes_of_the_design_system() {
        let showcase = showcase_on("Kanban");
        let kanbans = elements(&showcase, "Kanban::layout");
        let kanban_titles = elements(&showcase, "Kanban::title-text");
        let titles = elements(&showcase, "ColumnItem::title-text");
        let counts = elements(&showcase, "ColumnItem::count-text");
        let empty_texts = elements(&showcase, "ColumnItem::empty-text");
        let scroll_views = elements(&showcase, "ColumnItem::scroll-view");
        let tickets = elements(&showcase, "TicketItem::area");
        assert_eq!(kanbans.len(), 2);
        assert_eq!((titles.len(), counts.len()), (6, 6));
        assert_eq!((empty_texts.len(), scroll_views.len()), (2, 4));
        // The first column shows five of its eight tickets.
        assert_eq!(tickets.len(), 9);

        // A third of the main screen, then the height of the content.
        let [left, top, right, bottom] = edges(&kanbans[0]);
        assert_close(right - left, 908.);
        assert_close(bottom - top, 360.);
        let [_, second_top, _, second_bottom] = edges(&kanbans[1]);
        assert_close(second_top, bottom + 16.);
        assert_close(second_bottom - second_top, 28. + 28. + 56.);

        let column_width = (908. - 2. * 16.) / 3.;
        for (i, title) in titles.iter().enumerate() {
            let [title_left, title_top, title_right, _] = edges(title);
            let column_left = left + (i % 3) as f32 * (column_width + 16.);
            assert_close(title_left, column_left);
            assert_close(title_top, edges(&kanban_titles[i / 3])[3] + 8.);
            let [count_left, _, count_right, _] = edges(&counts[i]);
            assert_close(count_left, title_right + 8.);
            assert!(count_right <= column_left + column_width + 0.01);
        }
        // The long title leaves its place to the count.
        assert_close(edges(&counts[3])[2], left + column_width);

        for (empty_text, column) in empty_texts.iter().zip([2, 4]) {
            let [title_left, _, _, title_bottom] = edges(&titles[column]);
            assert_close(edges(empty_text)[0], title_left);
            assert_close(edges(empty_text)[1], title_bottom + 8.);
        }
        assert_close(edges(&scroll_views[0])[3], bottom);

        let numbers = elements(&showcase, "TicketItem::number-text");
        let boards = elements(&showcase, "TicketItem::board-text");
        let columns = [(0, 0..5), (1, 5..7), (3, 7..8), (5, 8..9)];
        for (column, range) in columns {
            let [column_left, _, _, title_bottom] = edges(&titles[column]);
            for (row, i) in range.enumerate() {
                let [ticket_left, ticket_top, ticket_right, ticket_bottom] = edges(&tickets[i]);
                assert_close(ticket_left, column_left);
                assert_close(ticket_right, column_left + column_width - 14.);
                assert_close(ticket_top, title_bottom + 8. + 64. * row as f32);
                assert_close(ticket_bottom - ticket_top, 56.);
                assert_close(edges(&numbers[i])[0], ticket_left + 8.);
                assert_close(edges(&boards[i])[0], edges(&numbers[i])[2] + 8.);
                assert_close(edges(&boards[i])[2], ticket_right - 8.);
            }
        }
    }

    #[test]
    fn tickets_scroll_in_their_column() {
        let showcase = showcase_on("Kanban");
        let tops = |id: &str| -> Vec<f32> {
            elements(&showcase, id)
                .iter()
                .map(|element| element.absolute_position().y)
                .collect()
        };
        let titles = tops("ColumnItem::title-text");
        let tickets = tops("TicketItem::area");
        let scroll_view = &elements(&showcase, "ColumnItem::scroll-view")[0];
        let [left, top, _, bottom] = edges(scroll_view);
        showcase
            .window()
            .dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(left + 20., top + 20.),
                delta_x: 0.,
                delta_y: -1000.,
            });
        mock_elapsed_time(Duration::from_secs(1));
        let scrolled = tops("TicketItem::area");
        // The first column shows its five last tickets, the last one at the
        // bottom of its place.
        assert_eq!(scrolled.len(), tickets.len());
        for (row, ticket) in scrolled[..5].iter().enumerate() {
            assert_close(*ticket, bottom - 56. - 64. * (4 - row) as f32);
        }
        assert_eq!(scrolled[5..], tickets[5..]);
        assert_eq!(tops("ColumnItem::title-text"), titles);
    }

    #[test]
    fn home_blocks_have_the_sizes_of_the_design_system() {
        let showcase = showcase_on("Home");
        let [content_left, top, _, _] = edges(&elements(&showcase, "TabWidget::content")[0]);
        let block_width = (908. - 2. * 16.) / 3.;
        let block_left = |block: usize| content_left + block as f32 * (block_width + 16.);

        let icons = elements(&showcase, "HomeBlock::block-icon");
        let titles = elements(&showcase, "HomeBlock::title-text");
        assert_eq!(icons.len(), 3);
        assert_eq!(labels(&titles), ["Email", "Calendar", "Kanban"]);
        for (block, (icon, title)) in icons.iter().zip(&titles).enumerate() {
            let left = block_left(block);
            for (actual, expected) in [
                (edges(icon), [left, top + 2., left + 16., top + 18.]),
                (
                    edges(title),
                    [left + 24., top, left + block_width, top + 20.],
                ),
            ] {
                for (actual, expected) in actual.into_iter().zip(expected) {
                    assert_close(actual, expected);
                }
            }
        }

        let empty_texts = elements(&showcase, "HomeBlock::empty-text");
        assert_eq!(labels(&empty_texts), ["No event"]);
        let [left, empty_top, right, _] = edges(&empty_texts[0]);
        assert_close(left, block_left(1));
        assert_close(empty_top, top + 28.);
        assert_close(right, block_left(1) + block_width);

        for (block, id, count) in [(0, "EmailItem::area", 3), (2, "TicketItem::area", 2)] {
            let items = elements(&showcase, id);
            assert_eq!(items.len(), count);
            for (row, item) in items.iter().enumerate() {
                let [left, item_top, right, bottom] = edges(item);
                assert_close(left, block_left(block));
                assert_close(right, block_left(block) + block_width);
                assert_close(item_top, top + 28. + 64. * row as f32);
                assert_close(bottom, item_top + 56.);
            }
        }
        assert_eq!(
            labels(&elements(&showcase, "TicketItem::number-text")),
            ["#109", "#110"]
        );
    }

    #[test]
    fn only_a_click_on_an_item_of_a_home_block_opens_a_url() {
        let showcase = showcase_on("Home");
        let opened = Rc::new(RefCell::new(Vec::new()));
        let urls = opened.clone();
        showcase.on_open_url(move |url| urls.borrow_mut().push(url.to_string()));
        for id in ["block-icon", "title-text", "empty-text"] {
            for element in elements(&showcase, &format!("HomeBlock::{id}")) {
                element.mock_single_click(PointerEventButton::Left);
            }
        }
        assert!(opened.borrow().is_empty());
        for id in ["EmailItem::area", "TicketItem::area"] {
            for element in elements(&showcase, id) {
                element.mock_single_click(PointerEventButton::Left);
            }
        }
        let expected = [1, 2, 3, 19, 20].map(|n| format!("https://example.com/{n}"));
        assert_eq!(opened.take(), expected);
    }

    /// The notification, with the count of its actions and of its ends.
    struct Bench {
        window: NotificationWindow,
        actions: Rc<Cell<u32>>,
        closed: Rc<Cell<u32>>,
    }

    impl Bench {
        fn new() -> Self {
            i_slint_backend_testing::init_no_event_loop();
            let window = NotificationWindow::new().unwrap();
            window.show().unwrap();
            let actions = Rc::new(Cell::new(0));
            let closed = Rc::new(Cell::new(0));
            let count = actions.clone();
            window.on_action_run(move || count.set(count.get() + 1));
            let count = closed.clone();
            window.on_closed(move || count.set(count.get() + 1));
            Self {
                window,
                actions,
                closed,
            }
        }

        fn notify(&self) {
            self.window.invoke_notify();
            wait(0);
        }

        fn element(&self, id: &str) -> ElementHandle {
            ElementHandle::find_by_element_id(&self.window, id)
                .next()
                .unwrap()
        }

        fn opacity(&self) -> f32 {
            self.element("Notification::area").computed_opacity()
        }

        fn click(&self, id: &str) {
            self.element(id).mock_single_click(PointerEventButton::Left);
        }
    }

    fn wait(milliseconds: u64) {
        mock_elapsed_time(Duration::from_millis(milliseconds));
    }

    #[test]
    fn notification_opens_then_closes_after_5_seconds() {
        let bench = Bench::new();
        bench.notify();
        assert_eq!(bench.opacity(), 0.);
        wait(75);
        assert!(bench.opacity() > 0. && bench.opacity() < 1.);
        wait(75);
        assert_eq!(bench.opacity(), 1.);
        wait(4849);
        assert_eq!(bench.opacity(), 1.);
        wait(1);
        wait(75);
        assert!(bench.opacity() > 0. && bench.opacity() < 1.);
        assert_eq!(bench.closed.get(), 0);
        wait(75);
        assert_eq!(bench.opacity(), 0.);
        assert_eq!(bench.closed.get(), 1);
        wait(10_000);
        assert_eq!((bench.actions.get(), bench.closed.get()), (0, 1));
    }

    #[test]
    fn close_button_closes_without_the_action() {
        let bench = Bench::new();
        bench.notify();
        wait(1000);
        bench.click("Notification::close-button");
        wait(150);
        assert_eq!((bench.actions.get(), bench.closed.get()), (0, 1));
    }

    #[test]
    fn click_runs_the_action_once_and_closes() {
        let bench = Bench::new();
        bench.notify();
        wait(1000);
        bench.click("Notification::area");
        assert_eq!(bench.actions.get(), 1);
        // During the closing, the clicks do nothing.
        bench.click("Notification::area");
        bench.click("Notification::close-button");
        assert_eq!((bench.actions.get(), bench.closed.get()), (1, 0));
        wait(50);
        assert_eq!((bench.actions.get(), bench.closed.get()), (1, 1));
    }

    #[test]
    fn new_notification_replaces_the_displayed_one() {
        let bench = Bench::new();
        bench.notify();
        wait(4000);
        bench.notify();
        assert_eq!(bench.opacity(), 1.);
        wait(4999);
        assert_eq!(bench.opacity(), 1.);
        // During the closing.
        wait(1);
        wait(75);
        assert!(bench.opacity() < 1.);
        bench.notify();
        assert_eq!(bench.opacity(), 1.);
        wait(4999);
        assert_eq!((bench.opacity(), bench.closed.get()), (1., 0));
        wait(1);
        wait(150);
        assert_eq!(bench.closed.get(), 1);
    }
}
