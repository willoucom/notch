# GCL — Google Calendar component

Depends on: CMP (components and settings panel), CAL (calendar display), GML (Google sign-in)

## Goal

Show the next events of the user's Google calendars, of one or several Google accounts, in the island, with the calendar display of spec CAL: the next event in the collapsed island when it is about to start or in progress, and the next events in the expanded island, each opening in Google Calendar on the web.

## Expected behavior

### Component

- "Google Calendar" is a component of its own in the settings panel, independent of the Gmail component and of the Outlook 365 components: any of them can be enabled without the others.
- Disabled on first launch, like Gmail: enabling it signs in (CMP AC9).

### Account and access

- Each account is a Google account: a personal account or a Google Workspace account, as for Gmail.
- The calendar of an account is its primary calendar.
- On top of the events spec CAL leaves out, Google Calendar's working location, out of office and focus time entries are not listed: they are not meetings.
- Access is read-only on the events of the user's own calendar.
- **The user configures nothing**: no step in a Google console, no file to edit, no key to copy. Checking "Google Calendar" in the settings panel is enough.
- Signing in works as for Gmail (spec GML, "Account and access"): Google's sign-in and consent page opens in the default browser, the user picks the account there, and access is silent afterwards, including after a restart.
- Several accounts can be signed in at the same time, with no limit on their number. They are listed under "Google Calendar" in the settings panel, where the user adds and removes them (CMP AC17 to AC19).
- Google Calendar keeps its own accounts: signing in, adding or removing an account in one of Gmail and Google Calendar does not change the other. The user may sign in to the same Google account in both.
- Adding an account that is already signed in does not list it twice: its new sign-in replaces the previous one.
- Removing the last account leaves the component enabled, with no account: the expanded island shows the sign-in text, and clicking it opens Google's sign-in page.
- Notch stores no password. Event data (title, times, location, link) is kept in memory only.
- A Google Workspace organization may block applications it has not approved, as for Gmail: with no account signed in, the island then shows the approval text; with accounts already signed in, a blocked sign-in changes nothing for them and adds no row.

### Checking the calendar

- While the component is enabled, the calendar of every account is checked **every 5 minutes**.
- An immediate check also happens when the component is enabled, when an account is added, when the computer resumes from sleep and when the network comes back.
- Events added, moved or cancelled elsewhere appear at the next check.
- A check or a sign-in that fails is also written to the log, with its cause (spec LOG); what the component shows is unchanged.

### Display

The events shown, the collapsed indicator, the list, the several accounts and the error states are the calendar display of spec CAL, with:

- icon: a calendar icon that tells Google Calendar apart from Outlook 365 calendar at a glance;
- sign-in needed, refused or withdrawn by the user in their Google account: "Sign in to see your Google Calendar";
- application blocked by the user's Google Workspace organization: "Your organization requires an administrator to approve Notch";
- signing in again opens Google's sign-in page;
- an event opens in Google Calendar on the web, in its own account.

### Disabled

- A disabled Google Calendar component makes no network request, holds no event data and runs no timer (CMP AC10).
- Disabling the component deletes the kept sign-in of every one of its accounts: enabling it again opens Google's sign-in page, as the first time. The sign-ins of the Gmail component are kept.

## Acceptance criteria

- **AC1** — Given the component is enabled for the first time, then Google's sign-in and consent page opens once in the default browser; given it was accepted, when the application restarts, then no page opens.
- **AC2** — Given a computer where Notch has never run, when the user checks "Google Calendar" and accepts on Google's page, then the next events appear, with no other step (no Google console action, no file edited).
- **AC3** — Given a personal Google account and a Google Workspace account, then each one works.
- **AC4** — Given no account signed in and a Google Workspace organization that blocks Notch, when the user signs in, then the expanded island shows the approval message; given an administrator approved Notch, when the user clicks it, then the events appear.
- **AC5** — Given only "Google Calendar" is enabled, then it works without Gmail and without the Outlook 365 components, and the reverse holds.
- **AC6** — Given Gmail and Google Calendar are both signed in to the same account, when the account is removed from Google Calendar, or Google Calendar is disabled, then Gmail still shows that account's mail without a new sign-in; and the reverse holds.
- **AC7** — Given 5 events in the next 7 days in the primary calendar, when the island expands, then it shows the 3 next ones as spec CAL defines it (CAL AC1).
- **AC8** — Given an event starts in 10 minutes, then the collapsed island shows the Google Calendar icon and `10 min` on the left (CAL AC4).
- **AC9** — Given the expanded list, when a row is clicked, then that event opens in Google Calendar on the web in the default browser, in its own account.
- **AC10** — Given an event is added in Google Calendar on the web, then it appears within 5 minutes.
- **AC11** — Given the user withdraws Notch's access in their Google account, then within 5 minutes the expanded island shows "Sign in to see your Google Calendar"; when the user clicks it and accepts again, then the events come back.
- **AC12** — Given the network is cut, then the last list stays shown and nothing is shown for the component in the collapsed island; when the network comes back, then the list is up to date within 60 seconds, without waiting for the next periodic check.
- **AC13** — Given Outlook 365 calendar and Google Calendar are both enabled, an event in progress in one and an event starting in 10 minutes in the other, then the collapsed island shows only the second one's icon and `10 min` (CAL AC11), and the expanded island shows both lists in the settings panel order.
- **AC14** — Given two accounts, when the user adds the second one with "Add account", then both are listed under "Google Calendar" in the settings panel and the island shows the events of both (CAL AC14).
- **AC15** — Given two accounts, when one is removed in the settings panel, then the island shows only the other one's events; when the application restarts, then the removed account is still signed out.
- **AC16** — Given the component was enabled and signed in to two accounts, when it is disabled then enabled again, then Google's sign-in page opens again and no account is listed until the user signs in.
- **AC17** — Given the component is enabled and the island at rest, then `scripts/measure.ps1 -IdleSeconds 120` meets every P2 budget.
- **AC18** — Given the component is disabled, then no network connection is opened for Google Calendar and CMP AC10 holds.
- **AC19** — Given a working location, an out of office entry and a focus time entry in the next 7 days, then none of them is listed nor shown in the collapsed island.

## Impact on principles

- **P2 exception**: "React to system events rather than polling". Google Calendar sends its push notifications to an HTTPS server with a valid SSL certificate (<https://developers.google.com/workspace/calendar/api/guides/push>); a desktop application has none. The calendar is checked every 5 minutes, as in OTC, one small request per account and per check. Between checks, the collapsed indicator follows the clock (spec CAL).
- At-rest CPU is measured as P2 defines it for a component with an approved periodic check.
- Memory share (P2): private memory < 3 MB, private working set < 3 MB.
- **P6**: reading calendar events is a "sensitive" Google access, which needs Google's verification of the application before any Google account can grant it outside its test users (<https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification>). As for Gmail, P6 holds once the author of Notch has had Notch verified by Google (issue #26); until then, the component works only for the test users the author declared to Google.
- **P1**: Google's sign-in page opens in the default browser, as for Gmail.

## Impact on existing specs

- **CMP**: AC9 also lists Google Calendar among the components disabled on first launch; Google Calendar lists its accounts in the panel (CMP AC17 to AC19).
- **CAL**: a second calendar component uses its display, the first one with several accounts.
- **GML**: none for the user; Gmail keeps its own accounts. Notch's registration with Google gains the Google Calendar API and its read-only events access (`docs/maintainer/gmail-registration.md`).
- **REL**: none; the Google application identifier that continuous integration already decrypts is the same.
