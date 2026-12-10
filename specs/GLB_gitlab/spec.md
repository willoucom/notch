# GLB — GitLab component

Depends on: CMP (components and settings panel), SKL (island skeleton, tabs), NTF (notifications)

## Goal

Show the user's merge request review queue on GitLab in the island: how many merge requests wait for an action of theirs in the collapsed island, and a board of their open merge requests and of the ones they review in a "GitLab" tab of the expanded island. The user knows at a glance what to review, what to fix and what to merge, on GitLab.com or on their organization's own GitLab.

## Expected behavior

### Component

- "GitLab" is a component of its own in the settings panel, independent of the other components.
- Disabled on first launch, like the other components that sign in to an online service (CMP AC9).

### Accounts and access

- Each account is a GitLab account, on GitLab.com or on a self-managed GitLab instance.
- Several accounts can be signed in at the same time, on the same instance or on different ones, with no limit on their number. They are listed in the settings panel, where the user adds and removes them (CMP AC17 to AC19). Each account is listed as `username@host` (e.g. `jdoe@gitlab.com`).
- **Add account** asks for the address of the GitLab instance, filled in with `https://gitlab.com`. The user keeps it or types the address of their organization's GitLab, then confirms (see "GitLab.com" and "Self-managed instances" for what follows).
- A browser sign-in opens the GitLab sign-in and consent page of the instance in the default browser; once the user has accepted, the page says the user can close it and go back to Notch, and the account appears in the list.
- Afterwards, access is silent, including after a restart.
- Checking "GitLab" when no account is signed in starts "Add account".
- Adding an account that is already signed in does not list it twice: its new sign-in replaces the previous one.
- Removing the last account leaves the component enabled, with no account: the GitLab tab shows the sign-in text, and clicking it starts "Add account".
- Access is read-only: Notch changes nothing on GitLab.
- Notch stores no password.
- Merge request data is kept in memory only.

#### GitLab.com

- Notch is registered with GitLab.com once by its author. Confirming `https://gitlab.com` starts the browser sign-in at once: the user types and copies nothing, and nothing is needed from any administrator.

#### Self-managed instances

GitLab gives an application installed on a computer no way to sign in to a self-managed instance knowing only its address. After the address, the panel offers two ways, and the user picks one:

- **Application ID**: the instance's administrator has created an application for Notch on the instance, and gives its application ID to the users. The panel shows what that application needs, so that the user can pass it on to the administrator: its name ("Notch"), its redirect URI, not confidential, and the `read_api` scope. The user pastes the application ID, then the browser sign-in starts. When the administrator marked the application as trusted, GitLab shows no consent page.
- **Personal access token**: the user creates a personal access token on the instance, with the `read_api` scope, and pastes it. The panel shows a link that opens the instance's token page in the default browser, and says which scope to choose. The token is checked at once; no browser sign-in follows.

For both ways:

- An application ID the instance does not know: the settings panel says so; no account is added.
- A token that is not valid, or that lacks the `read_api` scope: the settings panel says so; no account is added.
- An instance whose GitLab version is too old for Notch: the settings panel says so and names the oldest version that works; no account is added.
- An address that is not a reachable GitLab instance: the settings panel says so; no account is added.
- An address that leads to a GitLab instance whose own address is another one (e.g. an old domain or an internal short name): the settings panel says so and gives the instance's own address; no account is added.
- The token, like a sign-in, is kept encrypted for the current Windows user; it is never shown again in the panel.

### Which merge requests

- The board holds the open merge requests of the projects of every group the account's user is a member of.
- "My merge requests" are the ones whose author is the account's user, drafts included.
- "Others' merge requests" are the ones written by someone else, except drafts and except the ones the user currently approves.
- Merge requests of an ignored project (see "Settings") are left out everywhere: board, counter and notifications.
- In the rules below, "the user" is the user of the account the merge request belongs to.

### Columns

Every merge request is in exactly one column.

#### My merge requests

- **Feedback to address**: someone else commented on it since the user's last action on it (a commit pushed or a comment of theirs), in a thread that is not resolved. A plain comment, outside any thread, of someone who currently approves the merge request does not count.
- **Approved, ready to merge**: not a draft, approved, and no feedback to address.
- **Waiting**: every other merge request of the user.

#### Others' merge requests

- **Updated since your feedback**: the user commented on it, and commits were pushed after the user's last comment.
- **To review**: the user has not commented on it yet.
- **Waiting for author**: the user commented on it, and no commit was pushed after the user's last comment.

The **action columns** are "Feedback to address", "Updated since your feedback" and "To review".

### Checking

- While the component is enabled, the merge requests of every account are checked **every 60 seconds**.
- An immediate check also happens when the component is enabled, when an account is added, when the computer resumes from sleep and when the network comes back.
- Changes made on GitLab (comment, commit, approval, merge, close) appear at the next check.

### Collapsed island

- The GitLab icon followed by the number of merge requests in the action columns, on the right of the collapsed island, with the other components' counters, in the settings panel order; the clock stays centered.
- More than 99 show as `99+`.
- No merge request in an action column: nothing is shown for the component.

### GitLab tab

- The component adds a "GitLab" tab to the expanded island (spec SKL, "Tabs"). Its header shows the same number as the collapsed counter, when it is not 0.
- On the GitLab tab, the island widens to show the board: two lanes, "My merge requests" above "Others' merge requests", of three columns side by side each, in the order given in "Columns". The island is never wider than its monitor.
- Each column has a header with its name and the number of merge requests in it.
- In a column, merge requests are grouped by project, projects in alphabetical order, under a header with the project's name; the project's group path is shown dimmed before the name.
- Within a project, merge requests are sorted oldest first, except in "Feedback to address", where the one with the most recent feedback comes first.
- A column shows at most 10 merge requests; the next ones are summed up in a last row, "N more".
- An empty column shows "No merge request".
- Each merge request takes one or two lines, with its number (`!123`), its title on one line, cut with an ellipsis when too long, and:
  - for my merge requests: a "draft" tag when it is a draft; in "Feedback to address", the number of new comments and who wrote them; the reviewers by name, highlighted when they approve; the people who approve without being reviewers, by their initials; how long it has been open;
  - for others' merge requests: its author and how long it has been open; in "Updated since your feedback", when the commits were pushed; a **Copy** button on the right when a review command is set (see "Settings").
- Clicking a merge request, outside its Copy button, opens it on GitLab in the default browser.
- Clicking **Copy** puts `<review command> <merge request address>` in the clipboard; the button shows "Copied" for a moment.
- With several accounts, each project header ends with the account (`username@host`), dimmed.

### Notifications

- When a check finds a merge request in an action column where it was not at the previous check, the component sends an island notification (spec NTF): the column's name as title, the project's name as note, `!123` and the merge request's title as text.
- Several merge requests entering an action column at the same check: the most recent one is shown, followed by "and N more".
- The first check after launch, after enabling the component or after adding an account does not notify: merge requests already there are not new.
- Clicking a notification opens its merge request on GitLab in the default browser.
- A "Notify" option, under the component in the settings panel, turns its notifications on or off; on by default; its state persists across restarts.

### Settings

Under the component, while it is checked, besides its accounts and the "Notify" option:

- **Review command**: a text field, empty by default. When it is empty, no Copy button is shown.
- **Projects**: the projects that had open merge requests at the last check, and the ignored ones, each with a checkbox, checked when the project is shown. Unchecking a project ignores it at once; checking it again shows it at the next check, at the latest.
- Both persist across restarts, including while the component is disabled.

### Errors

- An account that needs a sign-in (access withdrawn by the user on GitLab, sign-in expired, application removed by the administrator): the icon is dimmed; the counter sums the other accounts; at the top of the GitLab tab, a row "Sign in to see your merge requests" followed by the account. Clicking it opens that account's sign-in page again. The other accounts are not affected.
- When that sign-in cannot start (the instance no longer knows the application, it does not answer), the settings panel opens on "Add account" for that instance and says why.
- An account whose personal access token expired or was revoked: the same, with the row "Your GitLab token has expired" followed by the account. Clicking it opens the settings panel on "Add account" for that instance, with "Personal access token" chosen; the new token replaces the old one (AC26).
- Network unavailable or GitLab error: the last known counter and board stay shown, the icon dimmed; normal display resumes at the next successful check.
- A check or a sign-in that fails is also written to the log, with its cause (spec LOG); what the component shows is unchanged.

### Disabled

- A disabled GitLab component makes no network request, holds no merge request data and runs no timer (CMP AC10).
- Disabling the component deletes the kept sign-in of every account: enabling it again starts "Add account", as the first time.

## Acceptance criteria

- **AC1** — Given a computer where Notch has never run, when the user checks "GitLab", keeps `https://gitlab.com` and accepts on GitLab's page, then the counter appears, with no other step (no token created, nothing copied).
- **AC2** — Given a self-managed instance where the administrator created an application for Notch as the panel describes it, when the user adds an account with the instance's address and the application's ID and accepts on its page, then the account is listed and its merge requests show.
- **AC3** — Given a self-managed instance, when the user adds an account with an application ID the instance does not know, then the settings panel says so and no account is added.
- **AC4** — Given an instance too old for Notch, when the user adds an account on it, then the settings panel says so, names the oldest version that works, and no account is added.
- **AC5** — Given an address that is not a reachable GitLab instance, when the user adds an account with it, then the settings panel says so and no account is added.
- **AC6** — Given an account was signed in, when the application restarts, then no page opens and the board shows.
- **AC7** — Given a merge request of mine on which someone else commented in an unresolved thread after my last commit, then it is in "Feedback to address"; when I push a commit, then at the next check it leaves that column.
- **AC8** — Given a merge request of mine whose only comment since my last commit is a plain comment, outside any thread, of someone who approves it, then it is not in "Feedback to address".
- **AC9** — Given a merge request of mine that is approved, not a draft and has no feedback to address, then it is in "Approved, ready to merge"; given it is a draft, then it is in "Waiting".
- **AC10** — Given a merge request of someone else that I have not commented on, then it is in "To review"; when I comment on it, then it moves to "Waiting for author"; when its author pushes a commit, then it moves to "Updated since your feedback".
- **AC11** — Given a merge request of someone else that is a draft, or that I approve, then it is on no column.
- **AC12** — Given 2 merge requests in "Feedback to address", 1 in "Updated since your feedback" and 3 in "To review", then the collapsed island shows the GitLab icon and `6`, and the GitLab tab header shows `6`; given none in an action column, then nothing is shown in the collapsed island.
- **AC13** — Given 120 merge requests in the action columns, then the counter shows `99+`.
- **AC14** — Given the expanded island, when the GitLab tab is clicked, then the island widens and shows the two lanes of three columns, each column with its name and count, merge requests grouped by project.
- **AC15** — Given a column with 13 merge requests, then it shows 10 of them followed by "3 more".
- **AC16** — Given the GitLab tab, when a merge request is clicked outside its Copy button, then it opens on GitLab in the default browser.
- **AC17** — Given the review command `/review`, when Copy is clicked on a merge request of someone else, then the clipboard holds `/review` followed by its address, and the button shows "Copied" for a moment; given the review command is empty, then no Copy button is shown.
- **AC18** — Given my merge request with two reviewers, one of whom approves, and an approver who is not a reviewer, then both reviewers are shown by name, the approving one highlighted, and the approver by their initials.
- **AC19** — Given notifications are on, when a merge request enters an action column, then at the next check the island shows a notification (NTF AC1) with the column's name, the project's name, its number and title; when it is clicked, then the merge request opens.
- **AC20** — Given 2 merge requests enter an action column at the same check, then the notification shows the most recent one and "and 1 more".
- **AC21** — Given merge requests in the action columns when the application starts, then no notification is shown for them.
- **AC22** — Given "Notify" is unchecked, when a merge request enters an action column, then the counter and the board update but the island does not expand; the option state survives a restart.
- **AC23** — Given a project unchecked in "Projects", then its merge requests leave the board, the counter and the notifications at once; the choice survives a restart.
- **AC24** — Given two accounts on two instances, then the board holds the merge requests of both, each project header ending with its account, and the counter sums both.
- **AC25** — Given two accounts, one of which loses Notch's access, then within 60 seconds the GitLab tab shows at its top "Sign in to see your merge requests" with that account, the icon is dimmed, the counter sums the other account; when the row is clicked, then that account's sign-in page opens.
- **AC26** — Given an account is signed in, when the user adds it again, then it is listed once.
- **AC27** — Given the network is cut, then the last counter and board stay shown with a dimmed icon; when the network comes back, then they are up to date within 60 seconds, without waiting for the next periodic check.
- **AC28** — Given a merge request is commented on on GitLab, then the board reflects it within 60 seconds.
- **AC29** — Given the component is enabled and the island at rest, then `scripts/measure.ps1 -IdleSeconds 120` meets every P2 budget.
- **AC30** — Given the component is disabled, then no network connection is opened for GitLab and CMP AC10 holds.
- **AC31** — Given the component was enabled and signed in to two accounts, when it is disabled then enabled again, then "Add account" starts and no account is listed until the user signs in.
- **AC32** — Given one account is signed in, when it is removed, then "GitLab" stays checked and the GitLab tab shows "Sign in to see your merge requests"; when it is clicked, then "Add account" starts.
- **AC33** — Given a self-managed instance, when the user adds an account with a personal access token that has the `read_api` scope, then the account is listed and its merge requests show, with no browser sign-in.
- **AC34** — Given a self-managed instance, when the user adds an account with a token that is not valid or lacks the `read_api` scope, then the settings panel says so and no account is added.
- **AC35** — Given an account added with a personal access token, when the token expires or is revoked, then within 60 seconds the GitLab tab shows "Your GitLab token has expired" with that account; when it is clicked and a new token is pasted, then the account is listed once and its merge requests show again.
- **AC36** — Given "Add account" with a self-managed address, then the panel shows the name, redirect URI, confidentiality and scope of the application the administrator has to create, and a link to the instance's personal access token page.
- **AC37** — Given an account added with a personal access token, when the application restarts, then the account's merge requests show and the token is not shown in the settings panel.
- **AC38** — Given an account added with an application ID, when the application is deleted on the instance and the "Sign in to see your merge requests" row is clicked, then the settings panel opens on "Add account" for that instance and says that the instance does not know this application ID.
- **AC39** — Given a self-managed instance reachable at an address other than its own, when the user adds an account with that address, then the settings panel says so, gives the instance's own address, and no account is added.

## Impact on principles

- **P2 exception**: "React to system events rather than polling". GitLab tells an application of changes only through webhooks, which call a public web address that a desktop application does not have. The merge requests are checked every 60 seconds, as Gmail's mailbox is (spec GML). At-rest CPU is measured as P2 defines it for a component with an approved periodic check (AC29).
- Memory share (P2): private memory < 10 MB, private working set < 10 MB. It covers the highest of the measured runs, as GitLab's memory at rest varies from one run to the next (issue #64).
- **P6 exception, self-managed instances only** (approved by the user, issue #42): "no step in an online admin portal" and "no key or identifier to copy". GitLab offers an installed application no way to sign in to a self-managed instance from its address alone: either the instance's administrator creates an application for Notch and the user copies its ID, or the user creates a personal access token and copies it. Other desktop clients of self-managed GitLab ask for the same (e.g. a personal access token). Everything still happens in the settings panel, which shows what to create; no file is edited. On GitLab.com, P6 holds: Notch relies on a registration made once by its author (`docs/maintainer/`).
- **P1**: the sign-in page opens in the default browser; Notch has no web engine.

## Impact on existing specs

- **SKL**: the expanded island gets tabs, and widens for a tab that needs it (SKL "Tabs", AC35 to AC42). GitLab is the first component to add a tab.
- **CMP**: AC9 also lists GitLab among the components disabled on first launch. "Add account" of GitLab asks for the instance's address before signing in and, for a self-managed instance, for an application ID or a personal access token. A component's options may be a text field (review command) and a list of checkboxes (projects), besides checkboxes.
- **NTF**: none; GitLab sends NTF notifications as the mail components do.
- **REL**: continuous integration also provides Notch's GitLab.com application identifier to the release build, so that the released Notch can sign in to GitLab.com.
