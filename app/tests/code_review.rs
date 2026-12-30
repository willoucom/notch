//! The tests of `specs/domain/code-review.md`.

mod bench;

use std::{rc::Rc, time::Duration};

use bench::{
    Bench, CODE_VALIDITY, GITHUB_PAGE, displayed_texts, gitlab_page, group_boxes, labels, moment,
    open_options, panel, tab, tabs, time,
};
use i_slint_backend_testing::{AccessibleRole, ElementHandle, ElementQuery, mock_elapsed_time};
use notch::{
    Access, IslandWindow, KeptSignIn, SignIn,
    code_review::{Comment, Event, Failure, GITHUB, GITLAB, OAuthClient, PullRequest, Thread},
};
use slint::platform::PointerEventButton;

const ADA: &str = "ada";
const BOB: &str = "bob";
const CAROL: &str = "carol";
const ADA_GITLAB_COM: &str = "ada@gitlab.com";
const CAROL_GITLAB_COM: &str = "carol@gitlab.com";
const ADA_INSTANCE: &str = "ada@git.example.com";

/// The instance of `ada@git.example.com`.
const INSTANCE: &str = "https://git.example.com";

const GITHUB_TAB: &str = "GitHub PR";
const GITLAB_TAB: &str = "GitLab MR";

const ADD: &str = "Add a GitHub account";
const ADD_GITLAB_COM: &str = "Add a GitLab.com account";
const ADDRESS: &str = "Address of the GitLab instance";
const SECRET: &str = "Personal access token or application ID";
const ADD_WITH_TOKEN: &str = "Add with a personal access token";
const ADD_WITH_ID: &str = "Add with an application ID";
/// What the group box `GitLab` contains without account.
const ADDITIONS: [&str; 5] = [ADD_GITLAB_COM, ADDRESS, SECRET, ADD_WITH_TOKEN, ADD_WITH_ID];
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
        (source_of(address).into(), kept)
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
    refuse(&bench, sign_in(ADA));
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

/// The data source of the account of this address.
fn source_of(address: &str) -> &'static str {
    if address.contains('@') {
        GITLAB
    } else {
        GITHUB
    }
}

/// The kept sign-in of this address in the fixed data.
fn sign_in(address: &str) -> SignIn {
    let token = format!("token of {address}");
    let access = match address.split_once('@') {
        Some((_, instance)) => Access::GitLabClient {
            instance: format!("https://{instance}"),
            client_id: "app-1".into(),
            refresh_token: token,
        },
        None => Access::RefreshToken(token),
    };
    SignIn {
        address: address.into(),
        access,
    }
}

/// The kept sign-in of `ada@git.example.com` that is this personal access token.
fn token_sign_in(token: &str) -> SignIn {
    SignIn {
        address: ADA_INSTANCE.into(),
        access: Access::GitLabToken {
            instance: INSTANCE.into(),
            token: token.into(),
        },
    }
}

/// Another sign-in for this address.
fn new_sign_in(address: &str) -> SignIn {
    SignIn {
        address: address.into(),
        access: Access::RefreshToken(format!("new token of {address}")),
    }
}

/// Its data source provides this accepted sign-in, with the Pending sign-in code.
fn accept(bench: &Bench, sign_in: SignIn) {
    let source = source_of(&sign_in.address);
    let code = CODE.into();
    bench.provide_code_review(source, Event::Accepted { code, sign_in });
}

/// Its data source provides a refusal of this kept sign-in.
fn refuse(bench: &Bench, sign_in: SignIn) {
    bench.refuse_code_review(source_of(&sign_in.address), sign_in);
}

/// The sign-ins kept for this address.
fn kept(bench: &Bench, address: &str) -> Vec<SignIn> {
    let kept = bench.kept(source_of(address), address);
    kept.into_iter().map(|kept| kept.sign_in).collect()
}

/// The pull request of this number, from 1 to 7, of the fixed data.
fn pull_request(number: u64) -> PullRequest {
    let (title, repository, author, minute) = match number {
        1 => ("Fix the login page", "acme/website", ADA, 0),
        2 => ("Speed up the search", "acme/website", ADA, 10),
        3 => ("Add the export of the invoices", "Acme/billing", ADA, 20),
        4 => ("Translate the emails", "acme/website", CAROL, 0),
        5 => ("Renew the certificate", "acme/website", CAROL, 10),
        6 => ("Check the backups", "acme/tools/infra", ADA_GITLAB_COM, 0),
        7 => (
            "Add a contact form",
            "acme/tools/site",
            CAROL_GITLAB_COM,
            10,
        ),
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

/// The group box of this title of the options.
fn group_box(island: &IslandWindow, title: &str) -> ElementHandle {
    open_options(island);
    group_boxes(island)
        .into_iter()
        .find(|group_box| group_box.accessible_label().unwrap() == title)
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
    labels(&buttons_in(&group_box(island, "Code review")))
}

/// Clicks the button with this text in the group box `Code review`.
fn click_button(island: &IslandWindow, text: &str) {
    click(&buttons_in(&group_box(island, "Code review")), text);
}

/// What the group box `GitLab` contains, from top to bottom: the texts of its
/// buttons, the placeholder texts of its text fields and its failure text.
fn gitlab_box(island: &IslandWindow) -> Vec<String> {
    let mut elements = group_box(island, GITLAB)
        .query_descendants()
        .match_predicate(|element| {
            matches!(
                element.accessible_role(),
                Some(AccessibleRole::Button | AccessibleRole::TextInput)
            ) || element.id().as_deref() == Some("GitLabGroupBox::failure-text")
        })
        .find_all();
    elements.sort_by(|a, b| {
        let y = |element: &ElementHandle| element.absolute_position().y;
        y(a).total_cmp(&y(b))
    });
    elements
        .iter()
        .map(|element| match element.accessible_placeholder_text() {
            Some(placeholder) if !placeholder.is_empty() => placeholder.into(),
            _ => element.accessible_label().unwrap().into(),
        })
        .collect()
}

/// `ADDITIONS`, between these elements before and after them.
fn additions(before: &[&str], after: &[&str]) -> Vec<String> {
    let elements = [before, &ADDITIONS, after].concat();
    elements.into_iter().map(Into::into).collect()
}

/// Clicks the button with this text in the group box `GitLab`.
fn click_gitlab(island: &IslandWindow, text: &str) {
    click(&buttons_in(&group_box(island, GITLAB)), text);
}

/// The text field with this placeholder text in the group box `GitLab`.
fn field(island: &IslandWindow, placeholder: &str) -> ElementHandle {
    group_box(island, GITLAB)
        .query_descendants()
        .match_accessible_role(AccessibleRole::TextInput)
        .find_all()
        .into_iter()
        .find(|field| field.accessible_placeholder_text().unwrap() == placeholder)
        .expect("the group box contains the text field")
}

/// The entered address and the entered secret.
fn entered(island: &IslandWindow) -> [String; 2] {
    [ADDRESS, SECRET].map(|name| field(island, name).accessible_value().unwrap().into())
}

/// The user enters this address and this secret.
fn enter(island: &IslandWindow, address: &str, secret: &str) {
    field(island, ADDRESS).set_accessible_value(address);
    field(island, SECRET).set_accessible_value(secret);
    assert_eq!(entered(island), [address, secret]);
}

/// The application started, without account, with this entered address and this
/// entered secret.
fn started_with_entry(address: &str, secret: &str) -> (Rc<Bench>, IslandWindow) {
    let (bench, island) = started(&[], Vec::new());
    enter(&island, address, secret);
    (bench, island)
}

/// The application started, with `ada@git.example.com` Disconnected, whose kept
/// sign-in is the personal access token `token-1`.
fn started_with_refused_token() -> (Rc<Bench>, IslandWindow) {
    let bench = bench_with(&[ADA_INSTANCE], Vec::new());
    bench.kept_sign_ins.borrow_mut()[0].1.sign_in = token_sign_in("token-1");
    let island = bench.start().unwrap();
    refuse(&bench, token_sign_in("token-1"));
    assert_eq!(gitlab_accounts(&island), [disconnected(ADA_INSTANCE)]);
    (bench, island)
}

fn click(buttons: &[ElementHandle], text: &str) {
    buttons
        .iter()
        .find(|button| button.accessible_label().unwrap() == text)
        .expect("the button is displayed")
        .mock_single_click(PointerEventButton::Left);
}

fn has_tab(island: &IslandWindow) -> bool {
    tab(island, GITHUB_TAB).is_some()
}

/// Displays the panel, then selects its tab of this title.
fn open_tab(island: &IslandWindow, title: &str) {
    tab(island, title)
        .expect("the panel has the tab")
        .mock_single_click(PointerEventButton::Left);
}

/// The buttons `Sign in again to` of the tab of this title, from top to bottom.
/// They are above the kanbans.
fn buttons_of_tab(island: &IslandWindow, title: &str) -> Vec<ElementHandle> {
    open_tab(island, title);
    let buttons = buttons_in(&panel(island).unwrap());
    let first_kanban = kanbans_of_tab(island, title)[0].absolute_position().y;
    assert!(
        buttons
            .iter()
            .all(|button| button.absolute_position().y < first_kanban)
    );
    buttons
}

fn tab_buttons(island: &IslandWindow) -> Vec<ElementHandle> {
    buttons_of_tab(island, GITHUB_TAB)
}

/// The kanbans of the tab `GitHub PR`, from top to bottom.
fn kanban_elements(island: &IslandWindow) -> Vec<ElementHandle> {
    kanbans_of_tab(island, GITHUB_TAB)
}

/// The kanbans of the tab of this title, from top to bottom.
fn kanbans_of_tab(island: &IslandWindow, title: &str) -> Vec<ElementHandle> {
    open_tab(island, title);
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

/// The accounts of GitHub, in their order, each one with whether it is Connected.
fn accounts(island: &IslandWindow) -> Vec<(String, bool)> {
    accounts_among(&buttons(island), GITHUB)
}

/// The accounts of GitLab, in their order, each one with whether it is Connected.
fn gitlab_accounts(island: &IslandWindow) -> Vec<(String, bool)> {
    accounts_among(&gitlab_box(island), GITLAB)
}

/// The accounts of this data source that these texts of buttons give.
fn accounts_among(buttons: &[String], source: &str) -> Vec<(String, bool)> {
    let end = format!(" ({source})");
    buttons
        .iter()
        .filter_map(|text| text.strip_prefix("Remove ")?.strip_suffix(&end))
        .map(|address| {
            let sign_in_again = format!("Sign in again to {source} as {address}");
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

    refuse(&bench, sign_in(ADA));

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

    bench.provide_code_review(GITHUB, Event::Declined { code: CODE.into() });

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

    refuse(&bench, sign_in(BOB));
    refuse(&bench, sign_in(ADA));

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
fn t39_an_accepted_token_adds_the_account() {
    let (bench, island) = started_with_entry("git.example.com", "token-1");
    bench.token_answer.set(Ok(ADA_INSTANCE));

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert_eq!(gitlab_accounts(&island), [connected(ADA_INSTANCE)]);
    assert_eq!(kept(&bench, ADA_INSTANCE), [token_sign_in("token-1")]);
    assert_eq!(
        gitlab_box(&island),
        additions(&["Remove ada@git.example.com (GitLab)"], &[])
    );
    assert_eq!(entered(&island), ["", ""]);
}

#[test]
fn t40_an_accepted_token_connects_the_account_again() {
    let (bench, island) = started_with_refused_token();
    enter(&island, "git.example.com", "token-2");
    bench.token_answer.set(Ok(ADA_INSTANCE));

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert_eq!(gitlab_accounts(&island), [connected(ADA_INSTANCE)]);
    assert!(accounts(&island).is_empty());
    assert_eq!(kept(&bench, ADA_INSTANCE), [token_sign_in("token-2")]);
    assert_eq!(bench.kept_sign_ins.borrow().len(), 1);
}

#[test]
fn t41_the_user_adds_an_account_of_gitlab_com() {
    let (bench, island) = started(&[], Vec::new());

    click_gitlab(&island, ADD_GITLAB_COM);

    assert_eq!(*bench.opened.borrow(), [gitlab_page("https://gitlab.com")]);
}

/// The instance of `ada@git.example.com` was asked for one sign-in code, with the
/// identifier `app-1`, and its sign-in page is opened.
fn assert_instance_asked(bench: &Bench) {
    let client = OAuthClient {
        instance: INSTANCE.into(),
        id: "app-1".into(),
    };
    assert_eq!(*bench.asked_clients.borrow(), [client]);
    assert_eq!(*bench.opened.borrow(), [gitlab_page(INSTANCE)]);
}

#[test]
fn t42_the_user_adds_an_account_with_an_application_id() {
    let (bench, island) = started_with_entry("git.example.com", "app-1");

    click_gitlab(&island, ADD_WITH_ID);

    assert_instance_asked(&bench);
}

#[test]
fn t43_an_accepted_sign_in_to_gitlab_empties_the_text_fields() {
    let (bench, island) = started_with_entry("git.example.com", "app-1");
    click_gitlab(&island, ADD_WITH_ID);

    accept(&bench, sign_in(ADA_INSTANCE));

    assert_eq!(gitlab_accounts(&island), [connected(ADA_INSTANCE)]);
    assert_eq!(entered(&island), ["", ""]);
}

#[test]
fn t44_the_user_signs_in_again_to_an_instance_in_the_tab() {
    let (bench, island) = started(&[ADA_INSTANCE], Vec::new());
    refuse(&bench, sign_in(ADA_INSTANCE));

    click(
        &buttons_of_tab(&island, GITLAB_TAB),
        "Sign in again to GitLab as ada@git.example.com",
    );

    assert_instance_asked(&bench);
}

#[test]
fn t45_each_data_source_has_its_group_box_and_its_tab() {
    let (_, island) = started(&[ADA, ADA_GITLAB_COM], Vec::new());

    assert_eq!(buttons(&island), ["Remove ada (GitHub)", ADD]);
    let titles = labels(&group_boxes(&island));
    let code_review = titles.iter().position(|title| title == "Code review");
    assert_eq!(titles[code_review.unwrap() + 1], "GitLab");
    assert_eq!(
        gitlab_box(&island),
        additions(&["Remove ada@gitlab.com (GitLab)"], &[])
    );
    assert_eq!(labels(&tabs(&island))[2..], [GITHUB_TAB, GITLAB_TAB]);
}

#[test]
fn t46_a_refusal_disconnects_the_account_of_gitlab() {
    let (bench, island) = started(&[ADA, ADA_GITLAB_COM], Vec::new());

    refuse(&bench, sign_in(ADA_GITLAB_COM));

    assert_eq!(gitlab_accounts(&island), [disconnected(ADA_GITLAB_COM)]);
    let sign_in_again = "Sign in again to GitLab as ada@gitlab.com";
    assert_eq!(
        labels(&buttons_of_tab(&island, GITLAB_TAB)),
        [sign_in_again]
    );
    assert_eq!(kanbans_of_tab(&island, GITLAB_TAB).len(), 2);
    assert!(tab_buttons(&island).is_empty());
    assert_eq!(
        gitlab_box(&island),
        additions(&["Remove ada@gitlab.com (GitLab)", sign_in_again], &[])
    );
}

#[test]
fn t47_the_user_creates_another_token() {
    let (bench, island) = started_with_refused_token();

    click_gitlab(&island, "Sign in again to GitLab as ada@git.example.com");

    assert_eq!(
        *bench.opened.borrow(),
        [
            "https://git.example.com/-/user_settings/personal_access_tokens?name=Notch&scopes=read_api"
        ]
    );
    assert_eq!(entered(&island)[0], INSTANCE);
}

#[test]
fn t52_a_successful_addition_removes_the_failure_text() {
    let (bench, island) = started_with_entry("git.example.com", "token-1");
    click_gitlab(&island, ADD_WITH_TOKEN);
    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["GitLab refuses this token"])
    );
    enter(&island, "git.example.com", "token-2");
    bench.token_answer.set(Ok(ADA_INSTANCE));

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert_eq!(gitlab_accounts(&island), [connected(ADA_INSTANCE)]);
    assert_eq!(
        gitlab_box(&island),
        additions(&["Remove ada@git.example.com (GitLab)"], &[])
    );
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
fn l7_a_refused_application_id_is_told() {
    let (bench, island) = started_with_entry("git.example.com", "app-1");
    bench.clients_refused.set(true);

    click_gitlab(&island, ADD_WITH_ID);

    assert!(bench.opened.borrow().is_empty());
    assert_eq!(entered(&island), ["git.example.com", "app-1"]);
    // Without account.
    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["GitLab refuses this application ID"])
    );
}

#[test]
fn l8_an_address_without_https_is_told() {
    let (bench, island) = started_with_entry("http://git.example.com", "token-1");

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert!(bench.given_tokens.borrow().is_empty());
    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["Enter an address that starts with https://"])
    );
}

#[test]
fn l9_an_empty_secret_is_told() {
    let (bench, island) = started_with_entry("git.example.com", "");

    click_gitlab(&island, ADD_WITH_ID);

    assert!(bench.asked_clients.borrow().is_empty());
    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["Enter a token or an application ID"])
    );
}

#[test]
fn l10_the_spaces_and_the_last_slash_are_left_out() {
    let (bench, island) = started_with_entry(" https://git.example.com/ ", " token-1 ");
    bench.token_answer.set(Ok(ADA_INSTANCE));

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert_eq!(gitlab_accounts(&island), [connected(ADA_INSTANCE)]);
    assert_eq!(kept(&bench, ADA_INSTANCE), [token_sign_in("token-1")]);
}

#[test]
fn l11_a_refused_token_is_told() {
    let (bench, island) = started_with_entry("git.example.com", "token-1");

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert!(bench.kept_sign_ins.borrow().is_empty());
    assert_eq!(entered(&island), ["git.example.com", "token-1"]);
    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["GitLab refuses this token"])
    );
}

#[test]
fn l12_an_instance_without_answer_is_told() {
    let (bench, island) = started_with_entry("git.example.com", "token-1");
    bench.source_answers.set(false);

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["No GitLab answers at this address"])
    );
}

#[test]
fn l13_a_token_without_the_scope_is_told() {
    let (bench, island) = started_with_entry("git.example.com", "token-1");
    bench.token_answer.set(Err(Failure::ScopeMissing));

    click_gitlab(&island, ADD_WITH_TOKEN);

    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["This token does not have the scope read_api"])
    );
}

#[test]
fn t12_the_tab_displays_the_pull_requests() {
    let (_, island) = started(&[ADA], vec![(ADA, pull_request(1)), (ADA, pull_request(4))]);

    assert!(has_tab(&island));
    let icons = tab(&island, GITHUB_TAB)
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

    refuse(&bench, sign_in(ADA));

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
    open_tab(&island, GITHUB_TAB);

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
fn t48_the_tab_of_gitlab_displays_the_merge_requests() {
    let pull_requests = vec![
        (ADA, pull_request(1)),
        (ADA_GITLAB_COM, pull_request(6)),
        (ADA_GITLAB_COM, pull_request(7)),
    ];
    let (_, island) = started(&[ADA, ADA_GITLAB_COM], pull_requests);

    let icons = tab(&island, GITLAB_TAB)
        .unwrap()
        .query_descendants()
        .match_inherits("Image")
        .find_all();
    assert_eq!(icons.len(), 1);
    let kanbans: Vec<_> = kanbans_of_tab(&island, GITLAB_TAB)
        .iter()
        .map(|kanban| {
            let columns: Vec<_> = columns_of(kanban)
                .into_iter()
                .map(|column| (column.title, column.tickets, column.empty_text))
                .collect();
            (texts(kanban, "Kanban::title-text"), columns)
        })
        .collect();
    let empty = |title: &str| (title.into(), vec![], vec!["No merge request".into()]);
    let with =
        |title: &str, ticket: [&str; 3]| (title.into(), vec![ticket.map(Into::into)], vec![]);
    assert_eq!(
        kanbans,
        [
            (
                vec!["My merge requests".to_string()],
                vec![
                    empty(FEEDBACK),
                    empty(APPROVED),
                    with(WAITING, ["Check the backups", "!106", "acme/tools/infra"]),
                ]
            ),
            (
                vec!["Others' merge requests".to_string()],
                vec![
                    empty(UPDATED),
                    with(TO_REVIEW, ["Add a contact form", "!107", "acme/tools/site"]),
                    empty(WAITING_FOR_AUTHOR),
                ]
            ),
        ]
    );
    assert_eq!(content(&island), [in_column(WAITING, &[1])]);
}

#[test]
fn t49_the_user_opens_a_merge_request() {
    let pull_requests = vec![(ADA_GITLAB_COM, pull_request(6))];
    let (bench, island) = started(&[ADA_GITLAB_COM], pull_requests);
    open_tab(&island, GITLAB_TAB);

    ElementHandle::find_by_element_id(&island, "TicketItem::area")
        .next()
        .expect("the ticket is displayed")
        .mock_single_click(PointerEventButton::Left);

    assert_eq!(*bench.opened.borrow(), ["https://example.com/6"]);
}

#[test]
fn t50_without_account_of_gitlab_the_panel_has_no_tab_of_gitlab() {
    let (_bench, island) = started(&[ADA, ADA_GITLAB_COM], Vec::new());

    click_gitlab(&island, "Remove ada@gitlab.com (GitLab)");

    assert!(has_tab(&island));
    assert!(tab(&island, GITLAB_TAB).is_none());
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

    bench.provide_code_review(GITHUB, Event::Declined { code: CODE.into() });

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

#[test]
fn t51_the_code_of_gitlab_is_in_its_group_box() {
    let (_bench, island) = started(&[], Vec::new());

    click_gitlab(&island, ADD_GITLAB_COM);

    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["Copy the code WDJB-MJHT"])
    );
    assert_eq!(buttons(&island), [ADD]);
}

#[test]
fn t53_a_code_of_gitlab_replaces_the_one_of_github() {
    let (bench, island) = started_with_code();
    bench.sign_in_code.set("ABCD-EFGH");

    click_gitlab(&island, ADD_GITLAB_COM);

    assert_eq!(buttons(&island), [ADD]);
    assert_eq!(
        gitlab_box(&island),
        additions(&[], &["Copy the code ABCD-EFGH"])
    );
}
