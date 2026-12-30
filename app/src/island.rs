use std::{rc::Rc, time::Duration};

use slint::{
    ComponentHandle, PlatformError, SharedString, Timer,
    platform::{Key, WindowEvent},
};

use crate::{
    IslandWindow, Screen, System,
    calendar::{self, CalendarDomain},
    code_review::{self, CodeReviewDomain},
    email::{self, EmailDomain},
    format, log,
    notifier::Notifier,
    options,
    update::{self, Releases},
};

/// Starts the application: displays the island, or returns `None` when
/// another instance of the same version runs.
pub fn start(
    system: Rc<dyn System>,
    email_sources: Vec<Rc<dyn email::DataSource>>,
    calendar_sources: Vec<Rc<dyn calendar::DataSource>>,
    github: Rc<dyn code_review::GitHubSource>,
    gitlab: Rc<dyn code_review::GitLabSource>,
    releases: Rc<dyn Releases>,
) -> Result<Option<IslandWindow>, PlatformError> {
    log::watch_panics(&*system);
    if !system.take_single_instance() {
        return Ok(None);
    }
    log::add(
        &*system,
        &format!("Start {}", releases.application_version()),
    );
    let island = IslandWindow::new()?;
    let notification = system.create_notification(&island)?;
    let options = options::start(&island, &notification, system.clone());
    let weak_notification = notification.as_weak();
    let notifier = Notifier::new(&island, notification, system.clone());
    let email = email::start(&island, notifier.clone(), system.clone(), email_sources);
    let calendar = calendar::start(&island, options, notifier, system.clone(), calendar_sources);
    let code_review = code_review::start(&island, system.clone(), github, gitlab);
    watch_checks(&email, &calendar, &code_review, &*system);
    update_time(&island, email, calendar, system.clone());

    let weak = island.as_weak();
    let stopping = system.clone();
    island.on_quit(move || {
        log::add(&*stopping, "Stop");
        let (weak, stopping) = (weak.clone(), stopping.clone());
        // Once the event of the context menu is over: Slint panics when a
        // window is hidden while its context menu calls back.
        Timer::single_shot(Duration::ZERO, move || {
            weak.unwrap().hide().expect("the island can be hidden");
            stopping.stop();
        });
    });

    let weak = island.as_weak();
    let displaying = system.clone();
    island.on_panel_displayed_changed(move |displayed| {
        let island = weak.unwrap();
        if !displayed {
            close_list(&island);
            update::close_panel(&island);
        }
        displaying.set_region(&island, displayed);
    });

    let weak = island.as_weak();
    let resizing = system.clone();
    island.on_island_size_changed(move || {
        let island = weak.unwrap();
        resizing.set_region(&island, island.get_panel_displayed());
    });

    let weak = island.as_weak();
    let watching = system.clone();
    system.watch_foreground(Box::new(move || {
        if let Some(island) = weak.upgrade() {
            watching.bring_to_front(&island);
        }
        if let Some(notification) = weak_notification.upgrade()
            && notification.window().is_visible()
        {
            watching.bring_notification_to_front(&notification);
        }
    }));

    let weak = island.as_weak();
    let watching = system.clone();
    system.watch_full_screen(Box::new(move || {
        if let Some(island) = weak.upgrade() {
            update_full_screen(&island, &*watching);
        }
    }));
    update_full_screen(&island, &*system);

    let ending = system.clone();
    system.watch_session_end(
        &island,
        Box::new(move || log::add(&*ending, "Windows session end")),
    );

    island.show()?;
    system.place(&island);
    update::start(&island, releases);
    Ok(Some(island))
}

/// Tells the island whether a full-screen application is on the main screen.
fn update_full_screen(island: &IslandWindow, system: &dyn System) {
    let on_main_screen = system.full_screen_application() == Some(Screen::Main);
    island.set_full_screen_application(on_main_screen);
}

/// Closes the list of the combo box: Slint keeps it open, and in front, when
/// the panel is no longer displayed. Without an open list, this does nothing.
fn close_list(island: &IslandWindow) {
    let text = SharedString::from(Key::Escape);
    let window = island.window();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Runs a check of each domain when the computer resumes from sleep and when the
/// network returns.
fn watch_checks(
    email: &Rc<EmailDomain>,
    calendar: &Rc<CalendarDomain>,
    code_review: &Rc<CodeReviewDomain>,
    system: &dyn System,
) {
    let (email, calendar) = (Rc::downgrade(email), Rc::downgrade(calendar));
    let code_review = Rc::downgrade(code_review);
    let check = move || {
        if let (Some(email), Some(calendar), Some(code_review)) =
            (email.upgrade(), calendar.upgrade(), code_review.upgrade())
        {
            email.check();
            calendar.check();
            code_review.check();
        }
    };
    system.watch_resume(Box::new(check.clone()));
    system.watch_network(Box::new(check));
}

/// Displays the local time, the dates of the emails and what the calendar
/// domain displays, then again at each second: they also follow a change of the
/// time, of the time zone or of the formats of Windows.
fn update_time(
    island: &IslandWindow,
    email: Rc<EmailDomain>,
    calendar: Rc<CalendarDomain>,
    system: Rc<dyn System>,
) {
    let time = system.local_time();
    island.set_clock(format::short_time(&time, &system.short_time_format()).into());
    email.display();
    calendar.update();
    let weak = island.as_weak();
    let next_second = Duration::from_millis(1000 - u64::from(time.wMilliseconds));
    Timer::single_shot(next_second, move || {
        if let Some(island) = weak.upgrade() {
            update_time(&island, email, calendar, system);
        }
    });
}
