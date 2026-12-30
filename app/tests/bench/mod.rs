//! The test bench: the data that it sets, and what it stands in for.

// Each test file uses a part of the test bench.
#![allow(dead_code)]

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    fs,
    panic::{self, PanicHookInfo},
    path::{Path, PathBuf},
    process,
    rc::Rc,
    sync::Once,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery};
use notch::{
    Access, IslandWindow, KeptSignIn, NotificationWindow, Palette, Panicked, Screen, SignIn,
    System, Theme,
    calendar::{self, Calendar, GOOGLE_CALENDAR, OUTLOOK_CALENDAR, SourceEvent},
    code_review::{self, Addition, Failure, GITHUB, GITLAB, OAuthClient, PullRequest, SignInCode},
    email::{self, Email, Event, GMAIL, OUTLOOK},
    start,
    update::{Outcome, Releases, Version},
};
use slint::{
    Color, ComponentHandle, LogicalPosition, PlatformError, Weak,
    language::ColorScheme,
    platform::{PointerEventButton, WindowEvent, update_timers_and_animations},
};
use windows::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::{FileTimeToSystemTime, SystemTimeToFileTime},
};

/// A window in the order of the windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stacked {
    Island,
    Notification,
    /// A topmost window of another application, by its name.
    Topmost(&'static str),
}

/// What a data source of the emails calls with each event.
type Provided = Box<dyn Fn(Event)>;

/// What a data source of the calendars calls with each event.
type CalendarProvided = Box<dyn Fn(SourceEvent)>;

/// What a data source of the pull requests calls with each event.
type CodeReviewProvided = Box<dyn Fn(code_review::Event)>;

/// A search that waits for the answer of GitHub, with what it calls at its end.
type WaitingSearch = (
    fn(&dyn Releases) -> Outcome,
    Box<dyn FnOnce(Outcome) + Send>,
);

pub struct Bench {
    /// Another instance of the same version of the application runs.
    pub same_version_runs: Cell<bool>,
    pub local_time: Cell<SYSTEMTIME>,
    short_time_format: &'static str,
    short_date_format: &'static str,
    /// The order of the windows, from front to back.
    pub order: RefCell<Vec<Stacked>>,
    foreground_came: RefCell<Option<Box<dyn Fn()>>>,
    /// The screen of the full-screen application, if there is one.
    pub full_screen_application: Cell<Option<Screen>>,
    full_screen_changed: RefCell<Option<Box<dyn Fn()>>>,
    /// The window region holds the panel, not only the island.
    pub panel_in_region: Cell<bool>,
    pub stopped: Cell<bool>,
    /// The path of the file that stands in for the settings file.
    pub settings_file: PathBuf,
    /// The path of the file that stands in for the log file.
    pub log_file: PathBuf,
    session_ended: RefCell<Option<Box<dyn Fn()>>>,
    /// The startup entry is present.
    pub startup_entry: Cell<bool>,
    /// The kept sign-ins, with the name of their data source.
    pub kept_sign_ins: RefCell<Vec<(String, KeptSignIn)>>,
    /// The URLs opened in the default browser.
    pub opened: RefCell<Vec<String>>,
    /// The openings of the sign-in window of Windows: the name of the data source,
    /// and the address of the account when there is one.
    pub sign_in_windows: RefCell<Vec<(&'static str, Option<String>)>>,
    /// The emails that the data sources have, with the address of their mailbox.
    pub emails: RefCell<Vec<(&'static str, Email)>>,
    /// The unread counts that the data sources have, with the address of their
    /// mailbox; 0 for the other mailboxes.
    pub unread_counts: RefCell<Vec<(&'static str, u32)>>,
    /// The calendars that the data sources have, with the name of their data
    /// source and the address of their account.
    pub calendars: RefCell<Vec<(&'static str, &'static str, Calendar)>>,
    /// The pull requests that the data sources have, with the address of their
    /// account.
    pub pull_requests: RefCell<Vec<(&'static str, PullRequest)>>,
    /// The next sign-in code of the data sources.
    pub sign_in_code: Cell<&'static str>,
    /// The OAuth clients with which GitLab is asked for a sign-in code.
    pub asked_clients: RefCell<Vec<OAuthClient>>,
    /// GitLab refuses the OAuth clients.
    pub clients_refused: Cell<bool>,
    /// The personal access tokens that GitLab is given, with the address of their
    /// instance.
    pub given_tokens: RefCell<Vec<(String, String)>>,
    /// The answer of GitLab to a personal access token: the address of its
    /// account, or why it is not accepted.
    pub token_answer: Cell<Result<&'static str, Failure>>,
    /// The text in the clipboard of Windows.
    pub clipboard: RefCell<String>,
    /// The data sources answer the checks, and the requests of a sign-in code.
    pub source_answers: Cell<bool>,
    /// The only mailbox whose checks the data source answers, if there is one.
    pub only_mailbox: Cell<Option<&'static str>>,
    notification: RefCell<Weak<NotificationWindow>>,
    /// By the name of the data source.
    provided: RefCell<HashMap<&'static str, Provided>>,
    calendar_provided: RefCell<HashMap<&'static str, CalendarProvided>>,
    code_review_provided: RefCell<HashMap<&'static str, CodeReviewProvided>>,
    /// The last checks that the domains asked for.
    email_check: Cell<Option<email::Check>>,
    calendar_check: Cell<Option<calendar::Check>>,
    code_review_check: Cell<Option<code_review::Check>>,
    resumed: RefCell<Option<Box<dyn Fn()>>>,
    network_returned: RefCell<Option<Box<dyn Fn()>>>,
    pub application_version: Cell<&'static str>,
    /// The version of the latest release; `None` when GitHub does not answer.
    pub latest_version: Cell<Option<&'static str>>,
    /// The installer of the latest release, if it can be downloaded.
    pub installer: Cell<Option<&'static str>>,
    /// The checksum of the latest release, if it can be downloaded.
    pub checksum: Cell<Option<&'static str>>,
    /// GitHub answers at once. Otherwise, it answers at `answer_search`.
    pub github_answers: Cell<bool>,
    waiting_search: RefCell<Option<WaitingSearch>>,
    /// The number of the searches: each one sends GitHub one request of the latest
    /// version.
    pub searches: Cell<u32>,
    /// The files asked of GitHub.
    pub downloads: RefCell<Vec<String>>,
    /// The folder that stands in for the one of the downloaded installer.
    pub installer_folder: PathBuf,
    /// The installer can be started.
    pub installer_starts: Cell<bool>,
    /// The files of the started installers.
    pub started_installers: RefCell<Vec<String>>,
}

/// The share mode of Windows that lets the other handles only read the file.
pub const FILE_SHARE_READ: u32 = 1;

/// The sign-in page of GitHub.
pub const GITHUB_PAGE: &str = "https://sign-in.example.com/GitHub";

/// The sign-in page of this instance of GitLab.
pub fn gitlab_page(instance: &str) -> String {
    format!("{instance}/oauth/device")
}

/// The validity of the sign-in codes.
pub const CODE_VALIDITY: Duration = Duration::from_secs(15 * 60);

/// The content that stands in for the installer.
const INSTALLER: &str = "abc";

/// The checksum of `INSTALLER`: its hash is the one of the example of the
/// standard of SHA-256.
const CHECKSUM: &str =
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  installer.exe\n";

impl Bench {
    /// No other instance; local time 2 March 2026 09:05:30; short time format
    /// `HH:mm`; short date format `dd/MM/yyyy`; settings file, log
    /// file and their folders absent; startup entry absent; app mode light; no full-screen
    /// application; no kept sign-in; data sources without email, whose unread
    /// counts are 0, without calendar and without pull request, which answer the
    /// checks; sign-in code `WDJB-MJHT`; GitLab accepts the OAuth clients and
    /// refuses the personal access tokens; empty clipboard; version of the
    /// application `0.1.0`; no latest version; GitHub answers at once; an
    /// installer, which can be started, and its checksum; folder of the
    /// downloaded installer absent.
    pub fn new() -> Rc<Self> {
        i_slint_backend_testing::init_no_event_loop();
        set_app_mode(ColorScheme::Light);
        let folder = test_folder();
        Rc::new(Self {
            same_version_runs: Cell::new(false),
            local_time: Cell::new(time(9, 5, 30)),
            short_time_format: "HH:mm",
            short_date_format: "dd/MM/yyyy",
            order: RefCell::default(),
            foreground_came: RefCell::default(),
            full_screen_application: Cell::new(None),
            full_screen_changed: RefCell::default(),
            panel_in_region: Cell::new(false),
            stopped: Cell::new(false),
            settings_file: folder.join("Notch").join("settings.json"),
            log_file: folder.join("Log").join("notch.log"),
            session_ended: RefCell::default(),
            startup_entry: Cell::new(false),
            kept_sign_ins: RefCell::default(),
            opened: RefCell::default(),
            sign_in_windows: RefCell::default(),
            emails: RefCell::default(),
            unread_counts: RefCell::default(),
            calendars: RefCell::default(),
            pull_requests: RefCell::default(),
            sign_in_code: Cell::new("WDJB-MJHT"),
            asked_clients: RefCell::default(),
            clients_refused: Cell::new(false),
            given_tokens: RefCell::default(),
            token_answer: Cell::new(Err(Failure::TokenRefused)),
            clipboard: RefCell::default(),
            source_answers: Cell::new(true),
            only_mailbox: Cell::new(None),
            notification: RefCell::default(),
            provided: RefCell::default(),
            calendar_provided: RefCell::default(),
            code_review_provided: RefCell::default(),
            email_check: Cell::default(),
            calendar_check: Cell::default(),
            code_review_check: Cell::default(),
            resumed: RefCell::default(),
            network_returned: RefCell::default(),
            application_version: Cell::new("0.1.0"),
            latest_version: Cell::new(None),
            installer: Cell::new(Some(INSTALLER)),
            checksum: Cell::new(Some(CHECKSUM)),
            github_answers: Cell::new(true),
            waiting_search: RefCell::default(),
            searches: Cell::new(0),
            downloads: RefCell::default(),
            installer_folder: folder.join("Temp").join("Notch"),
            installer_starts: Cell::new(true),
            started_installers: RefCell::default(),
        })
    }

    /// Writes the settings file, in its folder.
    pub fn write_settings(&self, content: &str) {
        fs::create_dir_all(self.settings_file.parent().unwrap()).unwrap();
        fs::write(&self.settings_file, content).unwrap();
    }

    /// The content of the settings file.
    pub fn saved_settings(&self) -> serde_json::Value {
        let content = fs::read(&self.settings_file).unwrap();
        serde_json::from_slice(&content).unwrap()
    }

    /// The content of the log file.
    pub fn log(&self) -> String {
        fs::read_to_string(&self.log_file).unwrap()
    }

    /// Starts the application; `None` when it stops at once.
    pub fn start(self: &Rc<Self>) -> Option<IslandWindow> {
        let source = |name| {
            let bench = self.clone();
            Rc::new(StandIn { bench, name })
        };
        start(
            self.clone(),
            vec![source(GMAIL), source(OUTLOOK)],
            vec![source(GOOGLE_CALENDAR), source(OUTLOOK_CALENDAR)],
            source(GITHUB),
            source(GITLAB),
            self.clone(),
        )
        .expect("the application starts")
    }

    /// The window of the notification, displayed or not.
    pub fn notification(&self) -> NotificationWindow {
        let notification = self.notification.borrow();
        notification.upgrade().expect("the application is started")
    }

    /// The topmost window `window` of another application comes to the
    /// foreground, in front of the other windows.
    pub fn bring_to_foreground(&self, window: &'static str) {
        self.to_front(Stacked::Topmost(window));
        let came = self.foreground_came.borrow();
        came.as_ref()
            .expect("the application watches the foreground window")();
    }

    /// The full-screen application becomes the one of this screen, or none.
    pub fn change_full_screen_application(&self, screen: Option<Screen>) {
        self.full_screen_application.set(screen);
        let changed = self.full_screen_changed.borrow();
        changed
            .as_ref()
            .expect("the application watches the full-screen application")();
        update_timers_and_animations();
    }

    /// This data source of the calendars provides this event.
    pub fn provide_calendar(&self, source: &str, event: SourceEvent) {
        let provided = self.calendar_provided.borrow();
        provided
            .get(source)
            .expect("the application watches the data source")(event);
        update_timers_and_animations();
    }

    /// This data source of the calendars provides a refusal of this kept sign-in,
    /// during the last check.
    pub fn refuse_calendar(&self, source: &str, sign_in: SignIn) {
        let check = self.calendar_check.get().expect("a check has run");
        self.provide_calendar(source, SourceEvent::Refused { sign_in, check });
    }

    /// This data source of the pull requests provides this event.
    pub fn provide_code_review(&self, source: &str, event: code_review::Event) {
        let provided = self.code_review_provided.borrow();
        provided
            .get(source)
            .expect("the application watches the data source")(event);
        update_timers_and_animations();
    }

    /// This data source of the pull requests provides a refusal of this kept
    /// sign-in, during the last check.
    pub fn refuse_code_review(&self, source: &str, sign_in: SignIn) {
        let check = self.code_review_check.get().expect("a check has run");
        self.provide_code_review(source, code_review::Event::Refused { sign_in, check });
    }

    /// This data source of the emails provides this event.
    pub fn provide(&self, source: &str, event: Event) {
        let provided = self.provided.borrow();
        provided
            .get(source)
            .expect("the application watches the data source")(event);
        update_timers_and_animations();
    }

    /// This data source of the emails provides a refusal of this kept sign-in,
    /// during the last check.
    pub fn refuse(&self, source: &str, sign_in: SignIn) {
        let check = self.email_check.get().expect("a check has run");
        self.provide(source, Event::Refused { sign_in, check });
    }

    /// The sign-ins kept for this data source and this address.
    pub fn kept(&self, source: &str, address: &str) -> Vec<KeptSignIn> {
        let mut kept = self.kept_sign_ins(source);
        kept.retain(|kept| kept.sign_in.address == address);
        kept
    }

    pub fn resume_from_sleep(&self) {
        let resumed = self.resumed.borrow();
        resumed.as_ref().expect("the application watches the sleep")();
        update_timers_and_animations();
    }

    pub fn return_network(&self) {
        let returned = self.network_returned.borrow();
        returned
            .as_ref()
            .expect("the application watches the network")();
        update_timers_and_animations();
    }

    /// Windows ends the session of the user.
    pub fn end_session(&self) {
        let ended = self.session_ended.borrow();
        ended.as_ref().expect("the application watches the session")();
    }

    /// GitHub answers the search that waits for it, with the current data.
    pub fn answer_search(&self) {
        let (search, ended) = self.waiting_search.take().expect("a search waits");
        ended(search(self));
        update_timers_and_animations();
    }

    fn to_front(&self, window: Stacked) {
        let mut order = self.order.borrow_mut();
        order.retain(|stacked| *stacked != window);
        order.insert(0, window);
    }
}

impl System for Bench {
    fn take_single_instance(&self) -> bool {
        !self.same_version_runs.get()
    }

    fn local_time(&self) -> SYSTEMTIME {
        self.local_time.get()
    }

    fn short_time_format(&self) -> String {
        self.short_time_format.into()
    }

    fn short_date_format(&self) -> String {
        self.short_date_format.into()
    }

    fn now(&self) -> SystemTime {
        moment(self.local_time.get())
    }

    fn to_local_time(&self, time: SystemTime) -> SYSTEMTIME {
        let intervals =
            time.duration_since(UNIX_EPOCH).unwrap().as_nanos() as u64 / 100 + UNIX_EPOCH_INTERVALS;
        let time = FILETIME {
            dwLowDateTime: intervals as u32,
            dwHighDateTime: (intervals >> 32) as u32,
        };
        let mut local = SYSTEMTIME::default();
        unsafe { FileTimeToSystemTime(&time, &mut local) }.unwrap();
        local
    }

    fn settings_file(&self) -> PathBuf {
        self.settings_file.clone()
    }

    fn log_file(&self) -> PathBuf {
        self.log_file.clone()
    }

    fn watch_panics(&self, panicked: Panicked) {
        // The tests share the panic hook of their process: each one receives the
        // panics of its own thread.
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let default_hook = panic::take_hook();
            panic::set_hook(Box::new(move |panic| {
                PANICKED.with_borrow(|panicked| {
                    if let Some(panicked) = panicked {
                        panicked(panic);
                    }
                });
                default_hook(panic);
            }));
        });
        let time = self.local_time.get();
        PANICKED.set(Some(Box::new(move |panic| panicked(time, panic))));
    }

    fn write_startup_entry(&self) {
        self.startup_entry.set(true);
    }

    fn delete_startup_entry(&self) {
        self.startup_entry.set(false);
    }

    fn kept_sign_ins(&self, source: &str) -> Vec<KeptSignIn> {
        let kept = self.kept_sign_ins.borrow();
        kept.iter()
            .filter(|(name, _)| name == source)
            .map(|(_, kept)| kept.clone())
            .collect()
    }

    fn keep_sign_in(&self, source: &str, kept: &KeptSignIn) {
        self.delete_sign_in(source, &kept.sign_in.address);
        let mut sign_ins = self.kept_sign_ins.borrow_mut();
        sign_ins.push((source.into(), kept.clone()));
    }

    fn delete_sign_in(&self, source: &str, address: &str) {
        self.kept_sign_ins
            .borrow_mut()
            .retain(|(name, kept)| name != source || kept.sign_in.address != address);
    }

    fn open_in_browser(&self, url: &str) {
        self.opened.borrow_mut().push(url.into());
    }

    fn copy_to_clipboard(&self, text: &str) {
        self.clipboard.replace(text.into());
    }

    fn place(&self, island: &IslandWindow) {
        island.set_main_screen_height(1080.);
        self.to_front(Stacked::Island);
    }

    fn set_region(&self, _: &IslandWindow, panel_displayed: bool) {
        self.panel_in_region.set(panel_displayed);
    }

    fn bring_to_front(&self, _: &IslandWindow) {
        self.to_front(Stacked::Island);
    }

    fn create_notification(&self, _: &IslandWindow) -> Result<NotificationWindow, PlatformError> {
        let notification = NotificationWindow::new()?;
        self.notification.replace(notification.as_weak());
        Ok(notification)
    }

    fn place_notification(&self, _: &IslandWindow, _: &NotificationWindow) {}

    fn bring_notification_to_front(&self, _: &NotificationWindow) {
        self.to_front(Stacked::Notification);
    }

    fn watch_foreground(&self, came: Box<dyn Fn()>) {
        self.foreground_came.replace(Some(came));
    }

    fn full_screen_application(&self) -> Option<Screen> {
        self.full_screen_application.get()
    }

    fn watch_full_screen(&self, changed: Box<dyn Fn()>) {
        self.full_screen_changed.replace(Some(changed));
    }

    fn watch_resume(&self, resumed: Box<dyn Fn()>) {
        self.resumed.replace(Some(resumed));
    }

    fn watch_network(&self, returned: Box<dyn Fn()>) {
        self.network_returned.replace(Some(returned));
    }

    fn watch_session_end(&self, _: &IslandWindow, ended: Box<dyn Fn()>) {
        self.session_ended.replace(Some(ended));
    }

    fn stop(&self) {
        self.stopped.set(true);
    }
}

/// What the running test calls with each panic of its thread.
type ThreadPanicked = Box<dyn Fn(&PanicHookInfo)>;

thread_local! {
    static PANICKED: RefCell<Option<ThreadPanicked>> = const { RefCell::new(None) };
}

/// The URL of the sign-in page of this data source, for this address when there is
/// one.
pub fn sign_in_page(source: &str, address: Option<&str>) -> String {
    format!(
        "https://sign-in.example.com/{source}/{}",
        address.unwrap_or_default()
    )
}

/// What stands in for the data source of this name.
struct StandIn {
    bench: Rc<Bench>,
    name: &'static str,
}

impl StandIn {
    /// Opens the sign-in page of Google in the default browser, or the sign-in
    /// window of Windows.
    fn open_sign_in_screen(&self, system: &dyn System, again: Option<&SignIn>) {
        let address = again.map(|sign_in| &*sign_in.address);
        if [GMAIL, GOOGLE_CALENDAR].contains(&self.name) {
            system.open_in_browser(&sign_in_page(self.name, address));
        } else {
            let mut windows = self.bench.sign_in_windows.borrow_mut();
            windows.push((self.name, address.map(Into::into)));
        }
    }
}

impl email::DataSource for StandIn {
    fn name(&self) -> &'static str {
        self.name
    }

    fn watch(&self, provided: Provided) {
        let mut watching = self.bench.provided.borrow_mut();
        watching.insert(self.name, provided);
    }

    fn open_sign_in_screen(&self, _: &IslandWindow, system: &dyn System, again: Option<&SignIn>) {
        self.open_sign_in_screen(system, again);
    }

    fn check(&self, sign_in: &SignIn, check: email::Check) {
        let bench = &self.bench;
        bench.email_check.set(Some(check));
        let answers = match bench.only_mailbox.get() {
            Some(mailbox) => mailbox == sign_in.address,
            None => bench.source_answers.get(),
        };
        if !answers {
            return;
        }
        let emails = bench
            .emails
            .borrow()
            .iter()
            .filter(|(mailbox, _)| *mailbox == sign_in.address)
            .map(|(_, email)| email.clone())
            .collect();
        let unread_count = bench
            .unread_counts
            .borrow()
            .iter()
            .find(|(mailbox, _)| *mailbox == sign_in.address)
            .map_or(0, |(_, count)| *count);
        let provided = bench.provided.borrow();
        provided
            .get(self.name)
            .expect("the application watches the data source")(Event::Checked {
            sign_in: sign_in.clone(),
            check,
            emails,
            unread_count,
        });
    }
}

impl calendar::DataSource for StandIn {
    fn name(&self) -> &'static str {
        self.name
    }

    fn watch(&self, provided: CalendarProvided) {
        let mut watching = self.bench.calendar_provided.borrow_mut();
        watching.insert(self.name, provided);
    }

    fn open_sign_in_screen(&self, _: &IslandWindow, system: &dyn System, again: Option<&SignIn>) {
        self.open_sign_in_screen(system, again);
    }

    fn check(&self, sign_in: &SignIn, check: calendar::Check) {
        let bench = &self.bench;
        bench.calendar_check.set(Some(check));
        if !bench.source_answers.get() {
            return;
        }
        let calendars = bench
            .calendars
            .borrow()
            .iter()
            .filter(|(source, account, _)| (*source, *account) == (self.name, &*sign_in.address))
            .map(|(.., calendar)| calendar.clone())
            .collect();
        let provided = bench.calendar_provided.borrow();
        provided
            .get(self.name)
            .expect("the application watches the data source")(SourceEvent::Checked {
            sign_in: sign_in.clone(),
            check,
            calendars,
        });
    }
}

impl code_review::DataSource for StandIn {
    fn name(&self) -> &'static str {
        self.name
    }

    fn watch(&self, provided: CodeReviewProvided) {
        let mut watching = self.bench.code_review_provided.borrow_mut();
        watching.insert(self.name, provided);
    }

    fn check(&self, sign_in: &SignIn, check: code_review::Check) {
        let bench = &self.bench;
        bench.code_review_check.set(Some(check));
        if !bench.source_answers.get() {
            return;
        }
        let pull_requests = bench
            .pull_requests
            .borrow()
            .iter()
            .filter(|(account, _)| *account == sign_in.address)
            .map(|(_, pull_request)| pull_request.clone())
            .collect();
        let provided = bench.code_review_provided.borrow();
        provided
            .get(self.name)
            .expect("the application watches the data source")(
            code_review::Event::Checked {
                sign_in: sign_in.clone(),
                check,
                pull_requests,
            },
        );
    }
}

impl StandIn {
    /// Provides the next sign-in code, with this sign-in page.
    fn provide_sign_in_code(&self, page: String) {
        let code = SignInCode {
            text: self.bench.sign_in_code.get().into(),
            page,
            validity: CODE_VALIDITY,
        };
        let event = code_review::Event::CodeProvided(code);
        self.bench.provide_code_review(self.name, event);
    }

    fn fail(&self, addition: Addition, failure: Failure) {
        let event = code_review::Event::AdditionFailed { addition, failure };
        self.bench.provide_code_review(self.name, event);
    }
}

impl code_review::GitHubSource for StandIn {
    fn ask_for_sign_in_code(&self) {
        if self.bench.source_answers.get() {
            self.provide_sign_in_code(GITHUB_PAGE.into());
        }
    }
}

impl code_review::GitLabSource for StandIn {
    fn ask_for_sign_in_code(&self, client: OAuthClient, addition: Addition) {
        let page = gitlab_page(&client.instance);
        self.bench.asked_clients.borrow_mut().push(client);
        if !self.bench.source_answers.get() {
            self.fail(addition, Failure::NoAnswer);
        } else if self.bench.clients_refused.get() {
            self.fail(addition, Failure::ApplicationIdRefused);
        } else {
            self.provide_sign_in_code(page);
        }
    }

    fn give_token(&self, instance: String, token: String, addition: Addition) {
        let mut given = self.bench.given_tokens.borrow_mut();
        given.push((instance.clone(), token.clone()));
        drop(given);
        if !self.bench.source_answers.get() {
            self.fail(addition, Failure::NoAnswer);
            return;
        }
        match self.bench.token_answer.get() {
            Ok(address) => {
                let sign_in = SignIn {
                    address: address.into(),
                    access: Access::GitLabToken { instance, token },
                };
                let event = code_review::Event::TokenAccepted(sign_in);
                self.bench.provide_code_review(self.name, event);
            }
            Err(failure) => self.fail(addition, failure),
        }
    }
}

impl Releases for Bench {
    fn application_version(&self) -> Version {
        Version::parse(self.application_version.get()).unwrap()
    }

    fn run(&self, search: fn(&dyn Releases) -> Outcome, ended: Box<dyn FnOnce(Outcome) + Send>) {
        self.searches.set(self.searches.get() + 1);
        if self.github_answers.get() {
            ended(search(self));
        } else {
            self.waiting_search.replace(Some((search, ended)));
        }
    }

    fn latest_version(&self) -> Option<Version> {
        Some(Version::parse(self.latest_version.get()?).unwrap())
    }

    fn download(&self, version: Version, file: &str) -> Option<Vec<u8>> {
        self.downloads.borrow_mut().push(file.into());
        let installer = format!("notch-setup-{version}.exe");
        let content = if file == installer {
            self.installer.get()
        } else {
            assert_eq!(file, format!("{installer}.sha256"));
            self.checksum.get()
        };
        content.map(Into::into)
    }

    fn installer_folder(&self) -> PathBuf {
        self.installer_folder.clone()
    }

    fn start_installer(&self, installer: &Path) -> bool {
        if !self.installer_starts.get() {
            return false;
        }
        assert_eq!(fs::read(installer).unwrap(), INSTALLER.as_bytes());
        let file = installer.file_name().unwrap().to_str().unwrap();
        self.started_installers.borrow_mut().push(file.into());
        true
    }
}

/// The time from the origin of the clock of Windows to the Unix one, in units
/// of 100 ns.
const UNIX_EPOCH_INTERVALS: u64 = 116_444_736_000_000_000;

/// The moment of this local time: the time zone of the test bench is UTC.
pub fn moment(local: SYSTEMTIME) -> SystemTime {
    let mut time = FILETIME::default();
    unsafe { SystemTimeToFileTime(&local, &mut time) }.unwrap();
    let intervals = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    UNIX_EPOCH + Duration::from_nanos((intervals - UNIX_EPOCH_INTERVALS) * 100)
}

/// The path of the folder of the running test, absent. Each process has its own:
/// several test benches can run at the same time.
fn test_folder() -> PathBuf {
    let thread = thread::current();
    let test = thread.name().expect("the thread has the name of its test");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(process::id().to_string())
        .join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    folder
}

/// The app mode of the personalization settings of Windows, as Slint receives
/// it.
pub fn set_app_mode(app_mode: ColorScheme) {
    i_slint_core::with_existing_context(|context| context.set_color_scheme(app_mode))
        .expect("the test bench is started");
    update_timers_and_animations();
}

/// The theme in which the island and the panel are displayed.
pub fn theme(island: &IslandWindow) -> &'static str {
    theme_of(island.global(), island.global())
}

/// The theme in which the notification is displayed.
pub fn notification_theme(notification: &NotificationWindow) -> &'static str {
    theme_of(notification.global(), notification.global())
}

/// The theme that these colors of a window display.
fn theme_of(palette: Palette, added: Theme) -> &'static str {
    let palette = palette.get_background().color();
    let surface = added.get_surface_color().color();
    let (light, dark, black) = (
        Color::from_rgb_u8(0xFA, 0xFA, 0xFA),
        Color::from_rgb_u8(0x1C, 0x1C, 0x1C),
        Color::from_rgb_u8(0, 0, 0),
    );
    if (palette, surface) == (light, light) {
        "light"
    } else if (palette, surface) == (dark, dark) {
        "dark"
    } else if (palette, surface) == (dark, black) {
        "black"
    } else {
        panic!("no theme has the colors {palette:?} and {surface:?}");
    }
}

/// 2 March 2026, at `hour`:`minute`:`second`.
pub fn time(hour: u16, minute: u16, second: u16) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: 2026,
        wMonth: 3,
        wDayOfWeek: 1,
        wDay: 2,
        wHour: hour,
        wMinute: minute,
        wSecond: second,
        wMilliseconds: 0,
    }
}

/// The text of the clock that the island displays.
pub fn clock(island: &IslandWindow) -> Vec<String> {
    let texts: Vec<_> = ElementHandle::find_by_element_id(island, "Island::clock-text").collect();
    labels(&texts)
}

/// Whether the island has the form of the reduced island.
pub fn is_reduced(island: &IslandWindow) -> bool {
    match (island.get_island_height(), clock(island).len()) {
        (6., 0) => true,
        (24., 1) => false,
        form => panic!("the island has no form of the design system: {form:?}"),
    }
}

/// The numbers of the counters that the island displays, each one with an icon.
pub fn counters(island: &IslandWindow) -> Vec<String> {
    let icons = ElementHandle::find_by_element_id(island, "CounterItem::counter-icon");
    let numbers: Vec<_> =
        ElementHandle::find_by_element_id(island, "CounterItem::number-text").collect();
    assert_eq!(icons.count(), numbers.len());
    labels(&numbers)
}

pub fn right_click(island: &IslandWindow) {
    island.set_pointer_inside(true);
    ElementQuery::from_root(island)
        .match_id("IslandWindow::island-area")
        .find_first()
        .expect("the island is in its window")
        .mock_single_click(PointerEventButton::Right);
}

/// Moves the pointer over the island, reduced or not.
pub fn point_at_island(island: &IslandWindow) {
    move_pointer(island, 470., 3.);
}

/// Moves the pointer over the panel, outside the island.
pub fn point_at_panel(island: &IslandWindow) {
    move_pointer(island, 30., 60.);
}

pub fn move_pointer(island: &IslandWindow, x: f32, y: f32) {
    island.set_pointer_inside(true);
    dispatch(
        island,
        WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        },
    );
}

/// Moves the pointer out of the island and of the panel.
pub fn point_outside(island: &IslandWindow) {
    island.set_pointer_inside(false);
    dispatch(island, WindowEvent::PointerExited);
}

fn dispatch(island: &IslandWindow, event: WindowEvent) {
    island.window().dispatch_event(event);
    update_timers_and_animations();
}

/// The panel of the design system, while it is displayed.
pub fn panel(island: &IslandWindow) -> Option<ElementHandle> {
    ElementQuery::from_root(island)
        .match_inherits("Panel")
        .find_first()
}

/// The tabs of the displayed panel, in their order.
pub fn tabs(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementQuery::from_root(island)
        .match_accessible_role(AccessibleRole::Tab)
        .find_all()
}

/// Displays the panel, then selects its tab of the options.
pub fn open_options(island: &IslandWindow) {
    point_at_island(island);
    tabs(island)[0].mock_single_click(PointerEventButton::Left);
}

/// Displays the panel, then selects its tab `Home`.
pub fn open_home(island: &IslandWindow) {
    point_at_island(island);
    tabs(island)[1].mock_single_click(PointerEventButton::Left);
}

/// Displays the panel, and returns its tab `Email`, if it has one.
pub fn email_tab(island: &IslandWindow) -> Option<ElementHandle> {
    tab(island, "Email")
}

/// Displays the panel, and returns its tab of this title, if it has one.
pub fn tab(island: &IslandWindow, title: &str) -> Option<ElementHandle> {
    point_at_island(island);
    tabs(island)
        .into_iter()
        .find(|tab| tab.accessible_label().unwrap() == title)
}

/// Displays the panel, then selects its tab `Email`.
pub fn open_email(island: &IslandWindow) {
    email_tab(island)
        .expect("the panel has the tab")
        .mock_single_click(PointerEventButton::Left);
}

/// The group boxes that the panel displays, in the order of the design system:
/// alternately in the left column and in the right one, each from top to bottom.
pub fn group_boxes(island: &IslandWindow) -> Vec<ElementHandle> {
    let mut group_boxes = panel(island)
        .expect("the panel is displayed")
        .query_descendants()
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    let x = |group_box: &ElementHandle| group_box.absolute_position().x;
    let y = |group_box: &ElementHandle| group_box.absolute_position().y;
    group_boxes.sort_by(|a, b| y(a).total_cmp(&y(b)));
    let left_edge = group_boxes.iter().map(x).fold(f32::INFINITY, f32::min);
    let (left, right): (Vec<_>, Vec<_>) = group_boxes
        .into_iter()
        .partition(|group_box| x(group_box) == left_edge);
    let mut right = right.into_iter();
    let mut ordered = Vec::new();
    for group_box in left {
        ordered.push(group_box);
        ordered.extend(right.next());
    }
    assert!(right.next().is_none());
    ordered
}

/// The combo boxes that the panel displays.
pub fn combo_boxes(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_type_name(island, "ComboBox").collect()
}

/// The switches that the panel displays.
pub fn switches(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementQuery::from_root(island)
        .match_accessible_role(AccessibleRole::Switch)
        .find_all()
}

/// The switch with this text.
fn switch(island: &IslandWindow, text: &str) -> ElementHandle {
    switches(island)
        .into_iter()
        .find(|switch| switch.accessible_label().unwrap() == text)
        .expect("the panel has the switch")
}

/// Whether the switch with this text is on.
pub fn switch_is_on(island: &IslandWindow, text: &str) -> bool {
    switch(island, text).accessible_checked().unwrap()
}

/// Turns the switch with this text on or off.
pub fn click_switch(island: &IslandWindow, text: &str) {
    switch(island, text).mock_single_click(PointerEventButton::Left);
    update_timers_and_animations();
}

/// The items of the open list of the combo box.
pub fn list_items(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_type_name(island, "ListItem").collect()
}

/// The title of the selected item of the combo box.
pub fn selected_item(island: &IslandWindow) -> String {
    combo_boxes(island)[0].accessible_value().unwrap().into()
}

/// Opens the list of the combo box.
pub fn open_list(island: &IslandWindow) {
    combo_boxes(island)[0].mock_single_click(PointerEventButton::Left);
    update_timers_and_animations();
}

/// Selects the item of this title in the combo box.
pub fn select_item(island: &IslandWindow, title: &str) {
    open_list(island);
    list_items(island)
        .iter()
        .find(|item| item.accessible_label().unwrap() == title)
        .expect("the list has the item")
        .mock_single_click(PointerEventButton::Left);
    update_timers_and_animations();
}

/// The titles of the items of the open context menu, which Slint draws itself
/// in the test bench.
pub fn context_menu(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_id(island, "MenuItemBase::label").collect()
}

pub fn labels(elements: &[ElementHandle]) -> Vec<String> {
    elements
        .iter()
        .filter_map(|element| element.accessible_label())
        .map(Into::into)
        .collect()
}

/// The texts that the window displays, outside the value of the combo box.
pub fn displayed_texts(island: &IslandWindow) -> Vec<String> {
    let texts = ElementQuery::from_root(island)
        .match_descendants()
        .match_predicate(|element| element.accessible_label().is_some())
        .find_all();
    labels(&texts)
}
