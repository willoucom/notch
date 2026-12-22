//! The showcase described in `README.md`: the island and the panel of the
//! design system, working as in the application, in a transparent window
//! without frame at the top of the main screen, and the notification, in a
//! second one below the island. Both are out of the taskbar.

use std::{cell::Cell, rc::Rc, time::Duration};

use slint::{
    PhysicalPosition, Timer,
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

/// The distance between the island and the notification, in epx.
const NOTIFICATION_GAP: f32 = 8.;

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
fn set_region(window: &Window, showcase: &Showcase, panel_displayed: bool) {
    let region = (!panel_displayed).then(|| {
        let island = showcase.global::<IslandSize>();
        let scale = window.scale_factor() as f32;
        let physical = |length: f32| (length * scale).round() as i32;
        let width = showcase.window().size().to_logical(scale).width;
        let left = (width - island.get_width()) / 2.;
        unsafe {
            CreateRectRgn(
                physical(left),
                0,
                physical(left + island.get_width()),
                physical(island.get_height()),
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
/// release of the right button that opened it.
fn watch_pointer_exit(showcase: &Showcase) {
    let weak = showcase.as_weak();
    let pointer_inside = Rc::new(Cell::new(false));
    showcase.window().on_winit_window_event(move |_, event| {
        match event {
            WindowEvent::CursorEntered { .. } => pointer_inside.set(true),
            WindowEvent::CursorLeft { .. } => {
                pointer_inside.set(false);
                let (weak, pointer_inside) = (weak.clone(), pointer_inside.clone());
                // Once the event is over: Slint first handles the last move
                // of the pointer, which it holds back.
                Timer::single_shot(Duration::ZERO, move || {
                    if let Some(showcase) = weak.upgrade()
                        && !pointer_inside.get()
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

/// Displays the notification below the island.
fn notify(showcase: &Showcase, notification: &NotificationWindow) {
    if !notification.window().is_visible() {
        // The notification and the panel have the same width: centered on the
        // island, they have the same left edge.
        let origin = showcase.window().position();
        let island = showcase.global::<IslandSize>();
        let top = (island.get_height() + NOTIFICATION_GAP) * showcase.window().scale_factor();
        notification.window().set_position(PhysicalPosition::new(
            origin.x,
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
    showcase.on_panel_displayed_changed(move |displayed| {
        let showcase = weak.unwrap();
        showcase
            .window()
            .with_winit_window(|window| set_region(window, &showcase, displayed))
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
        window.set_skip_taskbar(true);
        prevent_frame_drawing(&window);
        set_region(&window, &showcase, false);
        watch_pointer_exit(&showcase);
        let screen = window
            .primary_monitor()
            .expect("Windows has a main screen");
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
    use i_slint_backend_testing::{ElementHandle, mock_elapsed_time};
    use slint::{
        LogicalPosition,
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
        for (x, y) in [(200., 16.), (200., 40.), (30., 60.), (200., 80.), (60., 120.)] {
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
            position: LogicalPosition::new(200., 16.),
        });
        slint::platform::update_timers_and_animations();
        ElementHandle::find_by_accessible_label(&showcase, "Send a notification")
            .next()
            .unwrap()
            .mock_single_click(PointerEventButton::Left);
        assert_eq!(sent.get(), 1);
    }

    /// The showcase, the tab of this title selected.
    fn showcase_on(tab: &str) -> Showcase {
        i_slint_backend_testing::init_no_event_loop();
        let showcase = Showcase::new().unwrap();
        showcase.show().unwrap();
        showcase.window().dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(200., 16.),
        });
        slint::platform::update_timers_and_animations();
        ElementHandle::find_by_accessible_label(&showcase, tab)
            .next()
            .unwrap()
            .mock_single_click(PointerEventButton::Left);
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
        for (i, area) in areas.iter().enumerate() {
            let (left, top) = (area.absolute_position().x, area.absolute_position().y);
            let right = left + area.size().width;
            let bounds = |text: &ElementHandle| {
                let x = text.absolute_position().x;
                (x, x + text.size().width)
            };
            assert_eq!((area.size().width, area.size().height), (368., 56.));
            assert_eq!(top, areas[0].absolute_position().y + 64. * i as f32);
            for (start, end) in [(&subjects[i], &dates[i]), (&senders[i], &mailboxes[i])] {
                assert_eq!(bounds(start).0, left + 12.);
                assert!((bounds(end).0 - bounds(start).1 - 8.).abs() < 0.01);
                assert!((bounds(end).1 - (right - 8.)).abs() < 0.01);
            }
            assert!((senders[i].size().width - mailboxes[i].size().width).abs() < 0.01);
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
            assert_eq!((area.size().width, area.size().height), (368., 56.));
            assert_eq!(top, areas[0].absolute_position().y + 64. * i as f32);
            assert_eq!(bounds(&titles[i]).0, left + 12.);
            assert!((bounds(&times_left[i]).0 - bounds(&titles[i]).1 - 8.).abs() < 0.01);
            assert!((bounds(&times_left[i]).1 - (right - 8.)).abs() < 0.01);
            assert_eq!(bounds(&calendars[i]).0, left + 12.);
            assert!((bounds(&calendars[i]).1 - (right - 8.)).abs() < 0.01);
        }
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
