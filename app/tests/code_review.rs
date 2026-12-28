//! The tests of `specs/domain/code-review.md`.

mod bench;

use std::{rc::Rc, time::Duration};

use bench::{
    Bench, CODE_VALIDITY, GITHUB_PAGE, displayed_texts, group_boxes, labels, moment, open_options,
    panel, tab, time,
};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
use notch::{
    Access, IslandWindow, KeptSignIn, SignIn,
    code_review::{Comment, Event, GITHUB, PullRequest, Thread},
};
use slint::platform::PointerEventButton;

const ADA: &str = "ada";
const BOB: &str = "bob";
const CAROL: &str = "carol";

const ADD: &str = "Add a GitHub account";
const CODE: &str = "WDJB-MJHT";

const FEEDBACK: &str = "Feedback to address";
const APPROVED: &str = "Approved, ready to merge";
const WAITING: &str = "Waiting";
const UPDATED: &str = "Updated since your feedback";
const TO_REVIEW: &str = "To review";
const WAITING_FOR_AUTHOR: &str = "Waiting for author";

/// The kept sign-ins of these addresses, in the order of the addition, and these
/// pull requests, each one with the address of its account.
fn bench_with(addresses: &[&str], pull_requests: Vec<(&'static str, PullRequest)>) -> Rc<Bench> {
    let bench = Bench::new();
    let kept = addresses.iter().zip(0..).map(|(address, minute)| {
        let kept = KeptSignIn {
            sign_in: sign_in(address),
            added: moment(time(8, minute, 0)),
        };
        (GITHUB.into(), kept)
    });
    bench.kept_sign_ins.replace(kept.collect());
    bench.pull_requests.replace(pull_requests);
    bench
}

/// The application started, with these kept sign-ins and these pull requests.
fn started(
    addresses: &[&str],
    pull_requests: Vec<(&'static str, PullRequest)>,
) -> (Rc<Bench>, IslandWindow) {
    let bench = bench_with(addresses, pull_requests);
    let island = bench.start().unwrap();
    (bench, island)
}

/// The application started, with this pull request of `ada`.
fn started_with(pull_request: PullRequest) -> IslandWindow {
    started(&[ADA], vec![(ADA, pull_request)]).1
}

/// The application started, with `ada` Disconnected.
fn started_disconnected() -> (Rc<Bench>, IslandWindow) {
    let (bench, island) = started(&[ADA], Vec::new());
    bench.refuse_code_review(sign_in(ADA));
    assert_eq!(accounts(&island), [disconnected(ADA)]);
    (bench, island)
}

/// The application started, without account, with a Pending sign-in code.
fn started_with_code() -> (Rc<Bench>, IslandWindow) {
    let (bench, island) = started(&[], Vec::new());
    click_button(&island, ADD);
    assert_eq!(buttons(&island), [ADD, "Copy the code WDJB-MJHT"]);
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

/// The data source provides this accepted sign-in, with the Pending sign-in code.
fn accept(bench: &Bench, sign_in: SignIn) {
    bench.provide_code_review(Event::Accepted {
        code: CODE.into(),
        sign_in,
    });
}

/// The sign-ins kept for this address.
fn kept(bench: &Bench, address: &str) -> Vec<SignIn> {
    let kept = bench.kept(GITHUB, address);
    kept.into_iter().map(|kept| kept.sign_in).collect()
}

/// The pull request of this number, from 1 to 5, of the fixed data.
fn pull_request(number: u64) -> PullRequest {
    let (title, repository, author, minute) = match number {
        1 => ("Fix the login page", "acme/website", ADA, 0),
        2 => ("Speed up the search", "acme/website", ADA, 10),
        3 => ("Add the export of the invoices", "Acme/billing", ADA, 20),
        4 => ("Translate the emails", "acme/website", CAROL, 0),
        5 => ("Renew the certificate", "acme/website", CAROL, 10),
        _ => panic!("no pull request has the number {number}"),
    };
    PullRequest {
        title: title.into(),
        number: 100 + number,
        repository: repository.into(),
        link: format!("https://example.com/{number}"),
        author: author.into(),
        created: moment(time(8, minute, 0)),
        draft: false,
        last_push: moment(time(9, 0, 0)),
        approvers: Vec::new(),
        direct_request: false,
        approved: false,
        comments: Vec::new(),
    }
}

/// P1, approved, whose only approver is `bob`, with these comments.
fn approved_by_bob(comments: Vec<Comment>) -> PullRequest {
    PullRequest {
        approved: true,
        approvers: vec![BOB.into()],
        comments,
        ..pull_request(1)
    }
}

/// A comment of this author, at `hour`:`minute`.
fn comment(author: &str, hour: u16, minute: u16, thread: Option<Thread>) -> Comment {
    Comment {
        author: author.into(),
        time: moment(time(hour, minute, 0)),
        thread,
    }
}

/// The group box `Code review` of the options.
fn group_box(island: &IslandWindow) -> ElementHandle {
    open_options(island);
    group_boxes(island)
        .into_iter()
        .find(|group_box| group_box.accessible_label().unwrap() == "Code review")
        .expect("the options contain the group box")
}

fn buttons_in(element: &ElementHandle) -> Vec<ElementHandle> {
    let mut buttons = element
        .query_descendants()
        .match_accessible_role(AccessibleRole::Button)
        .find_all();
    buttons.sort_by(|a, b| {
        let y = |button: &ElementHandle| button.absolute_position().y;
        y(a).total_cmp(&y(b))
    });
    buttons
}

/// The texts of the buttons of the group box `Code review`, from top to bottom.
fn buttons(island: &IslandWindow) -> Vec<String> {
    labels(&buttons_in(&group_box(island)))
}

/// Clicks the button with this text in the group box `Code review`.
fn click_button(island: &IslandWindow, text: &str) {
    click(&buttons_in(&group_box(island)), text);
}

fn click(buttons: &[ElementHandle], text: &str) {
    buttons
        .iter()
        .find(|button| button.accessible_label().unwrap() == text)
        .expect("the button is displayed")
        .mock_single_click(PointerEventButton::Left);
}

fn has_tab(island: &IslandWindow) -> bool {
    tab(island, "GitHub PR").is_some()
}

/// Displays the panel, then selects its tab `GitHub PR`.
fn open_tab(island: &IslandWindow) {
    tab(island, "GitHub PR")
        .expect("the panel has the tab")
        .mock_single_click(PointerEventButton::Left);
}

/// The buttons `Sign in again to GitHub as` of the tab `GitHub PR`, from top to
/// bottom. They are above the kanbans.
fn tab_buttons(island: &IslandWindow) -> Vec<ElementHandle> {
    open_tab(island);
    let buttons = buttons_in(&panel(island).unwrap());
    let first_kanban = kanban_elements(island)[0].absolute_position().y;
    assert!(
        buttons
            .iter()
            .all(|button| button.absolute_position().y < first_kanban)
    );
    buttons
}

/// The kanbans of the tab `GitHub PR`, from top to bottom.
fn kanban_elements(island: &IslandWindow) -> Vec<ElementHandle> {
    open_tab(island);
    let kanbans = ElementQuery::from_root(island)
        .match_inherits("Kanban")
        .find_all();
    assert!(kanbans.is_sorted_by_key(|kanban| kanban.absolute_position().y));
    kanbans
}

/// The labels of the elements of this identifier in this element.
fn texts(element: &ElementHandle, id: &str) -> Vec<String> {
    labels(&element.query_descendants().match_id(id).find_all())
}

/// A column: its title, its tickets, each one with its title, its number and its
/// board, and its empty text while it displays it.
#[derive(Debug)]
struct Column {
    title: String,
    tickets: Vec<[String; 3]>,
    empty_text: Vec<String>,
}

/// The columns of this kanban, from left to right.
fn columns_of(kanban: &ElementHandle) -> Vec<Column> {
    let columns = kanban
        .query_descendants()
        .match_inherits("ColumnItem")
        .find_all();
    assert!(columns.is_sorted_by_key(|column| column.absolute_position().x));
    columns
        .iter()
        .map(|column| {
            let titles = texts(column, "TicketItem::title-text");
            let numbers = texts(column, "TicketItem::number-text");
            let boards = texts(column, "TicketItem::board-text");
            let tickets = titles.into_iter().zip(numbers).zip(boards);
            Column {
                title: texts(column, "ColumnItem::title-text").remove(0),
                tickets: tickets
                    .map(|((title, number), board)| [title, number, board])
                    .collect(),
                empty_text: texts(column, "ColumnItem::empty-text"),
            }
        })
        .collect()
}

/// The pull requests that the kanbans contain: the title of the column and the
/// numbers of the pull requests in the fixed data, for each column that has some.
fn content(island: &IslandWindow) -> Vec<(String, Vec<u64>)> {
    kanban_elements(island)
        .iter()
        .flat_map(columns_of)
        .filter(|column| !column.tickets.is_empty())
        .map(|column| {
            let numbers = column
                .tickets
                .iter()
                .map(|[_, number, _]| number.strip_prefix('#').unwrap())
                .map(|number| number.parse::<u64>().unwrap() - 100);
            (column.title, numbers.collect())
        })
        .collect()
}

fn in_column(column: &str, numbers: &[u64]) -> (String, Vec<u64>) {
    (column.into(), numbers.to_vec())
}

/// The accounts, in their order, each one with whether it is Connected.
fn accounts(island: &IslandWindow) -> Vec<(String, bool)> {
    let buttons = buttons(island);
    buttons
        .iter()
        .filter_map(|text| text.strip_prefix("Remove ")?.strip_suffix(" (GitHub)"))
        .map(|address| {
            let sign_in_again = format!("Sign in again to GitHub as {address}");
            (address.into(), !buttons.contains(&sign_in_again))
        })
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
fn t1_an_accepted_sign_in_adds_the_account() {
    let (bench, island) = started_with_code();
    assert!(accounts(&island).is_empty());

    accept(&bench, new_sign_in(ADA));

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, ADA), [new_sign_in(ADA)]);
}

#[test]
fn t2_the_accounts_of_the_kept_sign_ins_are_connected() {
    let bench = bench_with(&[BOB, ADA], Vec::new());
    // The Credential Manager of Windows gives them in another order.
    bench.kept_sign_ins.borrow_mut().reverse();

    let island = bench.start().unwrap();

    assert_eq!(accounts(&island), [connected(BOB), connected(ADA)]);
    assert_eq!(
        buttons(&island),
        ["Remove bob (GitHub)", "Remove ada (GitHub)", ADD]
    );
}

#[test]
fn t3_a_refusal_disconnects_the_account() {
    let (bench, island) = started(&[ADA], Vec::new());
    assert_eq!(accounts(&island), [connected(ADA)]);

    bench.refuse_code_review(sign_in(ADA));

    assert_eq!(accounts(&island), [disconnected(ADA)]);
    assert_eq!(
        buttons(&island),
        ["Remove ada (GitHub)", "Sign in again to GitHub as ada", ADD]
    );
    assert_eq!(
        labels(&tab_buttons(&island)),
        ["Sign in again to GitHub as ada"]
    );
    assert_eq!(kanban_elements(&island).len(), 2);
    assert!(content(&island).is_empty());
}

#[test]
fn t4_an_accepted_sign_in_connects_the_account_again() {
    let (bench, island) = started_disconnected();
    click_button(&island, "Sign in again to GitHub as ada");

    accept(&bench, new_sign_in(ADA));

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, ADA), [new_sign_in(ADA)]);
    assert!(tab_buttons(&island).is_empty());
    assert_eq!(buttons(&island), ["Remove ada (GitHub)", ADD]);
}

#[test]
fn t5_the_user_removes_a_connected_account() {
    let (bench, island) = started(&[ADA], Vec::new());
    assert!(has_tab(&island));

    click_button(&island, "Remove ada (GitHub)");

    assert!(accounts(&island).is_empty());
    assert!(kept(&bench, ADA).is_empty());
    assert_eq!(buttons(&island), [ADD]);
    assert!(!has_tab(&island));
}

#[test]
fn t6_the_user_removes_a_disconnected_account() {
    let (bench, island) = started_disconnected();
    assert!(has_tab(&island));

    click_button(&island, "Remove ada (GitHub)");

    assert!(accounts(&island).is_empty());
    assert!(kept(&bench, ADA).is_empty());
    assert!(!has_tab(&island));
}

#[test]
fn t7_the_user_adds_an_account() {
    let (bench, island) = started(&[], Vec::new());

    click_button(&island, ADD);

    assert_eq!(*bench.opened.borrow(), [GITHUB_PAGE]);
}

#[test]
fn t8_a_declined_sign_in_changes_no_account() {
    let (bench, island) = started(&[ADA], Vec::new());
    click_button(&island, ADD);

    bench.provide_code_review(Event::Declined { code: CODE.into() });

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(kept(&bench, ADA), [sign_in(ADA)]);
    assert_eq!(bench.kept_sign_ins.borrow().len(), 1);
}

#[test]
fn t9_without_account_the_options_only_add_one() {
    let (_, island) = started(&[], Vec::new());

    assert_eq!(buttons(&island), [ADD]);
    assert!(!has_tab(&island));
}

#[test]
fn t10_the_buttons_follow_the_order_of_the_accounts() {
    let (bench, island) = started(&[ADA, BOB], Vec::new());

    bench.refuse_code_review(sign_in(BOB));
    bench.refuse_code_review(sign_in(ADA));

    assert_eq!(
        labels(&tab_buttons(&island)),
        [
            "Sign in again to GitHub as ada",
            "Sign in again to GitHub as bob"
        ]
    );
}

#[test]
fn t11_the_user_signs_in_again_in_the_tab() {
    let (bench, island) = started_disconnected();

    click(&tab_buttons(&island), "Sign in again to GitHub as ada");

    assert_eq!(*bench.opened.borrow(), [GITHUB_PAGE]);
}

#[test]
fn t30_the_user_signs_in_again_in_the_options() {
    let (bench, island) = started_disconnected();

    click_button(&island, "Sign in again to GitHub as ada");

    assert_eq!(*bench.opened.borrow(), [GITHUB_PAGE]);
}

#[test]
fn l1_another_accepted_sign_in_keeps_the_order_of_the_accounts() {
    let (bench, island) = started(&[ADA, BOB], Vec::new());
    click_button(&island, ADD);

    accept(&bench, new_sign_in(ADA));

    assert_eq!(accounts(&island), [connected(ADA), connected(BOB)]);
    assert_eq!(kept(&bench, ADA), [new_sign_in(ADA)]);
    // The order is the same after the next start of the application.
    assert_eq!(bench.kept(GITHUB, ADA)[0].added, moment(time(8, 0, 0)));
}

#[test]
fn l6_without_sign_in_code_nothing_changes() {
    let (bench, island) = started(&[], Vec::new());
    bench.source_answers.set(false);
    open_options(&island);
    let displayed = displayed_texts(&island);

    click_button(&island, ADD);

    assert!(bench.opened.borrow().is_empty());
    assert_eq!(buttons(&island), [ADD]);
    assert_eq!(displayed_texts(&island), displayed);
}

#[test]
fn t12_the_tab_displays_the_pull_requests() {
    let (_, island) = started(&[ADA], vec![(ADA, pull_request(1)), (ADA, pull_request(4))]);

    assert!(has_tab(&island));
    let icons = tab(&island, "GitHub PR")
        .unwrap()
        .query_descendants()
        .match_inherits("Image")
        .find_all();
    assert_eq!(icons.len(), 1);

    let kanbans = kanban_elements(&island);
    let titles: Vec<_> = kanbans
        .iter()
        .flat_map(|kanban| texts(kanban, "Kanban::title-text"))
        .collect();
    assert_eq!(titles, ["My pull requests", "Others' pull requests"]);
    let columns: Vec<_> = kanbans.iter().map(columns_of).collect();
    let column_titles = |kanban: &[Column]| -> Vec<String> {
        kanban.iter().map(|column| column.title.clone()).collect()
    };
    assert_eq!(column_titles(&columns[0]), [FEEDBACK, APPROVED, WAITING]);
    assert_eq!(
        column_titles(&columns[1]),
        [UPDATED, TO_REVIEW, WAITING_FOR_AUTHOR]
    );
    for column in columns.iter().flatten() {
        let ticket = match &*column.title {
            WAITING => ["Fix the login page", "#101", "acme/website"],
            TO_REVIEW => ["Translate the emails", "#104", "acme/website"],
            _ => {
                assert!(column.tickets.is_empty());
                assert_eq!(column.empty_text, ["No pull request"]);
                continue;
            }
        };
        assert_eq!(column.tickets, [ticket]);
        assert!(column.empty_text.is_empty());
    }
}

#[test]
fn t13_a_check_runs_every_60_seconds() {
    let (bench, island) = started(&[ADA], vec![(ADA, pull_request(1))]);
    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
    bench.pull_requests.replace(vec![(ADA, pull_request(4))]);

    mock_elapsed_time(Duration::from_secs(59));
    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
    mock_elapsed_time(Duration::from_secs(1));

    assert_eq!(content(&island), [in_column(TO_REVIEW, &[4])]);
}

#[test]
fn t14_a_check_runs_when_an_account_becomes_connected() {
    let (bench, island) = started_with_code();
    bench.pull_requests.replace(vec![(ADA, pull_request(1))]);

    accept(&bench, new_sign_in(ADA));

    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn t15_a_check_runs_when_the_computer_resumes_from_sleep() {
    let (bench, island) = started(&[ADA], Vec::new());
    assert!(content(&island).is_empty());
    bench.pull_requests.replace(vec![(ADA, pull_request(1))]);

    bench.resume_from_sleep();

    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn t16_a_check_runs_when_the_network_returns() {
    let (bench, island) = started(&[ADA], Vec::new());
    assert!(content(&island).is_empty());
    bench.pull_requests.replace(vec![(ADA, pull_request(1))]);

    bench.return_network();

    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

/// The application started, with `ada` and `bob` Connected, P1 provided for `ada`
/// and P4 provided for `bob`.
fn started_with_two_accounts() -> (Rc<Bench>, IslandWindow) {
    let pull_requests = vec![(ADA, pull_request(1)), (BOB, pull_request(4))];
    let (bench, island) = started(&[ADA, BOB], pull_requests);
    assert_eq!(
        content(&island),
        [in_column(WAITING, &[1]), in_column(TO_REVIEW, &[4])]
    );
    (bench, island)
}

#[test]
fn t17_a_removed_account_has_no_pull_request() {
    let (_bench, island) = started_with_two_accounts();

    click_button(&island, "Remove ada (GitHub)");

    assert_eq!(content(&island), [in_column(TO_REVIEW, &[4])]);
}

#[test]
fn t18_a_disconnected_account_has_no_pull_request() {
    let (bench, island) = started_with_two_accounts();

    bench.refuse_code_review(sign_in(ADA));

    assert_eq!(content(&island), [in_column(TO_REVIEW, &[4])]);
}

#[test]
fn t19_a_failed_check_keeps_the_pull_requests() {
    let (bench, island) = started(&[ADA], vec![(ADA, pull_request(1))]);
    bench.source_answers.set(false);

    pass_60_seconds();

    assert_eq!(accounts(&island), [connected(ADA)]);
    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn t20_the_user_opens_a_pull_request() {
    let (bench, island) = started(&[ADA], vec![(ADA, pull_request(1))]);
    open_tab(&island);

    ElementHandle::find_by_element_id(&island, "TicketItem::area")
        .next()
        .expect("the ticket is displayed")
        .mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), ["https://example.com/1"]);
}

#[test]
fn t21_the_drafts_and_the_approved_ones_of_someone_else_are_excluded() {
    let draft = |number| PullRequest {
        draft: true,
        ..pull_request(number)
    };
    let approved = PullRequest {
        approvers: vec![ADA.into()],
        ..pull_request(5)
    };
    let pull_requests = vec![(ADA, draft(1)), (ADA, draft(4)), (ADA, approved)];
    let (_, island) = started(&[ADA], pull_requests);

    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn t31_a_direct_request_after_the_approval_is_to_review() {
    let island = started_with(PullRequest {
        approvers: vec![ADA.into()],
        direct_request: true,
        ..pull_request(5)
    });

    assert_eq!(content(&island), [in_column(TO_REVIEW, &[5])]);
}

#[test]
fn t22_a_comment_without_thread_is_a_feedback() {
    let island = started_with(approved_by_bob(vec![comment(CAROL, 10, 0, None)]));

    assert_eq!(content(&island), [in_column(FEEDBACK, &[1])]);
}

#[test]
fn t23_a_push_addresses_the_feedback() {
    let commented = PullRequest {
        comments: vec![comment(CAROL, 10, 0, Some(Thread::Unresolved))],
        ..pull_request(1)
    };
    let (bench, island) = started(&[ADA], vec![(ADA, commented.clone())]);
    assert_eq!(content(&island), [in_column(FEEDBACK, &[1])]);
    let pushed = PullRequest {
        last_push: moment(time(10, 30, 0)),
        ..commented
    };
    bench.pull_requests.replace(vec![(ADA, pushed)]);

    pass_60_seconds();

    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn t24_an_approved_pull_request_is_ready_to_merge() {
    let island = started_with(approved_by_bob(Vec::new()));

    assert_eq!(content(&island), [in_column(APPROVED, &[1])]);
}

#[test]
fn t25_an_approved_draft_waits() {
    let island = started_with(PullRequest {
        approved: true,
        draft: true,
        ..pull_request(1)
    });

    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn t26_a_push_after_the_comment_of_the_user_is_an_update() {
    let island = started_with(PullRequest {
        comments: vec![comment(ADA, 8, 30, None)],
        ..pull_request(4)
    });

    assert_eq!(content(&island), [in_column(UPDATED, &[4])]);
}

#[test]
fn t27_a_comment_after_the_push_waits_for_the_author() {
    let island = started_with(PullRequest {
        comments: vec![comment(ADA, 8, 30, None), comment(ADA, 10, 0, None)],
        ..pull_request(4)
    });

    assert_eq!(content(&island), [in_column(WAITING_FOR_AUTHOR, &[4])]);
}

#[test]
fn t32_a_direct_request_after_the_comment_is_to_review() {
    let island = started_with(PullRequest {
        comments: vec![comment(ADA, 10, 0, None)],
        direct_request: true,
        ..pull_request(4)
    });

    assert_eq!(content(&island), [in_column(TO_REVIEW, &[4])]);
}

#[test]
fn t28_the_pull_requests_are_ordered_by_repository_then_by_creation() {
    let pull_requests = [2, 1, 3].map(|number| (ADA, pull_request(number)));
    let (_, island) = started(&[ADA], pull_requests.into());

    assert_eq!(content(&island), [in_column(WAITING, &[3, 1, 2])]);
}

#[test]
fn t29_the_feedbacks_are_ordered_by_repository_then_by_time() {
    let commented = |number, hour, minute| {
        let pull_request = PullRequest {
            comments: vec![comment(CAROL, hour, minute, Some(Thread::Unresolved))],
            ..pull_request(number)
        };
        (ADA, pull_request)
    };
    let pull_requests = vec![
        commented(1, 10, 0),
        commented(2, 11, 0),
        commented(3, 9, 30),
    ];
    let (_, island) = started(&[ADA], pull_requests);

    assert_eq!(content(&island), [in_column(FEEDBACK, &[3, 2, 1])]);
}

#[test]
fn l2_an_unresolved_thread_of_an_approver_is_a_feedback() {
    let comments = vec![comment(BOB, 10, 0, Some(Thread::Unresolved))];
    let island = started_with(approved_by_bob(comments));

    assert_eq!(content(&island), [in_column(FEEDBACK, &[1])]);
}

#[test]
fn l3_an_answer_and_a_resolved_thread_leave_no_feedback() {
    let island = started_with(PullRequest {
        comments: vec![
            comment(CAROL, 10, 0, Some(Thread::Unresolved)),
            comment(ADA, 10, 10, None),
            comment(CAROL, 10, 20, Some(Thread::Resolved)),
        ],
        ..pull_request(1)
    });

    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn l4_a_comment_of_an_approver_without_thread_is_not_a_feedback() {
    let island = started_with(approved_by_bob(vec![comment(BOB, 10, 0, None)]));

    assert_eq!(content(&island), [in_column(APPROVED, &[1])]);
}

#[test]
fn l5_the_same_pull_request_for_two_accounts_is_two_pull_requests() {
    let pull_requests = vec![(ADA, pull_request(1)), (BOB, pull_request(1))];
    let (_, island) = started(&[ADA, BOB], pull_requests);

    assert_eq!(
        content(&island),
        [in_column(WAITING, &[1]), in_column(TO_REVIEW, &[1])]
    );
}

#[test]
fn t33_a_sign_in_code_is_displayed_and_copied() {
    let (bench, island) = started(&[], Vec::new());

    click_button(&island, ADD);

    assert_eq!(*bench.clipboard.borrow(), CODE);
    assert_eq!(buttons(&island), [ADD, "Copy the code WDJB-MJHT"]);
}

#[test]
fn t34_an_accepted_sign_in_ends_the_code() {
    let (bench, island) = started_with_code();

    accept(&bench, new_sign_in(ADA));

    assert_eq!(buttons(&island), ["Remove ada (GitHub)", ADD]);
}

#[test]
fn t35_a_declined_sign_in_ends_the_code() {
    let (bench, island) = started_with_code();

    bench.provide_code_review(Event::Declined { code: CODE.into() });

    assert_eq!(buttons(&island), [ADD]);
}

#[test]
fn t36_the_validity_of_the_code_ends() {
    let (_bench, island) = started_with_code();
    let second = Duration::from_secs(1);

    mock_elapsed_time(CODE_VALIDITY - second);
    assert_eq!(buttons(&island), [ADD, "Copy the code WDJB-MJHT"]);
    mock_elapsed_time(second);

    assert_eq!(buttons(&island), [ADD]);
}

#[test]
fn t37_another_code_replaces_the_pending_one() {
    let (bench, island) = started_with_code();
    bench.sign_in_code.set("ABCD-EFGH");

    click_button(&island, ADD);

    assert_eq!(*bench.clipboard.borrow(), "ABCD-EFGH");
    assert_eq!(buttons(&island), [ADD, "Copy the code ABCD-EFGH"]);
}

#[test]
fn t38_the_user_copies_the_code() {
    let (bench, island) = started_with_code();
    bench.clipboard.replace("Hello".into());

    click_button(&island, "Copy the code WDJB-MJHT");

    assert_eq!(*bench.clipboard.borrow(), CODE);
}
