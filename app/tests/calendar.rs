//! The tests of `specs/domain/calendar.md`.

mod bench;

use std::{fs, os::windows::fs::OpenOptionsExt, rc::Rc, time::Duration};

use bench::{
    Bench, FILE_SHARE_READ, click_switch, counters, displayed_texts, labels, moment, open_home,
    open_options, panel, select_item, sign_in_page, switch_is_on, time,
};
use chrono::NaiveDate;
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
use notch::{
    Access, Authority, CalendarDisplay, IslandWindow, ItemColor, KeptSignIn, SignIn,
    calendar::{
        Answer, Calendar, Event, GOOGLE_CALENDAR, Kind, OUTLOOK_CALENDAR, Period, SourceEvent,
        Status, When,
    },
};
use serde_json::json;
use slint::{ComponentHandle, Model, platform::PointerEventButton};
use windows::Win32::Foundation::SYSTEMTIME;

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

const SIGN_IN_AGAIN: &str = "Sign in again to see the events";

/// The local time of the tests is 2 March 2026 10:00:00. The kept sign-ins
/// are the ones of Google Calendar for these addresses, in the order of the
/// addition. The accounts have neither calendar nor event.
fn bench_with(addresses: &[&str]) -> Rc<Bench> {
    let kept: Vec<_> = addresses
        .iter()
        .map(|address| (GOOGLE_CALENDAR, sign_in(address)))
        .collect();
    bench_with_sign_ins(&kept)
}

/// The same, with these kept sign-ins, each one with its data source.
fn bench_with_sign_ins(sign_ins: &[(&str, SignIn)]) -> Rc<Bench> {
    let bench = Bench::new();
    bench.local_time.set(time(10, 0, 0));
    let kept = sign_ins.iter().zip(0..).map(|((source, sign_in), minute)| {
        let kept = KeptSignIn {
            sign_in: sign_in.clone(),
            added: moment(time(8, minute, 0)),
        };
        ((*source).into(), kept)
    });
    bench.kept_sign_ins.replace(kept.collect());
    bench
}

/// The application started, with the kept sign-ins of these addresses, these
/// events and this local time.
fn started(
    addresses: &[&str],
    numbers: &[usize],
    local_time: SYSTEMTIME,
) -> (Rc<Bench>, IslandWindow) {
    start_with(bench_with(addresses), numbers, local_time)
}

/// The same, with this settings file.
fn started_on(
    settings: &str,
    addresses: &[&str],
    numbers: &[usize],
    local_time: SYSTEMTIME,
) -> (Rc<Bench>, IslandWindow) {
    let bench = bench_with(addresses);
    bench.write_settings(settings);
    start_with(bench, numbers, local_time)
}

fn start_with(
    bench: Rc<Bench>,
    numbers: &[usize],
    local_time: SYSTEMTIME,
) -> (Rc<Bench>, IslandWindow) {
    set_events(&bench, numbers);
    bench.local_time.set(local_time);
    let island = bench.start().unwrap();
    (bench, island)
}

/// The kept sign-in of this address in the fixed data.
fn sign_in(address: &str) -> SignIn {
    SignIn {
        address: address.into(),
        access: Access::RefreshToken(format!("token of {address}")),
    }
}

/// Another sign-in for this address.
fn new_sign_in(address: &str) -> SignIn {
    SignIn {
        address: address.into(),
        access: Access::RefreshToken(format!("new token of {address}")),
    }
}

/// The sign-in of the account of Microsoft of this address.
fn microsoft_sign_in(address: &str) -> SignIn {
    SignIn {
        address: address.into(),
        access: Access::WindowsAccount {
            id: format!("identifier of {address}"),
            authority: Authority::Consumers,
        },
    }
}

/// The sign-ins kept for this data source and this address.
fn kept(bench: &Bench, source: &str, address: &str) -> Vec<SignIn> {
    let kept = bench.kept(source, address);
    kept.into_iter().map(|kept| kept.sign_in).collect()
}

/// This day of March 2026, at `hour`:`minute`.
fn march(day: u16, hour: u16, minute: u16) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: 2026,
        wMonth: 3,
        wDay: day,
        wHour: hour,
        wMinute: minute,
        ..Default::default()
    }
}

/// A confirmed meeting without guest and without reminder.
fn meeting(title: &str, start: SYSTEMTIME, end: SYSTEMTIME) -> Event {
    Event {
        title: Some(title.into()),
        when: When::Timed(Period {
            start: moment(start),
            end: moment(end),
        }),
        status: Status::Confirmed,
        answer: None,
        kind: Kind::Meeting,
        reminders: Vec::new(),
        link: "https://example.com/".into(),
    }
}

/// The titles of the events E1 to E6 of the fixed data.
const TITLES: [&str; 6] = [
    "Meeting",
    "Dentist",
    "Review",
    "Tennis lesson",
    "School",
    "General meeting",
];

/// The events E1 to E6 of the fixed data, by their number, with the name of
/// their calendar.
fn event(number: usize) -> (&'static str, Event) {
    let (calendar, start, end, reminders): (_, _, _, &[u64]) = match number {
        1 => ("Work", march(2, 9, 30), march(2, 10, 30), &[10]),
        2 => ("Personal", march(2, 10, 15), march(2, 11, 0), &[10]),
        3 => ("Work", march(2, 11, 30), march(2, 12, 0), &[60, 10]),
        4 => ("Tennis club", march(2, 16, 0), march(2, 17, 0), &[]),
        5 => ("Personal", march(3, 9, 0), march(3, 10, 0), &[]),
        6 => ("Personal", march(14, 18, 0), march(14, 20, 0), &[]),
        _ => panic!("no event has the number {number}"),
    };
    let event = Event {
        reminders: reminders
            .iter()
            .map(|minutes| Duration::from_secs(minutes * 60))
            .collect(),
        link: format!("https://example.com/{number}"),
        ..meeting(TITLES[number - 1], start, end)
    };
    (calendar, event)
}

/// Gives the data source these events, in the calendars of the fixed data.
fn set_events(bench: &Bench, numbers: &[usize]) {
    let events: Vec<_> = numbers.iter().map(|number| event(*number)).collect();
    let calendars = [
        (ADA, "c1", "Personal"),
        (ADA, "c2", "Tennis club"),
        (BOB, "c3", "Work"),
    ];
    bench.calendars.replace(
        calendars
            .into_iter()
            .map(|(account, id, name)| {
                let calendar = Calendar {
                    id: id.into(),
                    name: name.into(),
                    events: events
                        .iter()
                        .filter(|(calendar, _)| *calendar == name)
                        .map(|(_, event)| event.clone())
                        .collect(),
                };
                (GOOGLE_CALENDAR, account, calendar)
            })
            .collect(),
    );
}

/// Gives the data source these events, in the calendar `Personal`. The other
/// calendars of the fixed data have no event.
fn set_personal_events(bench: &Bench, events: Vec<Event>) {
    set_events(bench, &[]);
    let mut calendars = bench.calendars.borrow_mut();
    let (.., personal) = calendars
        .iter_mut()
        .find(|(.., calendar)| calendar.name == "Personal")
        .expect("the fixed data have the calendar");
    personal.events = events;
}

/// An event item: its title, its time left, its calendar and its color.
type Item = (String, String, String, ItemColor);

fn item(title: &str, time_left: &str, calendar: &str, color: ItemColor) -> Item {
    (title.into(), time_left.into(), calendar.into(), color)
}

fn calendar_tab(island: &IslandWindow) -> Option<ElementHandle> {
    bench::tab(island, "Calendar")
}

/// Displays the panel, then selects its tab `Calendar`.
fn open_calendar(island: &IslandWindow) {
    calendar_tab(island)
        .expect("the panel has the tab")
        .mock_single_click(PointerEventButton::Left);
}

/// The event items of the tab `Calendar`, from top to bottom.
fn event_items(island: &IslandWindow) -> Vec<Item> {
    open_calendar(island);
    displayed_items(island, usize::MAX)
}

/// The event items of the home block, from top to bottom.
fn home_items(island: &IslandWindow) -> Vec<Item> {
    open_home(island);
    displayed_items(island, 3)
}

/// The event items of the selected tab, which displays at most `limit` of them.
fn displayed_items(island: &IslandWindow, limit: usize) -> Vec<Item> {
    let texts = |name: &str| -> Vec<String> {
        ElementHandle::find_by_element_id(island, &format!("EventItem::{name}-text"))
            .map(|text| text.accessible_label().unwrap_or_default().into())
            .collect()
    };
    let (titles, times_left, calendars) = (texts("title"), texts("time-left"), texts("calendar"));
    assert!(
        areas(island).is_sorted_by_key(|area| area.absolute_position().y),
        "the items are found from top to bottom"
    );
    // The test bench does not give the color of an element: it comes from what
    // the event items receive.
    let display = island.global::<CalendarDisplay>();
    let disconnected = display.get_disconnected_accounts();
    let events = display.get_events();
    let colors: Vec<_> = disconnected
        .iter()
        .map(|_| display.get_disconnected_color())
        .chain(events.iter().map(|event| event.item_color))
        .take(limit)
        .collect();
    assert_eq!(titles.len(), colors.len());
    (0..titles.len())
        .map(|i| item(&titles[i], &times_left[i], &calendars[i], colors[i]))
        .collect()
}

fn titles(island: &IslandWindow) -> Vec<String> {
    event_items(island).into_iter().map(|item| item.0).collect()
}

/// The titles of the events of these numbers.
fn titles_of(numbers: &[usize]) -> Vec<&'static str> {
    numbers.iter().map(|number| TITLES[number - 1]).collect()
}

/// The clickable areas of the event items.
fn areas(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_id(island, "EventItem::area").collect()
}

/// The controls of the group box `Calendar` of the options, in their order.
fn controls(island: &IslandWindow) -> Vec<ElementHandle> {
    open_options(island);
    let group_boxes = panel(island)
        .unwrap()
        .query_descendants()
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    group_boxes
        .iter()
        .find(|group_box| group_box.accessible_label().unwrap() == "Calendar")
        .expect("the options contain the group box")
        .query_descendants()
        .match_predicate(|element| {
            matches!(
                element.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::Switch)
            )
        })
        .find_all()
}

fn with_role(elements: Vec<ElementHandle>, role: AccessibleRole) -> Vec<ElementHandle> {
    elements
        .into_iter()
        .filter(|element| element.accessible_role() == Some(role))
        .collect()
}

/// The buttons of the group box `Calendar` of the options.
fn buttons(island: &IslandWindow) -> Vec<ElementHandle> {
    with_role(controls(island), AccessibleRole::Button)
}

/// The switches of the group box `Calendar` of the options, each one with
/// whether it is on.
fn calendar_switches(island: &IslandWindow) -> Vec<(String, bool)> {
    with_role(controls(island), AccessibleRole::Switch)
        .iter()
        .map(|switch| {
            let text = switch.accessible_label().unwrap().into();
            (text, switch.accessible_checked().unwrap())
        })
        .collect()
}

fn on(text: &str) -> (String, bool) {
    (text.into(), true)
}

fn off(text: &str) -> (String, bool) {
    (text.into(), false)
}

/// Displays the options, then turns the switch of this calendar on or off.
fn click_calendar(island: &IslandWindow, name: &str) {
    open_options(island);
    click_switch(island, name);
}

fn click_button(island: &IslandWindow, text: &str) {
    buttons(island)
        .iter()
        .find(|button| button.accessible_label().unwrap() == text)
        .expect("the group box contains the button")
        .mock_single_click(PointerEventButton::Left);
}

/// The accounts, in their order, each one with whether it is Connected.
fn accounts(island: &IslandWindow) -> Vec<(String, bool)> {
    // Without any account, the panel has no tab `Calendar`.
    let disconnected: Vec<_> = calendar_tab(island)
        .map(|_| event_items(island))
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item.0 == SIGN_IN_AGAIN)
        .map(|item| item.2)
        .collect();
    labels(&buttons(island))
        .iter()
        .filter_map(|text| text.strip_prefix("Remove "))
        .map(|account| {
            let (address, _) = account.split_once(' ').unwrap();
            (account.into(), !disconnected.contains(&address.into()))
        })
        .collect()
}

fn connected(address: &str) -> (String, bool) {
    connected_to(GOOGLE_CALENDAR, address)
}

/// The account of this address, whose data source is this one, Connected.
fn connected_to(source: &str, address: &str) -> (String, bool) {
    (format!("{address} ({source})"), true)
}

fn disconnected(address: &str) -> (String, bool) {
    (format!("{address} ({})", GOOGLE_CALENDAR), false)
}

/// 5 minutes pass since the last check, which ran at 10:00:00.
fn pass_5_minutes(bench: &Bench) {
    bench.local_time.set(time(10, 5, 0));
    mock_elapsed_time(Duration::from_secs(5 * 60));
}

/// The local time reaches this one, without a check.
fn reach(bench: &Bench, local_time: SYSTEMTIME) {
    bench.local_time.set(local_time);
    mock_elapsed_time(Duration::from_secs(1));
}

#[test]
fn t1_an_accepted_sign_in_adds_the_account() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();
    assert!(accounts(&island).is_empty());

    bench.provide_calendar(GOOGLE_CALENDAR, SourceEvent::Accepted(new_sign_in(ADA)));

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, GOOGLE_CALENDAR, ADA), [new_sign_in(ADA)]);
}

#[test]
fn t2_the_accounts_of_the_kept_sign_ins_are_connected() {
    let bench = bench_with_sign_ins(&[
        (OUTLOOK_CALENDAR, microsoft_sign_in(BOB)),
        (GOOGLE_CALENDAR, sign_in(ADA)),
    ]);

    let island = bench.start().unwrap();

    assert_eq!(
        accounts(&island),
        [connected_to(OUTLOOK_CALENDAR, BOB), connected(ADA)]
    );
    assert_eq!(
        labels(&controls(&island)),
        [
            "Remove bob@example.com (Outlook Calendar)",
            "Remove ada@example.com (Google Calendar)",
            "Add a Google account",
            "Add an Outlook account"
        ]
    );
}

#[test]
fn t3_a_refusal_disconnects_the_account() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert_eq!(accounts(&island), [connected(ADA)]);

    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));

    assert_eq!(accounts(&island), [disconnected(ADA)]);
    assert_eq!(
        event_items(&island),
        [item(SIGN_IN_AGAIN, "", ADA, ItemColor::Red)]
    );
}

#[test]
fn t4_an_accepted_sign_in_connects_the_disconnected_account() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));
    assert_eq!(accounts(&island), [disconnected(ADA)]);

    bench.provide_calendar(GOOGLE_CALENDAR, SourceEvent::Accepted(new_sign_in(ADA)));

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, GOOGLE_CALENDAR, ADA), [new_sign_in(ADA)]);
    assert!(event_items(&island).is_empty());
}

#[test]
fn t5_the_button_removes_a_connected_account() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert_eq!(accounts(&island), [connected(ADA)]);

    click_button(&island, "Remove ada@example.com (Google Calendar)");

    assert!(accounts(&island).is_empty());
    assert!(kept(&bench, GOOGLE_CALENDAR, ADA).is_empty());
    assert_eq!(
        labels(&controls(&island)),
        ["Add a Google account", "Add an Outlook account"]
    );
}

#[test]
fn t6_the_button_removes_a_disconnected_account() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));
    assert_eq!(accounts(&island), [disconnected(ADA)]);

    click_button(&island, "Remove ada@example.com (Google Calendar)");

    assert!(accounts(&island).is_empty());
    assert!(kept(&bench, GOOGLE_CALENDAR, ADA).is_empty());
    assert!(calendar_tab(&island).is_none());
}

#[test]
fn t7_add_a_google_account_opens_the_sign_in_page() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();

    click_button(&island, "Add a Google account");

    assert_eq!(
        *bench.opened.borrow(),
        [sign_in_page(GOOGLE_CALENDAR, None)]
    );
}

#[test]
fn t8_a_declined_sign_in_changes_nothing() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    click_button(&island, "Add a Google account");
    let kept_sign_ins = bench.kept_sign_ins.borrow().clone();

    bench.provide_calendar(GOOGLE_CALENDAR, SourceEvent::Declined);

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(*bench.kept_sign_ins.borrow(), kept_sign_ins);
}

#[test]
fn t9_without_account_there_are_only_the_buttons_that_add_one_and_no_tab() {
    let bench = bench_with(&[]);

    let island = bench.start().unwrap();

    assert_eq!(
        labels(&controls(&island)),
        ["Add a Google account", "Add an Outlook account"]
    );
    assert!(calendar_tab(&island).is_none());
}

#[test]
fn t10_a_click_on_a_disconnected_account_opens_its_sign_in_page() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));
    open_calendar(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(
        *bench.opened.borrow(),
        [sign_in_page(GOOGLE_CALENDAR, Some(ADA))]
    );
}

#[test]
fn t49_add_an_outlook_account_opens_the_sign_in_window() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();

    click_button(&island, "Add an Outlook account");

    assert_eq!(*bench.sign_in_windows.borrow(), [(OUTLOOK_CALENDAR, None)]);
}

#[test]
fn t50_a_click_on_a_disconnected_account_of_outlook_opens_the_sign_in_window() {
    let bench = bench_with_sign_ins(&[(OUTLOOK_CALENDAR, microsoft_sign_in(ADA))]);
    let island = bench.start().unwrap();
    bench.refuse_calendar(OUTLOOK_CALENDAR, microsoft_sign_in(ADA));
    open_calendar(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(
        *bench.sign_in_windows.borrow(),
        [(OUTLOOK_CALENDAR, Some(ADA.into()))]
    );
}

/// The kept sign-ins of the two accounts `ADA`: the one of Google Calendar, then
/// the one of Outlook Calendar.
fn sign_ins_of_ada() -> [(&'static str, SignIn); 2] {
    [
        (GOOGLE_CALENDAR, sign_in(ADA)),
        (OUTLOOK_CALENDAR, microsoft_sign_in(ADA)),
    ]
}

#[test]
fn l4_the_same_address_in_two_data_sources_is_two_accounts() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    let kept_by_google = bench.kept(GOOGLE_CALENDAR, ADA);

    bench.provide_calendar(
        OUTLOOK_CALENDAR,
        SourceEvent::Accepted(microsoft_sign_in(ADA)),
    );

    assert_eq!(
        accounts(&island),
        [connected(ADA), connected_to(OUTLOOK_CALENDAR, ADA)]
    );
    assert_eq!(bench.kept(GOOGLE_CALENDAR, ADA), kept_by_google);
    assert_eq!(
        kept(&bench, OUTLOOK_CALENDAR, ADA),
        [microsoft_sign_in(ADA)]
    );
}

#[test]
fn l5_the_button_removes_the_account_of_its_data_source_only() {
    let bench = bench_with_sign_ins(&sign_ins_of_ada());
    let island = bench.start().unwrap();
    assert_eq!(
        accounts(&island),
        [connected(ADA), connected_to(OUTLOOK_CALENDAR, ADA)]
    );
    let kept_by_outlook = bench.kept(OUTLOOK_CALENDAR, ADA);

    click_button(&island, "Remove ada@example.com (Google Calendar)");

    assert_eq!(accounts(&island), [connected_to(OUTLOOK_CALENDAR, ADA)]);
    assert!(kept(&bench, GOOGLE_CALENDAR, ADA).is_empty());
    assert_eq!(bench.kept(OUTLOOK_CALENDAR, ADA), kept_by_outlook);
}

#[test]
fn t11_the_next_events_are_displayed_when_the_application_starts() {
    let (_bench, island) = started(&[ADA, BOB], &[1, 2, 3, 4, 5, 6], time(10, 0, 0));

    let icons = calendar_tab(&island)
        .expect("the panel has the tab")
        .query_descendants()
        .match_id("TabItem::tab-icon")
        .find_all();
    assert_eq!(icons.len(), 1);
    assert_eq!(
        event_items(&island),
        [
            item("Meeting", "now", "Work", ItemColor::Green),
            item("Dentist", "in 15 min", "Personal", ItemColor::Blue),
            item("Review", "in 1 h 30 min", "Work", ItemColor::Green),
            item("Tennis lesson", "in 6 h", "Tennis club", ItemColor::Red),
            item("School", "tomorrow", "Personal", ItemColor::Blue),
        ]
    );
}

#[test]
fn t12_a_later_event_is_in_a_number_of_days() {
    let (_bench, island) = started(&[ADA], &[6], time(10, 0, 0));

    let items = event_items(&island);
    assert_eq!(items.len(), 1);
    assert_eq!(
        (&*items[0].0, &*items[0].1),
        ("General meeting", "in 12 days")
    );
}

#[test]
fn t13_a_check_runs_after_5_minutes() {
    let (bench, island) = started(&[ADA, BOB], &[2, 3, 4, 5, 6], time(10, 0, 0));
    assert_eq!(titles(&island), titles_of(&[2, 3, 4, 5, 6]));
    set_events(&bench, &[1, 2, 3, 4, 5, 6]);

    pass_5_minutes(&bench);

    assert_eq!(titles(&island), titles_of(&[1, 2, 3, 4, 5]));
}

#[test]
fn t14_an_event_that_ends_is_no_longer_displayed() {
    let (bench, island) = started(&[ADA, BOB], &[1, 2, 3, 4, 5, 6], time(10, 29, 59));
    assert_eq!(titles(&island), titles_of(&[1, 2, 3, 4, 5]));

    reach(&bench, time(10, 30, 0));

    assert_eq!(titles(&island), titles_of(&[2, 3, 4, 5, 6]));
    assert_eq!(event_items(&island)[1].1, "in 1 h");
}

#[test]
fn t15_an_event_that_starts_is_now() {
    let (bench, island) = started(&[ADA], &[2], time(10, 14, 59));
    assert_eq!(event_items(&island)[0].1, "in 1 min");

    reach(&bench, time(10, 15, 0));

    assert_eq!(titles(&island), titles_of(&[2]));
    assert_eq!(event_items(&island)[0].1, "now");
}

#[test]
fn t16_the_events_of_a_removed_account_are_no_longer_displayed() {
    let (_bench, island) = started(&[ADA, BOB], &[1, 2], time(10, 0, 0));
    assert_eq!(titles(&island), titles_of(&[1, 2]));

    click_button(&island, "Remove ada@example.com (Google Calendar)");

    assert_eq!(titles(&island), titles_of(&[1]));
}

#[test]
fn t17_the_events_of_a_disconnected_account_are_no_longer_displayed() {
    let (bench, island) = started(&[ADA, BOB], &[1, 2], time(10, 0, 0));
    assert_eq!(titles(&island), titles_of(&[1, 2]));

    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));

    let items = event_items(&island);
    assert_eq!(items.len(), 2);
    assert_eq!((&*items[0].0, &*items[0].2), (SIGN_IN_AGAIN, ADA));
    assert_eq!(items[1].0, "Meeting");
}

#[test]
fn t18_a_check_runs_when_an_account_becomes_connected() {
    let (bench, island) = started(&[], &[2], time(10, 0, 0));
    assert!(accounts(&island).is_empty());

    bench.provide_calendar(GOOGLE_CALENDAR, SourceEvent::Accepted(new_sign_in(ADA)));

    assert_eq!(titles(&island), titles_of(&[2]));
}

#[test]
fn t19_a_check_runs_when_the_computer_resumes_from_sleep() {
    let (bench, island) = started(&[ADA], &[], time(10, 0, 0));
    assert!(event_items(&island).is_empty());
    set_events(&bench, &[2]);

    bench.resume_from_sleep();

    assert_eq!(titles(&island), titles_of(&[2]));
}

#[test]
fn t20_a_check_runs_when_the_network_returns() {
    let (bench, island) = started(&[ADA], &[], time(10, 0, 0));
    assert!(event_items(&island).is_empty());
    set_events(&bench, &[2]);

    bench.return_network();

    assert_eq!(titles(&island), titles_of(&[2]));
}

#[test]
fn t21_the_events_are_kept_when_the_check_fails() {
    let (bench, island) = started(&[ADA], &[2], time(10, 0, 0));
    assert_eq!(titles(&island), titles_of(&[2]));
    bench.source_answers.set(false);

    pass_5_minutes(&bench);

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(titles(&island), titles_of(&[2]));
}

#[test]
fn t22_a_click_on_an_event_opens_its_link() {
    let (bench, island) = started(&[ADA], &[2], time(10, 0, 0));
    open_calendar(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), ["https://example.com/2"]);
}

#[test]
fn t23_the_excluded_events_are_not_displayed() {
    let bench = bench_with(&[ADA]);
    let event = |title| meeting(title, march(2, 14, 0), march(2, 15, 0));
    set_personal_events(
        &bench,
        vec![
            Event {
                when: When::AllDay {
                    start: NaiveDate::from_ymd_opt(2026, 3, 3).unwrap(),
                    end: NaiveDate::from_ymd_opt(2026, 3, 4).unwrap(),
                },
                ..event("Holiday")
            },
            Event {
                status: Status::Cancelled,
                ..event("Cancelled")
            },
            Event {
                answer: Some(Answer::Declined),
                ..event("Declined")
            },
            Event {
                kind: Kind::WorkingLocation,
                ..event("Office")
            },
            Event {
                kind: Kind::OutOfOffice,
                ..event("Away")
            },
            Event {
                kind: Kind::FocusTime,
                ..event("Focus")
            },
            Event {
                answer: Some(Answer::Tentative),
                ..event("Maybe")
            },
        ],
    );

    let island = bench.start().unwrap();

    assert_eq!(titles(&island), ["Maybe"]);
}

#[test]
fn t24_an_event_without_title_is_displayed() {
    let bench = bench_with(&[ADA]);
    let event = Event {
        title: None,
        ..meeting("", march(2, 14, 0), march(2, 15, 0))
    };
    set_personal_events(&bench, vec![event]);

    let island = bench.start().unwrap();

    assert_eq!(titles(&island), ["No title"]);
}

/// The title and the message of the notification, while it is Displayed.
fn notification(bench: &Bench) -> Option<(String, String)> {
    let notification = bench.notification();
    if !notification.window().is_visible() {
        return None;
    }
    let texts = ElementQuery::from_root(&notification)
        .match_accessible_role(AccessibleRole::Text)
        .find_all();
    let [title, message] = labels(&texts).try_into().unwrap();
    Some((title, message))
}

fn announcing(title: &str, message: &str) -> Option<(String, String)> {
    Some((title.into(), message.into()))
}

/// Clicks this element of the notification.
fn click_notification(bench: &Bench, element: &str) {
    let id = format!("Notification::{element}");
    ElementHandle::find_by_element_id(&bench.notification(), &id)
        .next()
        .expect("the notification has the element")
        .mock_single_click(PointerEventButton::Left);
}

/// Clicks the close button of the notification, until the closing ends.
fn close_notification(bench: &Bench) {
    click_notification(bench, "close-button");
    mock_elapsed_time(Duration::from_millis(150));
}

/// The application started, then the notification Displayed by the reminder of
/// E2, the announced event.
fn started_announcing_e2() -> (Rc<Bench>, IslandWindow) {
    let (bench, island) = started(&[ADA, BOB], &[2], time(10, 4, 59));
    reach(&bench, time(10, 5, 0));
    assert!(notification(&bench).is_some());
    (bench, island)
}

#[test]
fn t25_a_reminder_displays_the_notification() {
    let (bench, _island) = started(&[ADA, BOB], &[2], time(10, 4, 59));
    assert_eq!(notification(&bench), None);

    reach(&bench, time(10, 5, 0));

    assert_eq!(notification(&bench), announcing("Dentist", "in 10 min"));
}

#[test]
fn t26_each_reminder_displays_the_notification() {
    let (bench, _island) = started(&[ADA, BOB], &[3], time(10, 29, 59));
    reach(&bench, time(10, 30, 0));
    assert_eq!(notification(&bench), announcing("Review", "in 1 h"));
    close_notification(&bench);
    reach(&bench, time(11, 19, 59));
    assert_eq!(notification(&bench), None);

    reach(&bench, time(11, 20, 0));

    assert_eq!(notification(&bench), announcing("Review", "in 10 min"));
}

#[test]
fn t27_the_close_button_closes_the_notification() {
    let (bench, _island) = started_announcing_e2();

    close_notification(&bench);

    assert_eq!(notification(&bench), None);
    assert!(bench.opened.borrow().is_empty());
}

#[test]
fn t28_a_click_on_the_notification_opens_the_announced_event() {
    let (bench, _island) = started_announcing_e2();

    click_notification(&bench, "area");

    assert_eq!(*bench.opened.borrow(), ["https://example.com/2"]);
}

#[test]
fn t29_the_counter_displays_the_total_when_the_application_starts() {
    let (_bench, island) = started(&[ADA, BOB], &[1, 2, 3, 4, 5, 6], time(10, 0, 0));

    assert_eq!(counters(&island), ["1"]);
}

#[test]
fn t30_an_event_is_current_from_its_first_reminder() {
    let (bench, island) = started(&[BOB], &[3], time(10, 29, 59));
    assert!(counters(&island).is_empty());

    reach(&bench, time(10, 30, 0));

    assert_eq!(counters(&island), ["1"]);
}

#[test]
fn t31_an_event_without_reminder_is_current_from_its_start() {
    let (bench, island) = started(&[ADA], &[4], time(15, 59, 59));
    assert!(counters(&island).is_empty());

    reach(&bench, time(16, 0, 0));

    assert_eq!(counters(&island), ["1"]);
}

#[test]
fn t32_the_counter_displays_the_total_of_the_accounts() {
    let (bench, island) = started(&[ADA, BOB], &[1, 2], time(10, 4, 59));
    assert_eq!(counters(&island), ["1"]);

    reach(&bench, time(10, 5, 0));

    assert_eq!(counters(&island), ["2"]);
}

#[test]
fn t33_the_counter_is_none_when_the_total_becomes_0() {
    let (bench, island) = started(&[BOB], &[1], time(10, 29, 59));
    assert_eq!(counters(&island), ["1"]);

    reach(&bench, time(10, 30, 0));

    assert!(counters(&island).is_empty());
}

/// The home blocks with the title `Calendar` of the tab `Home`.
fn home_blocks(island: &IslandWindow) -> Vec<ElementHandle> {
    open_home(island);
    ElementQuery::from_root(island)
        .match_inherits("HomeBlock")
        .find_all()
        .into_iter()
        .filter(|block| labels(&with_id(block, "HomeBlock::title-text")) == ["Calendar"])
        .collect()
}

fn with_id(block: &ElementHandle, id: &str) -> Vec<ElementHandle> {
    block.query_descendants().match_id(id).find_all()
}

#[test]
fn t34_the_first_account_displays_the_home_block() {
    let (bench, island) = started(&[], &[], time(10, 0, 0));
    assert!(home_blocks(&island).is_empty());

    bench.provide_calendar(GOOGLE_CALENDAR, SourceEvent::Accepted(new_sign_in(ADA)));

    let blocks = home_blocks(&island);
    assert_eq!(blocks.len(), 1);
    assert_eq!(with_id(&blocks[0], "HomeBlock::block-icon").len(), 1);
    assert_eq!(
        labels(&with_id(&blocks[0], "HomeBlock::empty-text")),
        ["No event"]
    );
    assert!(home_items(&island).is_empty());
}

#[test]
fn t35_the_home_block_contains_the_first_three_event_items() {
    let (_bench, island) = started(&[ADA, BOB], &[1, 2, 3, 4], time(10, 0, 0));

    assert_eq!(home_blocks(&island).len(), 1);
    assert_eq!(
        home_items(&island),
        [
            item("Meeting", "now", "Work", ItemColor::Green),
            item("Dentist", "in 15 min", "Personal", ItemColor::Blue),
            item("Review", "in 1 h 30 min", "Work", ItemColor::Green),
        ]
    );
}

#[test]
fn t36_the_home_block_contains_the_disconnected_account_first() {
    let (bench, island) = started(&[ADA, BOB], &[1, 2], time(10, 0, 0));
    assert_eq!(titles(&island), titles_of(&[1, 2]));

    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));

    let items = home_items(&island);
    assert_eq!(items.len(), 2);
    assert_eq!((&*items[0].0, &*items[0].2), (SIGN_IN_AGAIN, ADA));
    assert_eq!(items[1].0, "Meeting");
}

#[test]
fn t37_a_click_on_an_event_of_the_home_block_opens_its_link() {
    let (bench, island) = started(&[ADA], &[2], time(10, 0, 0));
    open_home(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), ["https://example.com/2"]);
}

#[test]
fn t38_a_click_on_a_disconnected_account_of_the_home_block_opens_its_sign_in_page() {
    let (bench, island) = started(&[ADA], &[], time(10, 0, 0));
    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));
    open_home(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(
        *bench.opened.borrow(),
        [sign_in_page(GOOGLE_CALENDAR, Some(ADA))]
    );
}

#[test]
fn t39_the_home_block_is_none_without_account() {
    let (_bench, island) = started(&[ADA], &[], time(10, 0, 0));
    assert_eq!(home_blocks(&island).len(), 1);

    click_button(&island, "Remove ada@example.com (Google Calendar)");

    assert!(home_blocks(&island).is_empty());
}

/// The settings file in which `Personal` is Unwatched.
const PERSONAL_UNWATCHED: &str = r#"{"unwatched-calendars": {"ada@example.com": ["c1"]}}"#;

/// The titles and the colors of the event items of the tab `Calendar`.
fn colored_titles(island: &IslandWindow) -> Vec<(String, ItemColor)> {
    event_items(island)
        .into_iter()
        .map(|item| (item.0, item.3))
        .collect()
}

/// The event of this number, in this color.
fn colored(number: usize, color: ItemColor) -> (String, ItemColor) {
    (TITLES[number - 1].into(), color)
}

#[test]
fn t40_the_calendars_are_watched_without_kept_choice() {
    let (_bench, island) = started_on(r#"{"theme": "auto"}"#, &[ADA, BOB], &[], time(10, 0, 0));

    assert_eq!(
        labels(&controls(&island)),
        [
            "Remove ada@example.com (Google Calendar)",
            "Personal",
            "Tennis club",
            "Remove bob@example.com (Google Calendar)",
            "Work",
            "Add a Google account",
            "Add an Outlook account"
        ]
    );
    assert_eq!(
        calendar_switches(&island),
        [on("Personal"), on("Tennis club"), on("Work")]
    );
}

#[test]
fn t41_the_calendars_of_the_kept_choices_are_unwatched() {
    let (_bench, island) = started_on(PERSONAL_UNWATCHED, &[ADA, BOB], &[1, 2, 4], time(10, 0, 0));

    assert_eq!(
        calendar_switches(&island),
        [off("Personal"), on("Tennis club"), on("Work")]
    );
    assert_eq!(
        colored_titles(&island),
        [colored(1, ItemColor::Red), colored(4, ItemColor::Blue)]
    );
}

#[test]
fn t42_a_switch_turned_off_makes_the_calendar_unwatched() {
    let (bench, island) = started(&[ADA, BOB], &[1, 2, 4], time(10, 0, 0));
    assert_eq!(titles(&island), titles_of(&[1, 2, 4]));

    click_calendar(&island, "Personal");

    assert!(!switch_is_on(&island, "Personal"));
    assert_eq!(
        colored_titles(&island),
        [colored(1, ItemColor::Red), colored(4, ItemColor::Blue)]
    );
    assert_eq!(
        bench.saved_settings()["unwatched-calendars"],
        json!({"ada@example.com": ["c1"]})
    );
}

#[test]
fn t43_a_switch_turned_on_makes_the_calendar_watched() {
    let (bench, island) = started_on(PERSONAL_UNWATCHED, &[ADA, BOB], &[1, 2, 4], time(10, 0, 0));
    assert_eq!(titles(&island), titles_of(&[1, 4]));

    click_calendar(&island, "Personal");

    assert!(switch_is_on(&island, "Personal"));
    assert_eq!(
        colored_titles(&island),
        [
            colored(1, ItemColor::Green),
            colored(2, ItemColor::Blue),
            colored(4, ItemColor::Red),
        ]
    );
    assert_eq!(bench.saved_settings()["unwatched-calendars"], json!({}));
}

#[test]
fn t44_a_calendar_that_is_no_longer_known_has_no_switch() {
    let (bench, island) = started(&[ADA], &[], time(10, 0, 0));
    assert_eq!(
        calendar_switches(&island),
        [on("Personal"), on("Tennis club")]
    );
    bench
        .calendars
        .borrow_mut()
        .retain(|(.., calendar)| calendar.name != "Tennis club");

    pass_5_minutes(&bench);

    assert_eq!(calendar_switches(&island), [on("Personal")]);
}

#[test]
fn t45_the_kept_choices_of_a_disconnected_account_are_kept() {
    let (bench, island) = started_on(PERSONAL_UNWATCHED, &[ADA], &[], time(10, 0, 0));
    assert_eq!(
        calendar_switches(&island),
        [off("Personal"), on("Tennis club")]
    );

    bench.refuse_calendar(GOOGLE_CALENDAR, sign_in(ADA));

    assert!(calendar_switches(&island).is_empty());
    assert_eq!(
        bench.saved_settings()["unwatched-calendars"],
        json!({"ada@example.com": ["c1"]})
    );
}

#[test]
fn t46_the_kept_choices_of_a_removed_account_are_removed() {
    let (bench, island) = started_on(
        r#"{"unwatched-calendars": {"ada@example.com": ["c1"], "bob@example.com": ["c3"]}}"#,
        &[ADA, BOB],
        &[],
        time(10, 0, 0),
    );
    assert_eq!(
        calendar_switches(&island),
        [off("Personal"), on("Tennis club"), off("Work")]
    );

    click_button(&island, "Remove ada@example.com (Google Calendar)");

    assert_eq!(
        bench.saved_settings()["unwatched-calendars"],
        json!({"bob@example.com": ["c3"]})
    );
}

#[test]
fn t47_a_change_of_the_options_keeps_the_kept_choices() {
    let (bench, island) = started_on(PERSONAL_UNWATCHED, &[ADA], &[], time(10, 0, 0));
    open_options(&island);

    select_item(&island, "Dark");

    let settings = bench.saved_settings();
    assert_eq!(settings["theme"], "dark");
    assert_eq!(
        settings["unwatched-calendars"],
        json!({"ada@example.com": ["c1"]})
    );
}

#[test]
fn t48_an_event_of_an_unwatched_calendar_is_not_announced() {
    let (bench, island) = started_on(PERSONAL_UNWATCHED, &[ADA], &[2], time(10, 4, 59));

    reach(&bench, time(10, 5, 0));

    assert_eq!(notification(&bench), None);
    assert!(counters(&island).is_empty());
    assert_eq!(home_blocks(&island).len(), 1);
    assert!(home_items(&island).is_empty());
}

#[test]
fn l1_the_calendars_are_watched_without_settings_file() {
    let (bench, island) = started(&[ADA], &[], time(10, 0, 0));

    assert!(!bench.settings_file.exists());
    assert_eq!(
        calendar_switches(&island),
        [on("Personal"), on("Tennis club")]
    );
}

#[test]
fn l2_the_calendars_are_watched_when_the_kept_choices_have_another_form() {
    let (_bench, island) = started_on(
        r#"{"unwatched-calendars": "no"}"#,
        &[ADA],
        &[],
        time(10, 0, 0),
    );

    assert_eq!(
        calendar_switches(&island),
        [on("Personal"), on("Tennis club")]
    );
}

#[test]
fn l3_the_choice_is_kept_when_the_settings_file_cannot_be_written() {
    let (bench, island) = started_on(r#"{"theme": "auto"}"#, &[ADA], &[2, 4], time(10, 0, 0));
    // While this handle is open, Windows only lets the file be read.
    let _handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&bench.settings_file)
        .unwrap();
    assert_eq!(titles(&island), titles_of(&[2, 4]));
    open_options(&island);
    let texts = displayed_texts(&island);

    click_switch(&island, "Personal");

    assert_eq!(bench.saved_settings(), json!({"theme": "auto"}));
    assert!(!switch_is_on(&island, "Personal"));
    // No message: the texts are the same as before.
    assert_eq!(displayed_texts(&island), texts);
    assert_eq!(notification(&bench), None);
    assert_eq!(titles(&island), titles_of(&[4]));
}

#[test]
fn l6_the_kept_choices_tell_the_data_sources_of_the_same_address() {
    let bench = bench_with_sign_ins(&sign_ins_of_ada());
    bench
        .write_settings(r#"{"unwatched-calendars": {"Outlook Calendar:ada@example.com": ["c3"]}}"#);
    let calendar = |id: &str, name: &str| Calendar {
        id: id.into(),
        name: name.into(),
        events: Vec::new(),
    };
    bench.calendars.replace(vec![
        (GOOGLE_CALENDAR, ADA, calendar("c1", "Personal")),
        (OUTLOOK_CALENDAR, ADA, calendar("c3", "Work")),
    ]);

    let island = bench.start().unwrap();
    click_calendar(&island, "Personal");

    assert_eq!(calendar_switches(&island), [off("Personal"), off("Work")]);
    assert_eq!(
        bench.saved_settings()["unwatched-calendars"],
        json!({"ada@example.com": ["c1"], "Outlook Calendar:ada@example.com": ["c3"]})
    );
}
