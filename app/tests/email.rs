//! The tests of `specs/domain/email.md`.

mod bench;

use std::{rc::Rc, time::Duration};

use bench::{
    Bench, Stacked, counters, email_tab, labels, moment, notification_theme, open_email, open_home,
    open_options, panel, sign_in_page, time,
};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
use notch::{
    Access, Authority, EmailDisplay, IslandWindow, ItemColor, KeptSignIn, SignIn,
    email::{Email, Event, GMAIL, OUTLOOK},
};
use slint::{ComponentHandle, Model, platform::PointerEventButton};
use windows::Win32::Foundation::SYSTEMTIME;

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

const SIGN_IN_AGAIN: &str = "Sign in again to see the emails";

/// The local time of the tests is 2 March 2026 10:00:00. The kept sign-ins
/// are the ones of Gmail for these addresses, in the order of the addition.
fn bench_with(addresses: &[&str]) -> Rc<Bench> {
    let kept: Vec<_> = addresses
        .iter()
        .map(|address| (GMAIL, sign_in(address)))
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

/// The emails E1 to E10 of the fixed data, by their number, with the address of
/// their mailbox.
fn email(number: u16) -> (&'static str, Email) {
    let (mailbox, subject, name, address, received) = match number {
        1 => (
            ADA,
            "Lunch",
            Some("Marie Dupont"),
            "marie@example.com",
            (3, 2, 9, 5, 30),
        ),
        2 => (
            BOB,
            "Invoice",
            None,
            "billing@example.com",
            (3, 2, 8, 30, 0),
        ),
        3 => (
            ADA,
            "Minutes",
            Some("Paul Martin"),
            "paul@example.com",
            (3, 1, 18, 0, 0),
        ),
        4 => (
            ADA,
            "Report",
            Some("Paul Martin"),
            "paul@example.com",
            (2, 28, 12, 0, 0),
        ),
        5 => (
            ADA,
            "Planning",
            Some("Paul Martin"),
            "paul@example.com",
            (2, 27, 12, 0, 0),
        ),
        6 => (
            ADA,
            "Reminder",
            Some("Tennis club"),
            "club@example.com",
            (2, 26, 12, 0, 0),
        ),
        7 => (
            ADA,
            "Contract",
            Some("Paul Martin"),
            "paul@example.com",
            (3, 2, 9, 59, 20),
        ),
        8 => (
            ADA,
            "Meeting",
            Some("Marie Dupont"),
            "marie@example.com",
            (3, 2, 9, 59, 30),
        ),
        9 => (BOB, "Delivery", None, "shop@example.com", (3, 2, 9, 59, 40)),
        10 => (
            ADA,
            "Receipt",
            Some("Tennis club"),
            "club@example.com",
            (3, 2, 9, 59, 0),
        ),
        _ => panic!("no email has the number {number}"),
    };
    let (month, day, hour, minute, second) = received;
    let received = SYSTEMTIME {
        wYear: 2026,
        wMonth: month,
        wDay: day,
        wHour: hour,
        wMinute: minute,
        wSecond: second,
        ..Default::default()
    };
    let email = Email {
        subject: subject.into(),
        sender_name: name.map(Into::into),
        sender_address: address.into(),
        received: moment(received),
        link: format!("https://example.com/{number}"),
    };
    (mailbox, email)
}

fn set_emails(bench: &Bench, numbers: &[u16]) {
    bench
        .emails
        .replace(numbers.iter().map(|number| email(*number)).collect());
}

/// An email item: its subject, its date, its sender, its mailbox and its color.
type Item = (String, String, String, String, ItemColor);

fn item(subject: &str, date: &str, sender: &str, mailbox: &str, color: ItemColor) -> Item {
    (
        subject.into(),
        date.into(),
        sender.into(),
        mailbox.into(),
        color,
    )
}

/// The email items of the tab `Email`, from left to right, then from top to
/// bottom.
fn email_items(island: &IslandWindow) -> Vec<Item> {
    open_email(island);
    displayed_items(island, usize::MAX)
}

/// The email items of the home block, from top to bottom.
fn home_items(island: &IslandWindow) -> Vec<Item> {
    open_home(island);
    displayed_items(island, 3)
}

/// The email items of the selected tab, which displays at most `limit` of them.
fn displayed_items(island: &IslandWindow, limit: usize) -> Vec<Item> {
    let texts = |name: &str| -> Vec<String> {
        ElementHandle::find_by_element_id(island, &format!("EmailItem::{name}-text"))
            .map(|text| text.accessible_label().unwrap_or_default().into())
            .collect()
    };
    let (subjects, dates) = (texts("subject"), texts("date"));
    let (senders, mailboxes) = (texts("sender"), texts("mailbox"));
    let places: Vec<_> = areas(island)
        .iter()
        .map(|area| (area.absolute_position().y, area.absolute_position().x))
        .collect();
    assert!(
        places.is_sorted(),
        "the items are found from left to right, then from top to bottom"
    );
    // The test bench does not give the color of an element: it comes from what
    // the email items receive.
    let display = island.global::<EmailDisplay>();
    let disconnected = display.get_disconnected_mailboxes();
    let emails = display.get_emails();
    let colors: Vec<_> = disconnected
        .iter()
        .map(|mailbox| mailbox.item_color)
        .chain(emails.iter().map(|email| email.item_color))
        .take(limit)
        .collect();
    assert_eq!(subjects.len(), colors.len());
    (0..subjects.len())
        .map(|i| {
            item(
                &subjects[i],
                &dates[i],
                &senders[i],
                &mailboxes[i],
                colors[i],
            )
        })
        .collect()
}

fn subjects(island: &IslandWindow) -> Vec<String> {
    email_items(island).into_iter().map(|item| item.0).collect()
}

/// The clickable areas of the email items.
fn areas(island: &IslandWindow) -> Vec<ElementHandle> {
    ElementHandle::find_by_element_id(island, "EmailItem::area").collect()
}

/// The buttons of the group box `Email` of the options.
fn buttons(island: &IslandWindow) -> Vec<ElementHandle> {
    open_options(island);
    let group_boxes = panel(island)
        .unwrap()
        .query_descendants()
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    group_boxes
        .iter()
        .find(|group_box| group_box.accessible_label().unwrap() == "Email")
        .expect("the options contain the group box")
        .query_descendants()
        .match_accessible_role(AccessibleRole::Button)
        .find_all()
}

fn click_button(island: &IslandWindow, text: &str) {
    buttons(island)
        .iter()
        .find(|button| button.accessible_label().unwrap() == text)
        .expect("the group box contains the button")
        .mock_single_click(PointerEventButton::Left);
}

/// The mailboxes, in their order, each one with whether it is Connected.
fn mailboxes(island: &IslandWindow) -> Vec<(String, bool)> {
    // Without any mailbox, the panel has no tab `Email`.
    let disconnected: Vec<_> = email_tab(island)
        .map(|_| email_items(island))
        .unwrap_or_default()
        .into_iter()
        .filter(|item| item.0 == SIGN_IN_AGAIN)
        .map(|item| item.3)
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
    connected_to(GMAIL, address)
}

/// The mailbox of this address, whose data source is this one, Connected.
fn connected_to(source: &str, address: &str) -> (String, bool) {
    (format!("{address} ({source})"), true)
}

fn disconnected(address: &str) -> (String, bool) {
    (format!("{address} ({})", GMAIL), false)
}

fn pass_15_seconds() {
    mock_elapsed_time(Duration::from_secs(15));
}

#[test]
fn t1_an_accepted_sign_in_adds_the_mailbox() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();
    assert!(mailboxes(&island).is_empty());

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, GMAIL, ADA), [new_sign_in(ADA)]);
}

#[test]
fn t2_the_mailboxes_of_the_kept_sign_ins_are_connected() {
    let bench = bench_with_sign_ins(&[(OUTLOOK, microsoft_sign_in(BOB)), (GMAIL, sign_in(ADA))]);

    let island = bench.start().unwrap();

    assert_eq!(
        mailboxes(&island),
        [connected_to(OUTLOOK, BOB), connected(ADA)]
    );
    assert_eq!(
        labels(&buttons(&island)),
        [
            "Remove bob@example.com (Outlook)",
            "Remove ada@example.com (Gmail)",
            "Add a Gmail account",
            "Add an Outlook account"
        ]
    );
}

#[test]
fn t3_a_refusal_disconnects_the_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert_eq!(mailboxes(&island), [connected(ADA)]);

    bench.refuse(GMAIL, sign_in(ADA));

    assert_eq!(mailboxes(&island), [disconnected(ADA)]);
    assert_eq!(
        email_items(&island),
        [item(SIGN_IN_AGAIN, "", "", ADA, ItemColor::Blue)]
    );
}

#[test]
fn t4_an_accepted_sign_in_connects_the_disconnected_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.refuse(GMAIL, sign_in(ADA));
    assert_eq!(mailboxes(&island), [disconnected(ADA)]);

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, GMAIL, ADA), [new_sign_in(ADA)]);
    assert!(email_items(&island).is_empty());
}

#[test]
fn t5_the_button_removes_a_connected_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert_eq!(mailboxes(&island), [connected(ADA)]);

    click_button(&island, "Remove ada@example.com (Gmail)");

    assert!(mailboxes(&island).is_empty());
    assert!(kept(&bench, GMAIL, ADA).is_empty());
    assert_eq!(
        labels(&buttons(&island)),
        ["Add a Gmail account", "Add an Outlook account"]
    );
}

#[test]
fn t6_the_button_removes_a_disconnected_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.refuse(GMAIL, sign_in(ADA));
    assert_eq!(mailboxes(&island), [disconnected(ADA)]);

    click_button(&island, "Remove ada@example.com (Gmail)");

    assert!(mailboxes(&island).is_empty());
    assert!(kept(&bench, GMAIL, ADA).is_empty());
    assert!(email_tab(&island).is_none());
}

#[test]
fn t7_add_a_gmail_account_opens_the_sign_in_page() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();

    click_button(&island, "Add a Gmail account");

    assert_eq!(*bench.opened.borrow(), [sign_in_page(GMAIL, None)]);
}

#[test]
fn t8_a_declined_sign_in_changes_nothing() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    click_button(&island, "Add a Gmail account");
    let kept_sign_ins = bench.kept_sign_ins.borrow().clone();

    bench.provide(GMAIL, Event::Declined);

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert_eq!(*bench.kept_sign_ins.borrow(), kept_sign_ins);
}

#[test]
fn t9_the_second_mailbox_is_in_red() {
    let bench = bench_with(&[ADA, BOB]);
    let island = bench.start().unwrap();

    bench.refuse(GMAIL, sign_in(BOB));

    assert_eq!(
        email_items(&island),
        [item(SIGN_IN_AGAIN, "", "", BOB, ItemColor::Red)]
    );
}

#[test]
fn t10_without_mailbox_there_are_only_the_buttons_that_add_one_and_no_tab() {
    let bench = bench_with(&[]);

    let island = bench.start().unwrap();

    assert_eq!(
        labels(&buttons(&island)),
        ["Add a Gmail account", "Add an Outlook account"]
    );
    assert!(email_tab(&island).is_none());
}

#[test]
fn t11_the_disconnected_mailboxes_are_in_the_order_of_the_mailboxes() {
    let bench = bench_with(&[ADA, BOB]);
    let island = bench.start().unwrap();

    bench.refuse(GMAIL, sign_in(BOB));
    bench.refuse(GMAIL, sign_in(ADA));

    let mailboxes: Vec<_> = email_items(&island)
        .into_iter()
        .map(|item| item.3)
        .collect();
    assert_eq!(mailboxes, [ADA, BOB]);
}

#[test]
fn t12_a_click_on_a_disconnected_mailbox_opens_its_sign_in_page() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.refuse(GMAIL, sign_in(ADA));
    open_email(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), [sign_in_page(GMAIL, Some(ADA))]);
}

#[test]
fn t46_add_an_outlook_account_opens_the_sign_in_window() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();

    click_button(&island, "Add an Outlook account");

    assert_eq!(*bench.sign_in_windows.borrow(), [(OUTLOOK, None)]);
}

#[test]
fn t47_a_click_on_a_disconnected_mailbox_of_outlook_opens_the_sign_in_window() {
    let bench = bench_with_sign_ins(&[(OUTLOOK, microsoft_sign_in(ADA))]);
    let island = bench.start().unwrap();
    bench.refuse(OUTLOOK, microsoft_sign_in(ADA));
    open_email(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(
        *bench.sign_in_windows.borrow(),
        [(OUTLOOK, Some(ADA.into()))]
    );
}

#[test]
fn l1_another_sign_in_of_a_mailbox_does_not_change_its_place() {
    let bench = bench_with(&[ADA, BOB]);
    let island = bench.start().unwrap();
    let added = bench.kept(GMAIL, ADA)[0].added;

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    assert_eq!(mailboxes(&island), [connected(ADA), connected(BOB)]);
    assert_eq!(kept(&bench, GMAIL, ADA), [new_sign_in(ADA)]);
    // The place is kept at the next start too.
    assert_eq!(bench.kept(GMAIL, ADA)[0].added, added);
}

#[test]
fn l2_the_sixth_mailbox_is_in_blue_again() {
    let addresses = ["a", "b", "c", "d", "e", "f"].map(|name| format!("{name}@example.com"));
    let bench = bench_with(&addresses.each_ref().map(String::as_str));
    let island = bench.start().unwrap();

    bench.refuse(GMAIL, sign_in("f@example.com"));

    assert_eq!(
        email_items(&island),
        [item(
            SIGN_IN_AGAIN,
            "",
            "",
            "f@example.com",
            ItemColor::Blue
        )]
    );
}

#[test]
fn l9_the_same_address_in_two_data_sources_is_two_mailboxes() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    let kept_by_gmail = bench.kept(GMAIL, ADA);

    bench.provide(OUTLOOK, Event::Accepted(microsoft_sign_in(ADA)));

    assert_eq!(
        mailboxes(&island),
        [connected(ADA), connected_to(OUTLOOK, ADA)]
    );
    assert_eq!(bench.kept(GMAIL, ADA), kept_by_gmail);
    assert_eq!(kept(&bench, OUTLOOK, ADA), [microsoft_sign_in(ADA)]);
}

#[test]
fn l10_the_button_removes_the_mailbox_of_its_data_source_only() {
    let bench = bench_with_sign_ins(&[(GMAIL, sign_in(ADA)), (OUTLOOK, microsoft_sign_in(ADA))]);
    let island = bench.start().unwrap();
    assert_eq!(
        mailboxes(&island),
        [connected(ADA), connected_to(OUTLOOK, ADA)]
    );
    let kept_by_outlook = bench.kept(OUTLOOK, ADA);

    click_button(&island, "Remove ada@example.com (Gmail)");

    assert_eq!(mailboxes(&island), [connected_to(OUTLOOK, ADA)]);
    assert!(kept(&bench, GMAIL, ADA).is_empty());
    assert_eq!(bench.kept(OUTLOOK, ADA), kept_by_outlook);
}

#[test]
fn t13_the_emails_are_displayed_when_the_application_starts() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[1, 2, 3]);

    let island = bench.start().unwrap();

    let icons = email_tab(&island)
        .expect("the panel has the tab")
        .query_descendants()
        .match_id("TabItem::tab-icon")
        .find_all();
    assert_eq!(icons.len(), 1);
    assert_eq!(
        email_items(&island),
        [
            item("Lunch", "09:05", "Marie Dupont", ADA, ItemColor::Blue),
            item(
                "Invoice",
                "08:30",
                "billing@example.com",
                BOB,
                ItemColor::Red
            ),
            item("Minutes", "01/03/2026", "Paul Martin", ADA, ItemColor::Blue),
        ]
    );
}

#[test]
fn t14_a_check_runs_after_15_seconds() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[2, 3, 4, 5, 6]);
    let island = bench.start().unwrap();
    assert_eq!(
        subjects(&island),
        ["Invoice", "Minutes", "Report", "Planning", "Reminder"]
    );
    // The data source provides at most five emails of a mailbox.
    set_emails(&bench, &[1, 2, 3, 4, 5, 6]);

    pass_15_seconds();

    assert_eq!(
        subjects(&island),
        ["Lunch", "Invoice", "Minutes", "Report", "Planning"]
    );
}

#[test]
fn t15_the_emails_of_a_removed_mailbox_are_no_longer_displayed() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[1, 2]);
    let island = bench.start().unwrap();
    assert_eq!(subjects(&island), ["Lunch", "Invoice"]);

    click_button(&island, "Remove ada@example.com (Gmail)");

    assert_eq!(subjects(&island), ["Invoice"]);
}

#[test]
fn t16_the_emails_of_a_disconnected_mailbox_are_no_longer_displayed() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[1, 2]);
    let island = bench.start().unwrap();
    assert_eq!(subjects(&island), ["Lunch", "Invoice"]);

    bench.refuse(GMAIL, sign_in(ADA));

    let items = email_items(&island);
    assert_eq!(items.len(), 2);
    assert_eq!((&*items[0].0, &*items[0].3), (SIGN_IN_AGAIN, ADA));
    assert_eq!((&*items[1].0, &*items[1].3), ("Invoice", BOB));
    // The email is below, in the first column of its own grid.
    let areas = areas(&island);
    let (mailbox, email) = (areas[0].absolute_position(), areas[1].absolute_position());
    assert_eq!((email.x, email.y), (mailbox.x, mailbox.y + 56. + 8.));
}

#[test]
fn t17_a_check_runs_when_a_mailbox_becomes_connected() {
    let bench = bench_with(&[]);
    set_emails(&bench, &[1]);
    let island = bench.start().unwrap();
    assert!(mailboxes(&island).is_empty());

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    assert_eq!(subjects(&island), ["Lunch"]);
}

#[test]
fn t18_a_check_runs_when_the_computer_resumes_from_sleep() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert!(email_items(&island).is_empty());
    set_emails(&bench, &[1]);

    bench.resume_from_sleep();

    assert_eq!(subjects(&island), ["Lunch"]);
}

#[test]
fn t19_a_check_runs_when_the_network_returns() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert!(email_items(&island).is_empty());
    set_emails(&bench, &[1]);

    bench.return_network();

    assert_eq!(subjects(&island), ["Lunch"]);
}

#[test]
fn t20_the_emails_are_kept_when_the_check_fails() {
    let bench = bench_with(&[ADA]);
    set_emails(&bench, &[1]);
    let island = bench.start().unwrap();
    assert_eq!(subjects(&island), ["Lunch"]);
    bench.source_answers.set(false);

    pass_15_seconds();

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert_eq!(subjects(&island), ["Lunch"]);
}

#[test]
fn t21_a_click_on_an_email_opens_its_link() {
    let bench = bench_with(&[ADA]);
    set_emails(&bench, &[1]);
    let island = bench.start().unwrap();
    open_email(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), ["https://example.com/1"]);
}

#[test]
fn t22_the_emails_known_before_the_refusal_are_not_displayed_again() {
    let bench = bench_with(&[ADA]);
    set_emails(&bench, &[1]);
    let island = bench.start().unwrap();
    assert_eq!(subjects(&island), ["Lunch"]);
    bench.refuse(GMAIL, sign_in(ADA));
    assert_eq!(mailboxes(&island), [disconnected(ADA)]);
    bench.source_answers.set(false);

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert!(email_items(&island).is_empty());
}

#[test]
fn l3_an_email_read_in_the_webmail_is_no_longer_displayed() {
    let bench = bench_with(&[ADA]);
    set_emails(&bench, &[1]);
    let island = bench.start().unwrap();
    assert_eq!(subjects(&island), ["Lunch"]);
    set_emails(&bench, &[]);

    pass_15_seconds();

    assert!(email_items(&island).is_empty());
}

/// The application started, `ADA` and `BOB` Connected and their last check
/// succeeded, without known email; the notification is none.
fn started() -> (Rc<Bench>, IslandWindow) {
    let bench = bench_with(&[ADA, BOB]);
    let island = bench.start().unwrap();
    assert_eq!(notification(&bench), None);
    (bench, island)
}

/// The application started, with the email of this number known; the
/// notification that announced it is closed.
fn started_knowing(number: u16) -> (Rc<Bench>, IslandWindow) {
    let (bench, island) = started_announcing(number);
    bench.only_mailbox.set(None);
    close_notification(&bench);
    assert_eq!(notification(&bench), None);
    (bench, island)
}

/// The application started, then the notification Displayed by a check of the
/// mailbox of the email of this number, the announced one.
fn started_announcing(number: u16) -> (Rc<Bench>, IslandWindow) {
    let (bench, island) = started();
    provide_by_check(&bench, number);
    assert!(notification(&bench).is_some());
    (bench, island)
}

/// A check of the mailbox of the email of this number provides this email. No
/// time passes: the notification does not close.
fn provide_by_check(bench: &Bench, number: u16) {
    set_emails(bench, &[number]);
    bench.only_mailbox.set(Some(email(number).0));
    bench.resume_from_sleep();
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

#[test]
fn t23_a_new_email_displays_the_notification() {
    let (bench, _island) = started();
    set_emails(&bench, &[7]);

    pass_15_seconds();

    assert_eq!(notification(&bench), announcing("Paul Martin", "Contract"));
}

#[test]
fn t24_the_notification_displays_the_address_of_a_sender_without_name() {
    let (bench, _island) = started();
    set_emails(&bench, &[9]);

    pass_15_seconds();

    assert_eq!(
        notification(&bench),
        announcing("shop@example.com", "Delivery")
    );
}

#[test]
fn t25_the_close_button_closes_the_notification() {
    let (bench, _island) = started_announcing(7);

    close_notification(&bench);

    assert_eq!(notification(&bench), None);
    assert!(bench.opened.borrow().is_empty());
}

#[test]
fn t26_a_click_on_the_notification_opens_the_announced_email() {
    let (bench, _island) = started_announcing(7);

    click_notification(&bench, "area");

    assert_eq!(*bench.opened.borrow(), ["https://example.com/7"]);
}

#[test]
fn t27_the_notification_announces_the_most_recent_new_email() {
    let (bench, _island) = started();
    set_emails(&bench, &[7, 8]);

    pass_15_seconds();

    assert_eq!(notification(&bench), announcing("Marie Dupont", "Meeting"));
}

#[test]
fn t28_a_more_recent_new_email_replaces_the_announced_one() {
    let (bench, _island) = started_announcing(7);

    provide_by_check(&bench, 9);

    assert_eq!(
        notification(&bench),
        announcing("shop@example.com", "Delivery")
    );
}

#[test]
fn t29_an_older_new_email_does_not_replace_the_announced_one() {
    let (bench, island) = started_announcing(9);

    provide_by_check(&bench, 7);

    // The check has provided the email.
    assert_eq!(subjects(&island), ["Delivery", "Contract"]);
    assert_eq!(
        notification(&bench),
        announcing("shop@example.com", "Delivery")
    );
}

#[test]
fn t30_the_most_recent_email_is_announced_when_the_application_starts() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[1, 2]);

    let _island = bench.start().unwrap();

    assert_eq!(notification(&bench), announcing("Marie Dupont", "Lunch"));
}

#[test]
fn t31_the_notification_is_in_the_chosen_theme() {
    let bench = bench_with(&[ADA, BOB]);
    bench.write_settings(r#"{"theme": "black"}"#);
    let _island = bench.start().unwrap();
    assert_eq!(notification(&bench), None);
    set_emails(&bench, &[7]);

    pass_15_seconds();

    assert!(notification(&bench).is_some());
    assert_eq!(notification_theme(&bench.notification()), "black");
}

#[test]
fn t32_the_notification_stays_in_front_of_the_foreground_window() {
    let (bench, _island) = started_announcing(7);
    bench.order.replace(vec![
        Stacked::Notification,
        Stacked::Island,
        Stacked::Topmost("W"),
    ]);

    bench.bring_to_foreground("W");

    assert_eq!(
        *bench.order.borrow(),
        [
            Stacked::Notification,
            Stacked::Island,
            Stacked::Topmost("W")
        ]
    );
}

#[test]
fn l4_an_email_set_back_to_unread_is_new() {
    let (bench, _island) = started();
    set_emails(&bench, &[3]);

    pass_15_seconds();

    assert_eq!(notification(&bench), announcing("Paul Martin", "Minutes"));
}

#[test]
fn l5_a_known_email_is_not_new() {
    let (bench, _island) = started_knowing(10);

    pass_15_seconds();

    assert_eq!(notification(&bench), None);
}

#[test]
fn l6_an_email_older_than_the_known_one_is_new() {
    let (bench, island) = started_knowing(1);
    set_emails(&bench, &[3]);

    pass_15_seconds();

    assert_eq!(notification(&bench), announcing("Paul Martin", "Minutes"));
    assert_eq!(subjects(&island), ["Minutes"]);
}

#[test]
fn l7_the_emails_of_the_first_check_after_a_sign_in_are_announced() {
    let (bench, island) = started();
    bench.refuse(GMAIL, sign_in(ADA));
    assert_eq!(mailboxes(&island), [disconnected(ADA), connected(BOB)]);
    set_emails(&bench, &[7]);

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    assert_eq!(notification(&bench), announcing("Paul Martin", "Contract"));
    assert_eq!(subjects(&island), ["Contract"]);
}

/// The application started, `ADA` and `BOB` Connected, with the unread counts 3
/// and 4 provided by the last check.
fn started_with_unread_counts() -> (Rc<Bench>, IslandWindow) {
    let bench = bench_with(&[ADA, BOB]);
    bench.unread_counts.replace(vec![(ADA, 3), (BOB, 4)]);
    let island = bench.start().unwrap();
    assert_eq!(counters(&island), ["7"]);
    (bench, island)
}

#[test]
fn t33_the_counter_displays_the_total_when_the_application_starts() {
    let bench = bench_with(&[ADA, BOB]);
    bench.unread_counts.replace(vec![(ADA, 12), (BOB, 7)]);

    let island = bench.start().unwrap();

    assert_eq!(counters(&island), ["19"]);
}

#[test]
fn t34_a_check_changes_the_number_of_the_counter() {
    let (bench, island) = started_with_unread_counts();
    bench.unread_counts.replace(vec![(ADA, 5), (BOB, 4)]);

    pass_15_seconds();

    assert_eq!(counters(&island), ["9"]);
}

#[test]
fn t35_the_counter_is_none_when_the_total_becomes_0() {
    let bench = bench_with(&[ADA]);
    bench.unread_counts.replace(vec![(ADA, 1)]);
    let island = bench.start().unwrap();
    assert_eq!(counters(&island), ["1"]);
    bench.unread_counts.replace(vec![(ADA, 0)]);

    pass_15_seconds();

    assert!(counters(&island).is_empty());
}

#[test]
fn t36_a_disconnected_mailbox_does_not_count() {
    let (bench, island) = started_with_unread_counts();

    bench.refuse(GMAIL, sign_in(ADA));

    assert_eq!(counters(&island), ["4"]);
}

#[test]
fn t37_a_removed_mailbox_does_not_count() {
    let (_bench, island) = started_with_unread_counts();

    click_button(&island, "Remove ada@example.com (Gmail)");

    assert_eq!(counters(&island), ["4"]);
}

#[test]
fn t38_the_unread_count_is_kept_when_the_check_fails() {
    let (bench, island) = started_with_unread_counts();
    bench.only_mailbox.set(Some(BOB));
    bench.unread_counts.replace(vec![(ADA, 3), (BOB, 6)]);

    pass_15_seconds();

    assert_eq!(counters(&island), ["9"]);
}

#[test]
fn t39_the_unread_count_known_before_the_refusal_does_not_count_again() {
    let bench = bench_with(&[ADA]);
    bench.unread_counts.replace(vec![(ADA, 3)]);
    let island = bench.start().unwrap();
    assert_eq!(counters(&island), ["3"]);
    bench.refuse(GMAIL, sign_in(ADA));
    assert_eq!(mailboxes(&island), [disconnected(ADA)]);
    bench.source_answers.set(false);

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    assert!(counters(&island).is_empty());
}

#[test]
fn l8_the_counter_is_none_without_unread_email() {
    let bench = bench_with(&[ADA]);
    bench.unread_counts.replace(vec![(ADA, 0)]);

    let island = bench.start().unwrap();

    assert!(counters(&island).is_empty());
}

/// The home blocks of the tab `Home`.
fn home_blocks(island: &IslandWindow) -> Vec<ElementHandle> {
    open_home(island);
    ElementQuery::from_root(island)
        .match_inherits("HomeBlock")
        .find_all()
}

#[test]
fn t40_the_first_mailbox_displays_the_home_block() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();
    assert!(home_blocks(&island).is_empty());

    bench.provide(GMAIL, Event::Accepted(new_sign_in(ADA)));

    let blocks = home_blocks(&island);
    assert_eq!(blocks.len(), 1);
    let with_id = |id| blocks[0].query_descendants().match_id(id).find_all();
    assert_eq!(with_id("HomeBlock::block-icon").len(), 1);
    assert_eq!(labels(&with_id("HomeBlock::title-text")), ["Email"]);
    assert_eq!(
        labels(&with_id("HomeBlock::empty-text")),
        ["No unread email"]
    );
    assert!(home_items(&island).is_empty());
}

#[test]
fn t41_the_home_block_contains_the_first_three_email_items() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[1, 2, 3, 4]);

    let island = bench.start().unwrap();

    assert_eq!(home_blocks(&island).len(), 1);
    assert_eq!(
        home_items(&island),
        [
            item("Lunch", "09:05", "Marie Dupont", ADA, ItemColor::Blue),
            item(
                "Invoice",
                "08:30",
                "billing@example.com",
                BOB,
                ItemColor::Red
            ),
            item("Minutes", "01/03/2026", "Paul Martin", ADA, ItemColor::Blue),
        ]
    );
}

#[test]
fn t42_the_home_block_contains_the_disconnected_mailbox_first() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[1, 2]);
    let island = bench.start().unwrap();
    assert_eq!(subjects(&island), ["Lunch", "Invoice"]);

    bench.refuse(GMAIL, sign_in(ADA));

    assert_eq!(
        home_items(&island),
        [
            item(SIGN_IN_AGAIN, "", "", ADA, ItemColor::Blue),
            item(
                "Invoice",
                "08:30",
                "billing@example.com",
                BOB,
                ItemColor::Red
            ),
        ]
    );
}

#[test]
fn t43_a_click_on_an_email_of_the_home_block_opens_its_link() {
    let bench = bench_with(&[ADA]);
    set_emails(&bench, &[1]);
    let island = bench.start().unwrap();
    open_home(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), ["https://example.com/1"]);
}

#[test]
fn t44_a_click_on_a_disconnected_mailbox_of_the_home_block_opens_its_sign_in_page() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.refuse(GMAIL, sign_in(ADA));
    open_home(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), [sign_in_page(GMAIL, Some(ADA))]);
}

#[test]
fn t45_the_home_block_is_none_without_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert_eq!(home_blocks(&island).len(), 1);

    click_button(&island, "Remove ada@example.com (Gmail)");

    assert!(home_blocks(&island).is_empty());
}
