# SKL — Island skeleton

## Goal

A black island stuck to the top edge of the primary monitor, which expands on hover and collapses when the mouse leaves. It is the base on which the next modules (media, notifications, indicators) will display their content.

Notch can start by itself when the user signs in to Windows, so that the island is there without launching it by hand.

The island often covers other applications: the user can minimize it to a thin line at the very top of the screen with a pin in the expanded island, and it minimizes by itself while an application is full screen on its monitor.

Its memory at rest depends on what the components show: the number of unread messages, of events, of merge requests. So that the P2 budgets are checked on the same content at every run and on any computer, a measurement build shows a fixed data set instead of the user's accounts.

Its memory at rest also depends on which components are enabled: each one adds its own share. So that adding a component does not eat into a margin the others already used, the memory budget is the base of P2 plus the share of each enabled component.

## Expected behavior

- On launch, a black shape appears at the top of the primary monitor, horizontally centered, stuck to the top edge. Only its bottom corners are rounded.
- Collapsed shape: 200 × 32 DIP, radius 14 DIP.
- Expanded shape: 420 DIP wide, radius 28 DIP; 110 DIP high at least, higher when a component shows content below the clock (spec OTK). A component's tab may make it wider (see "Tabs"), and the settings panel higher (spec CMP).
- The island switches from one shape to the other at once, with no animation: no intermediate shape is drawn.
- Components may show indicators on the left and on the right of the collapsed island, around the clock (specs OTK, OTC).
- Right-clicking the island opens the access menu (spec CMP).
- The expanded island collapses when the mouse leaves it, except while a text field of the settings panel is typed in, and after "Settings…" until the mouse has entered and left it (spec CMP, "Settings in the island").

### Tabs

- A component may add a tab of its own to the expanded island (e.g. GitLab, spec GLB). The **main tab** is what the expanded island shows otherwise: the clock and the components' lists.
- The expanded island always shows a row of tab headers below the clock: "Home" for the main tab first, then the components' tabs in the settings panel order. "Home" is shown even when no enabled component adds a tab. The header of the shown tab is highlighted. The clock stays at the top on every tab.
- Every time the island expands, it shows the main tab, unless the settings panel is open: it then shows the panel (spec CMP, "Settings in the island").
- The settings panel shows in the place of a tab, opened and closed by the gear just left of the clock (spec CMP). While it is shown, no tab header is highlighted.
- While a newer version of Notch is known, the update icon shows just left of the gear (spec UPD, AC14).
- Clicking a tab header shows that tab at once, in a single frame, with no animation. The island takes the size the tab needs, staying centered at the top of the screen; it is never wider than its monitor.
- Clicking a tab header does not take focus.
- A notification (spec NTF) shows no tab header.
- When the component of the shown tab is disabled, the island shows the main tab.
- Showing a tab starts nothing that keeps running: once the island is collapsed, tabs cost nothing (P2).

### Start at sign-in

- Start at sign-in is turned on or off from the settings panel (spec CMP) or by the installer (spec INS).
- It is off by default: a Notch that was never told otherwise does not start at sign-in.
- When it is on, Notch starts at the next Windows sign-in of the same user; when it is turned off, it no longer does. The change takes effect at once, without restarting Notch.
- When Notch starts at sign-in, it starts the copy of Notch that turned the option on (the installed one, or the one the user launched).
- Starting at sign-in affects only the current Windows user.

### Minimizing to a line

- The expanded island shows a pin icon just right of the clock, on every tab. A notification (spec NTF) shows no pin.
- The pin shows the island's state: **pushed in** when the island is in its normal state, **released** when it is minimized, whether by the user or by a full-screen application.
- Clicking the pushed-in pin releases it and minimizes the island: it stays expanded while the mouse is over it; when the mouse leaves, only a thin black line remains, stuck to the top edge of the screen, horizontally centered where the island was.
- Line: 200 × 4 DIP, the width of the collapsed island.
- While minimized, hovering the line shows the island as when it is not minimized: the mouse is over it, so it expands. When the mouse leaves the island, it goes back to the line.
- Clicking the released pin of the island shown this way pushes it in and restores the island's normal state: it no longer goes back to the line when the mouse leaves. This holds over a full-screen application too: the island then stays in its normal state until an application goes full screen again.
- Clicking the pin does not take focus.
- Double-clicking the island neither minimizes nor restores it.
- The minimized state is not kept: Notch always starts with the island in its normal state.
- The line, like the island, never takes focus; outside the line, clicks go through to the windows below.

### Notifications while minimized

- A notification (spec NTF) still shows while the island is minimized: the island appears for the notification, then goes back to the line.
- This holds over a full-screen application too.

### Full-screen applications

- When an application goes full screen, borderless or exclusive, on the island's monitor, the island minimizes as if its pin were released.
- It comes back when that application leaves the foreground (e.g. Alt+Tab) or closes.
- An island the user minimized with the pin before stays minimized when the full-screen application leaves.
- Full-screen detection reacts to system events; it adds no periodic check (P2).

### Simulated notifications (debug builds)

The new mail notification (OTK, "New mail notification") can only be seen with a Microsoft 365 work account and a mail arriving. Debug builds can simulate it, so that the scenarios that depend on it can be tested on any computer.

- In a debug build, the access menu (tray icon or island, spec CMP) has one more entry: **Simulate new mail**. Release builds do not have it.
- Choosing it shows, 10 seconds later, a new mail notification with a sample sender and subject (`Notch (simulated)`, `Simulated new mail`). The delay leaves time to move the mouse away from the island, minimize it or bring a full-screen application to the front.
- The simulated notification is an island notification like a real one (spec NTF): the island expands for 5 seconds, stays expanded while the mouse is over it, then collapses; it never takes focus. When the mouse is over the island at that moment, it waits until the mouse leaves, as a real one does.
- It works without any Microsoft 365 account and whether the Outlook 365 component is enabled or not. It makes no network request, and changes neither the unread counter nor the mail list. Clicking it does nothing.
- It ignores the "Notify on new mail" option: it is an explicit request.
- Choosing the entry again before the notification shows restarts the 10-second delay; only one notification shows.

### Simulated mailboxes (debug builds)

The mailbox display (spec MBX) with two mailboxes, their counters, lists, notifications and error states can only be seen with real accounts. Debug builds can simulate two mailboxes and play a fixed scenario through them, so that the display can be checked on any computer, without anyone at the keyboard.

- A debug build started with `--simulate-mail` shows two simulated mailboxes, "Simulated A" and "Simulated B", with the mailbox display of spec MBX. Release builds ignore the argument.
- They need no account and make no network request. They are not listed in the settings panel and are not saved in the settings; the other components keep their settings.
- Their notifications are always on. Clicking a row or a notification opens nothing; the console shows which message was clicked.
- The scenario plays by itself, each step 10 seconds after the previous one, and the console shows each step as it starts:
  1. Launch: A has 3 unread messages, B has 120; no notification.
  2. A gets 1 new message and B gets 2, at the same time.
  3. A gets 1 new message (B's earlier notification has ended).
  4. A has no unread message left; B's checks fail as if the network were cut.
  5. B needs a sign-in.
- After the last step, the mailboxes stay as they are until Notch quits.

### Debug builds kept apart

A debug build is run on the same computer as an installed Notch, often at the same time. It keeps its own settings and its own sign-ins, so that testing it changes nothing in the installed Notch, and the reverse.

- A debug build keeps its settings (components, options, update checks) apart from a release build's: changing a setting in one leaves the other unchanged. It keeps its own log as well (spec LOG).
- A debug build keeps the sign-ins of its accounts apart from a release build's: signing in, signing out, disabling a component or a refused sign-in in one leaves the accounts of the other unchanged.
- On its first launch, a debug build starts with the first-launch settings and no account, whatever the release build holds.

### Measurement with a fixed data set

The memory budgets of P2 are checked on the island in the state the user leaves it in at the first hover: expanded, its tabs shown, then collapsed. What the components show changes from one day to the next and from one user to the next, so the check uses a fixed data set, the largest content the island can show.

- A **measurement build** is a release build made apart from the delivered one, only to measure. The delivered build does not have the fixed data set.
- A measurement build started with `--fixed-data` enables every component, in the settings panel order, and feeds them the fixed data set instead of their accounts. `--fixed-data=clock,gitlab` enables only the listed components, by their ids; the clock is always enabled.
- The fixed data set fills what each component can show:
  - mail components (Outlook 365, Gmail): 120 unread messages each, so the counter shows `99+`; the 5 listed messages have a sender name and a subject longer than their row;
  - calendar components (Outlook 365 calendar, Google Calendar): one event in progress, then events over the next 7 days, each with a title longer than its row and a location; the times are set from the launch time, so that the island shows the same rows whatever the day, only their times differing;
  - GitLab: two accounts, several projects in several groups, more than 10 merge requests in every column of both lanes, so that every column ends with an "N more" row, and 120 merge requests in the action columns, so that the counter shows `99+`; titles longer than their row, several reviewers and approvers;
  - GitHub issues (spec GHI): several repositories, more than 10 issues in every column of the "GitHub issues" tab, so that every column ends with an "N more" row, and 122 issues in the action columns, so that its counter shows `99+`; titles longer than their row;
  - update checks: no newer release.
- It needs no account and no sign-in. Its components send their requests as with an account, over a secure connection, but to a local server that `scripts/measure.ps1` starts before the measurement and stops after it, and that answers with the fixed data set: no request leaves the computer. Started without that server, the components show what they show when the network is cut.
- The periodic checks of the components happen at the same times as with an account, and each one gets the same data: nothing changes after launch and no notification shows.
- It keeps its settings and sign-ins apart from the delivered build's, as a debug build does: it changes neither.
- `scripts/measure.ps1` measures the measurement build with the fixed data set: at rest, never expanded, then at rest after the tab switches of `--measure-tabs` (AC42). The memory budgets of P2 are checked on the measurement after the tab switches; the never-expanded measurement is shown for information. With a component that has a periodic check enabled, the measurement at rest lasts 120 s.
- The memory budget it checks is the base of P2 plus the share of each component enabled for the measurement, as its spec declares it. It shows that budget next to each figure.
- Asked not to switch tabs, it checks the memory budgets on the never-expanded measurement, so that no run passes without a memory check.
- Given a component id it does not know, it stops before measuring and names that id. When the island quits during a measurement, it stops and says so, with the island's exit code, instead of measuring a process that is gone.
- `scripts/measure.ps1 -Live` measures the delivered release build with the user's own settings and accounts, the same way, and shows the figures for information, without checking them against the budgets. It is the only measurement that includes signing in to the services, which the local server does not replace.

### Scenario with the fixed data set

The behavior of the issues display (spec ISS) over time, issues changing column and notifications, is checked without an account and without anyone looking at the screen.

- A **check build** is a debug build that has the fixed data set. Like a debug build, it logs the issues changing column and the notifications (spec LOG, "Debug build only").
- Started with `--fixed-data`, with its local server started with `--scenario`, it gets from that server the issues of the scenario instead of the fixed data set's GitHub issues, changed at each round:
  1. an issue I opened with no comment, an issue of someone else, an issue I opened, and a pull request I opened;
  2. someone else comments on my first issue;
  3. at the same round, someone else mentions me in a comment of their issue, and comments on my second issue;
  4. I comment on my first issue;
  5. my second issue is closed.
- `scripts/scenario.ps1` builds the check build and the local server, runs the island with GitHub issues and the scenario on a desktop of its own, as `scripts/measure.ps1` does, until the last round, then reads the log and checks each expected line. It shows each expected line with OK, MISSING or OUT OF ORDER, and fails when one is not OK, when the log names the pull request, when a notification comes before round 2's or when the local server could not answer a request. The mouse is never moved.
- Neither measurement moves the mouse.

## Acceptance criteria

- **AC1** — Given the application is running, when nothing happens, then the collapsed island is visible at the top center of the primary monitor.
- **AC2** — Given the collapsed island, when the mouse enters the shape, then it expands at once.
- **AC3** — Given the expanded island, when the mouse leaves the shape, then it collapses at once.
- **AC4** — Given a quick enter then leave, then the island ends collapsed, with no intermediate shape drawn.
- **AC5** — Replaced by AC66 (a text field of the settings panel takes the focus).
- **AC6** — Given a transparent area of the island surface, when it is clicked, then the click reaches the window below.
- **AC7** — Given the application is running, then it appears neither in the taskbar nor in Alt+Tab.
- **AC8** — Given a display at 100 %, 150 % then 200 % scale, then the island is sharp and keeps its DIP dimensions; a scale change at runtime repositions it.
- **AC9** — Replaced by AC57 (the budgets are checked on the fixed data set, after the tab switches).
- **AC10** — Given the island expands and collapses every 700 ms (`notch.exe --measure-toggle`, used by `scripts/measure.ps1`), then the average CPU stays under 2 % of one core.
- **AC11** — Replaced by CMP AC2 (right click opens the menu) and CMP AC3 (Quit exits).
- **AC12** — Given start at sign-in is off, when the user turns it on in the settings panel (CMP AC12) and then signs out and back in to Windows, then Notch starts by itself.
- **AC13** — Given start at sign-in is on, when the user turns it off in the settings panel and then signs out and back in, then Notch does not start.
- **AC14** — Given start at sign-in is on or off, then Notch at rest meets the P2 budgets unchanged (the option costs nothing while the panel is closed).
- **AC15** — Given a debug build, when the menu opens, then it shows "Simulate new mail"; given a release build, then it shows only "Settings…", "Open log" (spec LOG) and "Quit".
- **AC16** — Given a debug build, no Microsoft 365 account and the Outlook 365 component disabled, when "Simulate new mail" is chosen and the mouse leaves the island, then 10 seconds later the island expands with "Notch (simulated)" and "Simulated new mail" for 5 seconds, without taking focus, then collapses; no network request is made.
- **AC17** — Given a debug build and a simulated notification is shown, when the mouse stays over the island, then it stays expanded; when the mouse leaves, then it collapses.
- **AC18** — Given a debug build and a simulated notification has ended, when the island has been at rest for 10 s, then no timer of the simulation is left and the simulated card is released.
- **AC19** — Replaced by AC46 (the pin minimizes the island).
- **AC20** — Given the minimized island, when the mouse enters the line, then the island shows as in its normal state; when the mouse leaves the island, then it goes back to the line.
- **AC21** — Replaced by AC47 (the pin restores the island).
- **AC22** — Given the island was minimized, when Notch restarts, then the island is in its normal state.
- **AC23** — Given the minimized island and notifications on, when a new mail arrives (OTK AC8), then the island shows the notification, then goes back to the line.
- **AC24** — Given an application full screen on the island's monitor, when a notification arrives, then it shows over that application, then the island goes back to the line.
- **AC25** — Given the island in its normal state, when an application goes full screen (borderless or exclusive) on the island's monitor, then the island minimizes.
- **AC26** — Given the island minimized by a full-screen application, when that application leaves the foreground or closes, then the island is back in its normal state.
- **AC27** — Replaced by AC49 (an island minimized with the pin stays minimized).
- **AC28** — Given an application full screen on another monitor than the island's, then the island stays in its normal state.
- **AC29** — Given the island minimized, with the pin or by a full-screen application, at rest for 10 s, then `scripts/measure.ps1` meets every P2 budget.
- **AC30** — Given a debug build started with `--simulate-mail`, then the collapsed island shows the counters `3` and `99+` of the two simulated mailboxes, no notification is shown, and the console shows step 1.
- **AC31** — Given the simulated scenario, then each step starts 10 seconds after the previous one, the console shows it, and the island shows what the step describes, as spec MBX defines it.
- **AC32** — Given the simulated mailboxes, when a row or a notification is clicked, then nothing opens and the console shows the clicked message.
- **AC33** — Given a release build started with `--simulate-mail`, then no simulated mailbox is shown.
- **AC34** — Given a debug build started with `--simulate-mail`, when Notch quits, then the settings file is unchanged by the simulation.
- **AC35** — Given no enabled component adds a tab, when the island expands, then it shows the clock, the "Home" header alone and highlighted below it, then what the expanded island showed before tabs existed.
- **AC36** — Given the GitLab component is enabled (spec GLB), when the island expands, then the headers "Home" and "GitLab" are shown below the clock, "Home" highlighted, and the main tab shows what it showed before.
- **AC37** — Given the expanded island on the main tab, when the "GitLab" header is clicked, then the GitLab tab shows at once, with no intermediate frame, the island resized to it and centered at the top of the screen, and the active window keeps the focus.
- **AC38** — Given the GitLab tab is shown, when the mouse leaves the island and comes back, then the island expands on the main tab.
- **AC39** — Given tabs exist, when a notification shows, then the island shows the clock and the notification card, and no tab header.
- **AC40** — Given the GitLab tab is shown, when the GitLab component is disabled in the settings panel, then the island shows the main tab.
- **AC41** — Given a monitor narrower than the GitLab tab needs, when the GitLab tab is shown, then the island is no wider than the monitor.
- **AC42** — Given tabs were switched several times, when the island has been at rest for 10 s, then `scripts/measure.ps1` meets every P2 budget.
- **AC43** — Given an installed Notch with its settings, when a debug build is launched for the first time, then it shows the first-launch settings; when a component is enabled or disabled in the debug build, then the installed Notch, restarted, shows its own settings unchanged.
- **AC44** — Given an installed Notch signed in to a Gmail account, when a debug build enables Gmail, then it asks for a sign-in; when the debug build disables Gmail, then the installed Notch, restarted, still shows the account without a sign-in.
- **AC45** — Given the island in its normal state, when it expands, then a pushed-in pin shows just right of the clock, on the main tab and on every other tab.
- **AC46** — Given the expanded island in its normal state, when its pin is clicked, then the pin shows released, the island stays expanded while the mouse is over it and the active window keeps the focus; when the mouse leaves, then only a 200 × 4 DIP line remains at the top center of the screen.
- **AC47** — Given the island shown by hovering the line after the pin was released, then its pin shows released; when the pin is clicked, then it shows pushed in, the active window keeps the focus, and the island no longer goes back to the line when the mouse leaves.
- **AC48** — Given the island minimized by a full-screen application, when the mouse enters the line, then the island shows with a released pin; when the pin is clicked, then the island stays in its normal state over that application until an application goes full screen again.
- **AC49** — Given the island minimized with the pin, when an application goes full screen then leaves the foreground, then the island stays minimized.
- **AC50** — Given the island in its normal state or shown by hovering the line, when it is double-clicked outside the pin, then it neither minimizes nor restores.
- **AC51** — Given a notification shows, expanded island or over the line, then the island shows no pin.
- **AC52** — Given a measurement build started with `--fixed-data`, then every component is enabled and shows the fixed data set: `99+` for each mail component and for GitLab, 5 messages in each mail list, an event in progress at the top of each calendar list, and an "N more" row at the bottom of every GitLab column; no sign-in is asked and every request goes to the local server, none leaves the computer.
- **AC53** — Given a measurement build started with `--fixed-data` on two different days, then the island shows the same counters, lists and GitLab board; only the clock and the times shown differ.
- **AC54** — Given a measurement build started with `--fixed-data=clock,gitlab`, then only the clock and GitLab are enabled.
- **AC55** — Given a measurement build started with `--fixed-data` and GitLab enabled, when its periodic check happens, then the island shows the same content as before and no notification shows.
- **AC56** — Given an installed Notch with its settings and accounts, when a measurement build is started with `--fixed-data` and then quits, then the installed Notch, restarted, shows its own settings and accounts unchanged.
- **AC57** — Given the measurement build, when `scripts/measure.ps1` runs, then it shows the figures at rest never expanded and after the tab switches of `--measure-tabs`, and checks the P2 budgets on the figures after the tab switches; with GitLab or another component with a periodic check enabled, the measurement at rest lasts 120 s.
- **AC58** — Given the delivered release build and the user's own accounts, when `scripts/measure.ps1 -Live` runs, then it shows the same figures for information and does not check them against the budgets.
- **AC59** — Given the delivered release build started with `--fixed-data`, then it ignores the argument and starts with its own settings and accounts.
- **AC60** — Given a measurement build started with `--fixed-data` and no local server, then each component with an account shows what it shows when the network is cut.
- **AC61** — Given `scripts/measure.ps1 -Components clock,gitlab`, when it runs, then the memory budgets it shows and checks after the tab switches are the base of P2 plus the share of GitLab declared in spec GLB.
- **AC62** — Given `scripts/measure.ps1` with every component, when it runs, then the memory budgets it shows and checks after the tab switches are the base of P2 plus the shares declared in specs OTK, GML, OTC, GCL and GLB.
- **AC63** — Given `scripts/measure.ps1 -NoTabs`, when it runs, then it checks the memory budgets on the never-expanded figures, and fails when they are over.
- **AC64** — Given `scripts/measure.ps1 -Components clock,unknown`, when it runs, then it stops before any measurement, names `unknown` as an unknown component and fails.
- **AC65** — Given a measurement where the island quits before it is measured, then `scripts/measure.ps1` stops, says the island quit with its exit code, and fails.
- **AC66** — Given an active window (e.g. an editor), when the island is clicked anywhere but in a text field of the settings panel (spec CMP, AC29), its menu not opened, then the active window keeps the focus.
- **AC67** — Given the check build, when `scripts/scenario.ps1` runs, then it shows OK for each of these lines of the log: my first issue enters "Waiting" (round 1), moves to "Reply expected" with a notification (round 2); the issue of someone else enters "Reply expected" and my second issue moves to "Reply expected", with one notification for the most recent and "and 1 more" (round 3); my first issue moves back to "Waiting" (round 4); my second issue leaves the tab (round 5); and no line names the pull request.
- **AC68** — Given the check build, when `scripts/scenario.ps1` runs, then no notification is logged at round 1 (spec ISS AC16), and no request leaves the computer.
- **AC69** — Given the measurement build, when `scripts/measure.ps1` runs, then its local server is started without `--scenario` and the fixed data set is unchanged.

## Impact on existing specs

- **CMP**: the settings panel has the "Start at sign-in" checkbox (CMP AC12 to AC16). In debug builds only, the menu has a fourth entry, "Simulate new mail", after "Quit" (CMP AC2 holds for release builds).
- **INS**: the installer's "Start Notch at sign-in" task turns on the same start at sign-in (AC12).
- **OTK**: unchanged. The simulated notification uses the same island notification as OTK AC8, without its mail check.
- **MBX**: the simulated mailboxes use its display; they make its criteria checkable without an account.
- **NTF**: the simulated notification and the notifications of the simulated mailboxes are NTF notifications. A notification shows no tab header (AC39) and no pin (AC51).
- **GLB**: the GitLab component adds the first tab (AC36 to AC41).
- **MBX, CAL**: their lists are on the main tab, below the "Home" header row instead of right below the clock; nothing else changes. The expanded island is higher by the height of the header row.
- **CMP**: in a debug build, the settings panel shows and changes the debug build's own settings (AC43); release builds are unchanged. The settings panel shows in the island in the place of a tab, opened by a gear left of the clock; the island stays expanded while one of its text fields is typed in, which is the only click that takes the focus (AC66, CMP AC23 to AC34).
- **GML**, **GCL**: in a debug build, the kept sign-ins are the debug build's own (AC44); release builds are unchanged.
- **OTK**, **GML**, **OTC**, **GCL**, **GLB**, **UPD**: none in their behavior; in a measurement build started with `--fixed-data`, they show the fixed data set instead of their accounts (AC52 to AC55).
- **Principles, P2**: the budgets are checked by `scripts/measure.ps1` on a measurement build with the fixed data set, after the tab switches (AC57). The memory budgets become a base, the island with the clock and the update checks, plus a share per enabled component, declared in the component's spec (AC61, AC62).
- **ISS**, **GHI**: their behavior over time is checked by `scripts/scenario.ps1` (AC67, AC68); their behavior is unchanged.
- **LOG**: the check build logs the issues display's changes, as every debug build does (LOG AC17).
- **OTK**, **GML**, **OTC**, **GCL**, **GLB**: each spec declares its component's memory share, private memory and private working set, measured with the fixed data set after the tab switches (AC61, AC62). Their behavior is unchanged.

## Changes

- GitHub issues (spec GHI): the fixed data set also holds GitHub issues.
- Scenario with the fixed data set (AC67 to AC69): the issues display's changes over time are checked by `scripts/scenario.ps1` from the log of a check build, without an account and without anyone looking at the screen.
- Update icon (spec UPD AC14 to AC19): the top row of the expanded island holds the update icon left of the gear while a newer version is known.
- Settings in the island (issue #44, spec CMP AC23 to AC34): the expanded island has a gear left of the clock, the settings panel shows in the place of a tab, and a click in one of its text fields takes the focus, so that the user can type. AC5 is replaced by AC66, which keeps it for every other click.

- Memory budget per component (AC61 to AC65, issue #46): one fixed memory budget for the whole island left less margin to each new component. The budget is now the base of P2 plus a share per enabled component. `scripts/measure.ps1` also no longer passes a run that checked no memory budget, nor one whose island quit.

- Measurement with a fixed data set (section "Measurement with a fixed data set", AC52 to AC60, issue #46): the memory measured at rest depended on the user's mail, events and merge requests, and was taken on an island never expanded. AC9 is replaced by AC57.

- The island is minimized and restored with a pin right of the clock instead of a double-click (AC45 to AC51, issue #45). AC19, AC21 and AC27 are replaced; AC29 now names the pin instead of the double-click.

- Tabs in the expanded island (section "Tabs", AC35 to AC42, issue #42), so that a component can show content that does not fit below the clock, such as the GitLab board (spec GLB).
- Debug builds keep their settings and sign-ins apart from release builds (AC43, AC44), so that testing a debug build leaves the installed Notch unchanged. AC35 to AC42 are taken by the tabs of the expanded island, delivered with spec GLB.
- Notifications are shown by spec NTF (issue #28); a simulated notification that arrives while the mouse is over the island now waits until the mouse leaves instead of not showing.
- Minimizing to a line, by double-click or when an application goes full screen (AC19 to AC29, issue #16).
- Simulated notifications in debug builds (AC15 to AC18), to test the notification scenarios without a Microsoft 365 account (issue #19).
- Start at sign-in (AC12 to AC14, with CMP AC12 to AC16).
- The spring animation is removed. Each frame costs 1.5 to 2.5 ms of CPU whatever its content, and an animation draws about 15 of them: 3 to 5 % of one core while expanding and collapsing, over the P2 budget (measurements in `specs/OTC_outlook365_calendar/tasks.md`).
