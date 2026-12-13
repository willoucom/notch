# ISS — Issues display

Depends on: CMP (components and settings panel), SKL (island skeleton, tabs), NTF (notifications), KBN (kanban board)

## Goal

Every component that shows the issues of a service (GitHub issues, spec GHI; later GitLab and Jira) shows the open issues that concern the user the same way: a counter of the issues waiting for the user in the collapsed island, and a tab in the expanded island, on a board whose columns say what each issue waits for: a reply of the user, their work, or someone else. The user reads the issues of every service alike, apart from the service's pull requests or merge requests, which other components show.

## Expected behavior

### What each source gives

A **source** is a component that shows its service's issues with this display. It gives:

- its name, which is the name of its tab (e.g. "GitHub issues"), and its icon;
- which accounts it reads, how the user signs in and when its issues are checked: these stay in the source's own spec;
- for each issue: its project, its reference (e.g. `#123`), its title, its author, when it was opened, its comments with their authors, the mentions of the user, its assignees and its address.

Everything else below is the same for every source.

### Which issues

For each account of the source, the display holds the open issues of the account's user in these sets:

- **My issues**: the issues they opened or are assigned to.
- **Issues I commented on**: the issues they commented on.
- **Issues I am mentioned in**: the issues in which someone mentioned them.

- An issue in several sets is shown once.
- Only issues: the service's pull requests or merge requests are not shown.
- A closed issue leaves the display at the next check.
- In the rules below, "the user" is the user of the account the issue belongs to. The user's **last action** on an issue is their latest comment on it, or its opening when they opened it and have not commented on it.

### Columns

Every issue is in exactly one column, in this order:

- **Reply expected**: someone else commented on it after the user's last action; or someone mentioned the user in it and the user has not commented on it since. On an issue the user has no last action on, only a mention makes a reply expected.
- **Assigned to you**: assigned to the user, and no reply expected.
- **Waiting**: every other issue.

The **action columns** are "Reply expected" and "Assigned to you".

### Collapsed island

- The source's icon with an issue mark, followed by the number of issues in the action columns, on the right of the collapsed island, with the other components' counters, in the settings panel order; the clock stays centered.
- More than 99 show as `99+`.
- No issue in an action column: nothing is shown for the source.

### Issues tab

- The source adds a tab named by it to the expanded island (spec SKL, "Tabs"). Its header shows the same number as the counter, when it is not 0.
- The tab shows a kanban board (spec KBN), which gives its layout, its project headers, its "N more" rows and its rows of accounts in error. What follows is the display's own.
- One lane, "Issues", with the three columns in the order given in "Columns".
- Within a project, issues are sorted oldest first, except in "Reply expected", where the one with the most recent reply or mention comes first.
- An empty column shows "No issue".
- Each issue shows its reference and its title, and on its second line its author and how long it has been open; in "Reply expected", the number of new comments and who wrote them, or who mentioned the user.
- Clicking an issue opens it on its service in the default browser.
- Issues have no Copy button.
- With several accounts, each project header ends with the account as the source names it.

### Notifications

- When a check finds an issue in an action column where it was not at the previous check, the source sends an island notification (spec NTF): the column's name as title, the project's name as note, the issue's reference and title as text.
- Several issues entering an action column at the same check: the most recent one is shown, followed by "and N more".
- The first check after launch, after enabling the source, after adding an account or after an issue set is checked again does not notify: issues already there, or coming back, are not new.
- Clicking a notification opens its issue on its service in the default browser.

### Settings

Under the source in the settings panel, while it is checked, besides its own options:

- **My issues**, **Issues I commented on** and **Issues I am mentioned in**: three checkboxes, checked by default. Unchecking one removes its issues from the display at once, except those that another checked set still holds; checking it again shows them at the next check, at the latest.
- **Notify**: turns the source's notifications on or off; on by default.
- Their state persists across restarts, including while the source is disabled.
- With none of the three sets checked, the source shows no counter and no tab, and reads no issue.

### Errors

- An account that needs a sign-in: the source's icon, when shown, is dimmed; the counter sums the other accounts; at the top of the tab, a row "Sign in to see your issues" followed by the account. Clicking it starts the sign-in for that account, as the source's spec describes. The other accounts are not affected.
- Network unavailable or service error: the last known counter and board stay shown, the icon dimmed; normal display resumes at the next successful check.
- A check that fails is written to the log, with its cause (spec LOG).

### Disabled

- A disabled source shows no counter and no tab, and holds no issue data (CMP AC10).

## Acceptance criteria

- **AC1** — Given a source enabled with a signed-in account, when the island expands, then its tab header is shown; given the source disabled, then its tab header is not shown.
- **AC2** — Given the source's tab, when it is clicked, then the island widens and shows the lane "Issues" with the columns "Reply expected", "Assigned to you" and "Waiting", each with its name and count, issues grouped by project.
- **AC3** — Given an issue I opened, when someone else comments on it, then at the next check it is in "Reply expected"; when I comment on it, then at the next check it leaves that column.
- **AC4** — Given an issue of someone else in which I am mentioned and that I have not commented on since, then it is in "Reply expected".
- **AC5** — Given an issue assigned to me with no reply expected, then it is in "Assigned to you", even after someone else comments on it while I have not acted on it; given an issue I opened, not assigned to me, with no reply expected, then it is in "Waiting".
- **AC6** — Given an issue that is mine and that I commented on, then it is shown and counted once.
- **AC7** — Given a pull request or merge request I opened, then it is not in the source's tab.
- **AC8** — Given an issue in the source's tab, when it is closed, then at the next check it leaves the tab and the counter.
- **AC9** — Given two issues in "Reply expected" in one project, then the one with the most recent reply comes first; given two issues in "Waiting" in one project, then the oldest comes first.
- **AC10** — Given an issue in "Reply expected", then its second line shows its author, how long it has been open, the number of new comments and who wrote them; when it is clicked, then it opens on its service in the default browser.
- **AC11** — Given an empty column, then it shows "No issue".
- **AC12** — Given 2 issues in "Reply expected" and 1 in "Assigned to you", then the collapsed island shows the source's icon with the issue mark and `3`, and the tab header shows `3`; given none in an action column, then nothing is shown for the source in the collapsed island.
- **AC13** — Given 120 issues in the action columns, then the counter shows `99+`.
- **AC14** — Given "Notify" is on, when an issue enters an action column, then at the next check the island shows a notification (NTF AC1) with the column's name, the project's name, the issue's reference and title; when it is clicked, then the issue opens.
- **AC15** — Given 2 issues enter an action column at the same check, then the notification shows the most recent one and "and 1 more".
- **AC16** — Given issues in the action columns when the application starts, then no notification is shown for them.
- **AC17** — Given "Notify" is unchecked, when an issue enters an action column, then the counter and the board update but the island does not expand; the option state survives a restart.
- **AC18** — Given "Issues I commented on" unchecked, then an issue I only commented on leaves the tab and the counter at once, and an issue I opened and commented on stays; the choice survives a restart.
- **AC19** — Given the three issue sets unchecked, then no counter and no tab header are shown for the source.
- **AC20** — Given two accounts, then the board holds the issues of both, each project header ending with its account, and the counter sums both.
- **AC21** — Given two accounts, one of which loses Notch's access, then at the next check the tab shows at its top "Sign in to see your issues" with that account, the source's icon is dimmed and the counter sums the other account; when the row is clicked, then the sign-in starts, as the source's spec describes.
- **AC22** — Given the network is cut, then the last counter and board stay shown with a dimmed icon; when the network comes back, then they are up to date at the next check.
- **AC23** — Given "Issues I commented on" unchecked then checked again, when the next check brings its issues back into an action column, then no notification is shown for them.

## Impact on principles

- Memory share (P2): the display has no share of its own. Its issues are counted in the share of each source, declared in the source's spec.
- **P2**: the display adds no periodic check: its issues are read at the checks of its source, approved in the source's spec.

## Impact on existing specs

- **KBN**: what the user sees is unchanged; a source gives the board what a component gives. The relative times move to the board, so that every board writes them the same way (KBN design "Modules").
- **CMP**: none; the issue sets and "Notify" are checkboxes under a component, as CMP allows.
- **NTF**: none; a source sends NTF notifications as the other components do.
