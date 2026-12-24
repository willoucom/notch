//! The tests of `specs/domain/email.md`.

mod bench;

use std::{rc::Rc, time::Duration};

use bench::{
    Bench, SIGN_IN_PAGE, email_tab, labels, moment, open_email, open_options, panel, time,
};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, mock_elapsed_time};
use notch::{
    EmailDisplay, IslandWindow, ItemColor,
    email::{Email, Event, KeptSignIn, SignIn},
};
use slint::{ComponentHandle, Model, platform::PointerEventButton};
use windows::Win32::Foundation::SYSTEMTIME;

const ADA: &str = "ada@example.com";
const BOB: &str = "bob@example.com";

const SIGN_IN_AGAIN: &str = "Sign in again to see the emails";

/// The local time of the tests is 2 March 2026 10:00:00. The kept sign-ins
/// are the ones of these addresses, in the order of the addition.
fn bench_with(addresses: &[&str]) -> Rc<Bench> {
    let bench = Bench::new();
    bench.local_time.set(time(10, 0, 0));
    let kept = addresses
        .iter()
        .zip(0..)
        .map(|(address, minute)| KeptSignIn {
            sign_in: sign_in(address),
            added: moment(time(8, minute, 0)),
        });
    bench.kept_sign_ins.replace(kept.collect());
    bench
}

/// The kept sign-in of this address in the fixed data.
fn sign_in(address: &str) -> SignIn {
    SignIn {
        address: address.into(),
        refresh_token: format!("token of {address}"),
    }
}

/// Another sign-in for this address.
fn new_sign_in(address: &str) -> SignIn {
    SignIn {
        address: address.into(),
        refresh_token: format!("new token of {address}"),
    }
}

/// The sign-ins kept for this address.
fn kept(bench: &Bench, address: &str) -> Vec<SignIn> {
    bench
        .kept_sign_ins
        .borrow()
        .iter()
        .filter(|kept| kept.sign_in.address == address)
        .map(|kept| kept.sign_in.clone())
        .collect()
}

/// The emails E1 to E6 of the fixed data, by their number, with the address of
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

/// An email item of the tab `Email`: its subject, its date, its sender, its
/// mailbox and its color.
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

/// The buttons of the group box `Gmail` of the options.
fn buttons(island: &IslandWindow) -> Vec<ElementHandle> {
    open_options(island);
    let group_boxes = panel(island)
        .unwrap()
        .query_descendants()
        .match_accessible_role(AccessibleRole::Groupbox)
        .find_all();
    group_boxes
        .iter()
        .find(|group_box| group_box.accessible_label().unwrap() == "Gmail")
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
        .map(|address| (address.into(), !disconnected.contains(&address.into())))
        .collect()
}

fn connected(address: &str) -> (String, bool) {
    (address.into(), true)
}

fn disconnected(address: &str) -> (String, bool) {
    (address.into(), false)
}

fn pass_60_seconds() {
    mock_elapsed_time(Duration::from_secs(60));
}

#[test]
fn t1_an_accepted_sign_in_adds_the_mailbox() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();
    assert!(mailboxes(&island).is_empty());

    bench.provide(Event::Accepted(new_sign_in(ADA)));

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, ADA), [new_sign_in(ADA)]);
}

#[test]
fn t2_the_mailboxes_of_the_kept_sign_ins_are_connected() {
    let bench = bench_with(&[BOB, ADA]);
    // The Credential Manager gives them in another order than the addition.
    bench.kept_sign_ins.borrow_mut().reverse();

    let island = bench.start().unwrap();

    assert_eq!(mailboxes(&island), [connected(BOB), connected(ADA)]);
    assert_eq!(
        labels(&buttons(&island)),
        [
            "Remove bob@example.com",
            "Remove ada@example.com",
            "Add an account"
        ]
    );
}

#[test]
fn t3_a_refusal_disconnects_the_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert_eq!(mailboxes(&island), [connected(ADA)]);

    bench.provide(Event::Refused(sign_in(ADA)));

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
    bench.provide(Event::Refused(sign_in(ADA)));
    assert_eq!(mailboxes(&island), [disconnected(ADA)]);

    bench.provide(Event::Accepted(new_sign_in(ADA)));

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, ADA), [new_sign_in(ADA)]);
    assert!(email_items(&island).is_empty());
}

#[test]
fn t5_the_button_removes_a_connected_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    assert_eq!(mailboxes(&island), [connected(ADA)]);

    click_button(&island, "Remove ada@example.com");

    assert!(mailboxes(&island).is_empty());
    assert!(kept(&bench, ADA).is_empty());
    assert_eq!(labels(&buttons(&island)), ["Add an account"]);
}

#[test]
fn t6_the_button_removes_a_disconnected_mailbox() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    bench.provide(Event::Refused(sign_in(ADA)));
    assert_eq!(mailboxes(&island), [disconnected(ADA)]);

    click_button(&island, "Remove ada@example.com");

    assert!(mailboxes(&island).is_empty());
    assert!(kept(&bench, ADA).is_empty());
    assert!(email_tab(&island).is_none());
}

#[test]
fn t7_add_an_account_opens_the_sign_in_page() {
    let bench = bench_with(&[]);
    let island = bench.start().unwrap();

    click_button(&island, "Add an account");

    assert_eq!(*bench.opened.borrow(), [SIGN_IN_PAGE]);
}

#[test]
fn t8_a_declined_sign_in_changes_nothing() {
    let bench = bench_with(&[ADA]);
    let island = bench.start().unwrap();
    click_button(&island, "Add an account");
    let kept_sign_ins = bench.kept_sign_ins.borrow().clone();

    bench.provide(Event::Declined);

    assert_eq!(mailboxes(&island), [connected(ADA)]);
    assert_eq!(*bench.kept_sign_ins.borrow(), kept_sign_ins);
}

#[test]
fn t9_the_second_mailbox_is_in_red() {
    let bench = bench_with(&[ADA, BOB]);
    let island = bench.start().unwrap();

    bench.provide(Event::Refused(sign_in(BOB)));

    assert_eq!(
        email_items(&island),
        [item(SIGN_IN_AGAIN, "", "", BOB, ItemColor::Red)]
    );
}

#[test]
fn t10_without_mailbox_there_is_a_single_button_and_no_tab() {
    let bench = bench_with(&[]);

    let island = bench.start().unwrap();

    assert_eq!(labels(&buttons(&island)), ["Add an account"]);
    assert!(email_tab(&island).is_none());
}

#[test]
fn t11_the_disconnected_mailboxes_are_in_the_order_of_the_mailboxes() {
    let bench = bench_with(&[ADA, BOB]);
    let island = bench.start().unwrap();

    bench.provide(Event::Refused(sign_in(BOB)));
    bench.provide(Event::Refused(sign_in(ADA)));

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
    bench.provide(Event::Refused(sign_in(ADA)));
    open_email(&island);

    areas(&island)[0].mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), [format!("{SIGN_IN_PAGE}{ADA}")]);
}

#[test]
fn l1_another_sign_in_of_a_mailbox_does_not_change_its_place() {
    let bench = bench_with(&[ADA, BOB]);
    let island = bench.start().unwrap();
    let added = bench.kept_sign_ins.borrow()[0].added;

    bench.provide(Event::Accepted(new_sign_in(ADA)));

    assert_eq!(mailboxes(&island), [connected(ADA), connected(BOB)]);
    assert_eq!(kept(&bench, ADA), [new_sign_in(ADA)]);
    // The place is kept at the next start too.
    let kept_sign_ins = bench.kept_sign_ins.borrow();
    let kept_ada = kept_sign_ins
        .iter()
        .find(|kept| kept.sign_in.address == ADA)
        .unwrap();
    assert_eq!(kept_ada.added, added);
}

#[test]
fn l2_the_sixth_mailbox_is_in_blue_again() {
    let addresses = ["a", "b", "c", "d", "e", "f"].map(|name| format!("{name}@example.com"));
    let bench = bench_with(&addresses.each_ref().map(String::as_str));
    let island = bench.start().unwrap();

    bench.provide(Event::Refused(sign_in("f@example.com")));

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
fn t14_a_check_runs_after_60_seconds() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[2, 3, 4, 5, 6]);
    let island = bench.start().unwrap();
    assert_eq!(
        subjects(&island),
        ["Invoice", "Minutes", "Report", "Planning", "Reminder"]
    );
    // The data source provides at most five emails of a mailbox.
    set_emails(&bench, &[1, 2, 3, 4, 5, 6]);

    pass_60_seconds();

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

    click_button(&island, "Remove ada@example.com");

    assert_eq!(subjects(&island), ["Invoice"]);
}

#[test]
fn t16_the_emails_of_a_disconnected_mailbox_are_no_longer_displayed() {
    let bench = bench_with(&[ADA, BOB]);
    set_emails(&bench, &[1, 2]);
    let island = bench.start().unwrap();
    assert_eq!(subjects(&island), ["Lunch", "Invoice"]);

    bench.provide(Event::Refused(sign_in(ADA)));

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

    bench.provide(Event::Accepted(new_sign_in(ADA)));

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

    pass_60_seconds();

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
    bench.provide(Event::Refused(sign_in(ADA)));
    assert_eq!(mailboxes(&island), [disconnected(ADA)]);
    bench.source_answers.set(false);

    bench.provide(Event::Accepted(new_sign_in(ADA)));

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

    pass_60_seconds();

    assert!(email_items(&island).is_empty());
}
