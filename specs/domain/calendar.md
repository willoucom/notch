# Calendar

The calendar domain displays the next events of the calendars of the user, the number of their current events, and a notification at each reminder of an event. It relies on the [application](../structural/app.md), on the [island](../structural/island.md), on the [panel](../structural/panel.md), on the [options](../structural/options.md) and on the [design system](../../design-system/README.md).

## Use cases

- The user chooses which of their calendars are watched.
- The user sees their next events, all watched calendars together.
- The user sees how many current events they have, all watched calendars together.
- The user is notified of an event at each of its reminders.
- The user opens an event in the web calendar of its data source.
- The user adds and removes accounts.

## Data sources

| Data source | Data provided, in the terms of the domain |
| --- | --- |
| Google Calendar | The sign-ins, the calendars, the events and the reminders of Google accounts |
| Outlook Calendar | The sign-ins, the calendars, the events and the reminders of Microsoft accounts, personal, work or school |

## Feature: Account

### Definition

An account is an account of a data source, identified by this data source and by its address, that the user has added to the calendar domain. The feature covers its sign-in, from its addition to its removal.

### Life cycle

- **C1.** While none, when its data source provides an accepted sign-in for its address, the account shall be Connected. Verification: T1, L4.
- **C2.** While none, when the application starts and a kept sign-in of its data source exists for its address, the account shall be Connected. Verification: T2.
- **C3.** While Connected, when its data source provides a refusal of its kept sign-in, the account shall be Disconnected. Verification: T3.
- **C4.** While Disconnected, when its data source provides an accepted sign-in for its address, the account shall be Connected. Verification: T4.
- **C5.** While Connected, when the user clicks the button that removes the account, the account shall be none. Verification: T5, L5.
- **C6.** While Disconnected, when the user clicks the button that removes the account, the account shall be none. Verification: T6.

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Accepted sign-in | The data source, when the user accepts on its sign-in screen | The address of the account, and what gives access to its calendars |
| Declined sign-in | The data source, when the user declines on its sign-in screen, or closes the sign-in window of Windows | None |
| Refusal of a kept sign-in | The data source, during a check, when the kept sign-in has expired or is revoked | The address of the account |
| Kept sign-ins | The Credential Manager of Windows, when the application starts | One per account, with the date and the time of the addition of the account, or none |

#### Rules

The sign-in screen of Google Calendar is its sign-in page, opened in the default browser. The sign-in screen of Outlook Calendar is the sign-in window of Windows.

- **F1.** When the user clicks the button that adds an account of a data source, the calendar domain shall open the sign-in screen of this data source. Verification: T7, T49.
- **F2.** When the data source provides an accepted sign-in, the calendar domain shall keep it in place of the kept sign-in of the same data source and of the same address. Verification: T1, T4, L4.
- **F3.** If the data source provides a declined sign-in, then the calendar domain shall change neither the accounts nor the kept sign-ins. Verification: T8.
- **F4.** When an account becomes none, the calendar domain shall delete its kept sign-in. Verification: T5, T6, L5.
- **F5.** The calendar domain shall ask the user, on the sign-in screen, for no other access than reading their calendars and their events. Verification: Review.
- **F6.** When the user has accepted or declined on the sign-in page of Google Calendar, the calendar domain shall display in the browser a page with the text `You can close this page and go back to Notch.` Verification: Review.
- **F7.** The calendar domain shall order the accounts by the date and the time of their addition, from the oldest to the most recent. Verification: T2.

### Display

- **A1.** The calendar domain shall add to the options one group box of the design system, `Calendar`, which contains, in this order: for each account, in their order, one button, with the text `Remove` followed by a space, the address of the account, a space and the name of its data source in parentheses, then the switches of the calendars of this account; one button, with the text `Add a Google account`, which adds an account of Google Calendar; one button, with the text `Add an Outlook account`, which adds an account of Outlook Calendar. Verification: T2, T9, T40.
- **A2.** While an account is Disconnected, the calendar domain shall display in the tab `Calendar`, above the events, one event item of the design system, with the title `Sign in again to see the events`, without time left, with the address of the account as calendar and in Red. Verification: T3.
- **A3.** When the user clicks the event item of a Disconnected account, the calendar domain shall open the sign-in screen of its data source, for the address of this account. Verification: T10, T50.

### Tests

The test bench sets the data received, and stands in for the data sources, for the kept sign-ins, for the default browser and for the sign-in window of Windows. The options and the tab `Calendar` are observed in the panel, displayed with the corresponding tab selected. An account is given by its address; its data source is Google Calendar, unless stated otherwise. The data source of an account provides what the tests say of this account. In the fixed data, the accounts and the kept sign-ins are in the order of the addition of the accounts, every kept sign-in is accepted by its data source, and the accounts have neither calendar nor event, unless stated otherwise.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T1 | C1, F2 | Application started; no account | The data source provides an accepted sign-in for `ada@example.com` | `ada@example.com` is Connected; its kept sign-in is the provided one |
| T2 | C2, F7, A1 | Kept sign-ins of `bob@example.com`, whose data source is Outlook Calendar, and `ada@example.com` | Start the application | Both accounts are Connected; the group box `Calendar` contains the buttons `Remove bob@example.com (Outlook Calendar)`, `Remove ada@example.com (Google Calendar)`, `Add a Google account`, `Add an Outlook account`, in this order |
| T3 | C3, A2, A4 | Application started; `ada@example.com` Connected | The data source provides a refusal of the kept sign-in of `ada@example.com` | `ada@example.com` is Disconnected; the tab `Calendar` contains one event item, with the title `Sign in again to see the events`, without time left, with the calendar `ada@example.com`, in Red |
| T4 | C4, F2 | Application started; `ada@example.com` Disconnected | The data source provides an accepted sign-in for `ada@example.com` | `ada@example.com` is Connected; its kept sign-in is the provided one; the tab `Calendar` contains no event item |
| T5 | C5, F4 | Application started; `ada@example.com` Connected | The user clicks `Remove ada@example.com (Google Calendar)` | The account is none; its kept sign-in no longer exists; the group box `Calendar` contains only the buttons `Add a Google account` and `Add an Outlook account` |
| T6 | C6, F4, A4 | Application started; `ada@example.com` Disconnected | The user clicks `Remove ada@example.com (Google Calendar)` | The account is none; its kept sign-in no longer exists; the panel has no tab `Calendar` |
| T7 | F1 | Application started; no account | The user clicks `Add a Google account` | The sign-in page of Google Calendar is opened in the default browser |
| T8 | F3 | Application started; `ada@example.com` Connected; sign-in page opened by `Add a Google account` | Google Calendar provides a declined sign-in | `ada@example.com` is the only account, Connected; its kept sign-in has not changed |
| T9 | A1, A4 | No kept sign-in | Start the application | The options contain the group box `Calendar`, with only the buttons `Add a Google account` and `Add an Outlook account`, in this order; the panel has no tab `Calendar` |
| T10 | A3 | Application started; `ada@example.com` Disconnected | The user clicks the event item of `ada@example.com` | The sign-in page of Google Calendar, for the address `ada@example.com`, is opened in the default browser |
| T49 | F1 | Application started; no account | The user clicks `Add an Outlook account` in the group box `Calendar` | The sign-in window of Windows is opened for Outlook Calendar |
| T50 | A3 | Application started; `ada@example.com`, whose data source is Outlook Calendar, Disconnected | The user clicks the event item of `ada@example.com` | The sign-in window of Windows is opened for Outlook Calendar, for the address `ada@example.com` |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L4 | C1, F2 | Application started; `ada@example.com` Connected | Outlook Calendar provides an accepted sign-in for `ada@example.com` | There are two accounts `ada@example.com`, in this order: the one of Google Calendar, then the one of Outlook Calendar, both Connected; the kept sign-in of the one of Google Calendar has not changed; the kept sign-in of the one of Outlook Calendar is the provided one |
| L5 | C5, F4 | Application started; two accounts `ada@example.com` Connected, in this order: the one of Google Calendar, then the one of Outlook Calendar | The user clicks `Remove ada@example.com (Google Calendar)` | The account of Google Calendar is none and its kept sign-in no longer exists; the account of Outlook Calendar is Connected and its kept sign-in has not changed |

## Feature: Event

### Definition

An event is an entry of a calendar of an account, with a start and an end. The feature covers the check of the accounts and the display of the next events.

### Life cycle

The known events are the ones that the last successful check of each Connected account, since it became Connected, provided, that F17 does not exclude, and whose end is later than the local time. They are in the order of their start. The next events are the first five known events, all accounts together.

An event is in progress from its start, included, to its end, excluded.

- **C7.** While none, when the event becomes one of the next events, the event shall be Displayed. Verification: T11, T13, T14.
- **C8.** While Displayed, when the event is no longer one of the next events, the event shall be none. Verification: T13, T14, T16, T17.

### Function

#### Data received

| Data | Origin | Possible values |
| --- | --- | --- |
| Calendars of an account | The data source, at each check | From Google Calendar, the calendars that the user has checked in its list of calendars; from Outlook Calendar, all the calendars of the account; or none |
| Name of a calendar | The calendar | The name that the user has given to it in the data source, or its own name when they have given none |
| Events of a calendar | The data source, at each check | The events that have not ended, each occurrence of a recurring event being an event; from Outlook Calendar, only the ones that start less than 30 days after the check |
| Title | The event | A text, or none |
| Start, end | The event | A date and a time; a date without a time for an all-day event |
| Status | The event | Confirmed, tentative, cancelled |
| Answer of the user | The event | Accepted, tentative, declined, not answered, or none when the event has no guest |
| Kind | The event | Meeting, working location, out of office, focus time, or another kind. From Outlook Calendar, the kind is out of office when the event is shown as `oof`, working location when it is shown as `workingElsewhere`, and meeting otherwise |
| Reminders | The event | The times, before the start or at the start, at which the data source must remind the user of the event with a notification: the ones of the event, or the default ones of its calendar when the event uses them; or none. The reminders by email are not provided |
| Link | The event | The URL that opens the event in the web calendar of the data source. From Google Calendar, it opens the event in its account. From Outlook Calendar, it is `https://outlook.live.com/calendar/item/` for a personal account, or `https://outlook.office365.com/calendar/item/` for a work or school account, followed by the URL-encoded identifier of the event |
| Local time | The clock of Windows, in the time zone of Windows | A date and a time, to the second |
| End of sleep | Windows | None |
| Return of the network | Windows, when the computer gets access to the Internet back | None |

#### Rules

A check asks the data source of every Connected account for the calendars and the events of this account. The check of an account succeeds when its data source provides its calendars and the events of all of them; otherwise it fails.

- **F8.** The calendar domain shall order the calendars that the last successful check of each Connected account provided by the order of their accounts, then, in an account, in the order in which the data source provides them. Verification: T11.
- **F9.** The calendar domain shall give each Watched calendar an item color of the design system by its place among the Watched calendars, in the order of the calendars: Blue, Red, Green, Yellow, Violet, then Blue again and so on. Verification: T11, T41, T42, T43.
- **F10.** When the application starts, the calendar domain shall run a check. Verification: T11.
- **F11.** When 5 minutes have passed since the last check, the calendar domain shall run a check. Verification: T13.
- **F12.** When an account becomes Connected, the calendar domain shall run a check. Verification: T18.
- **F13.** When the computer resumes from sleep, the calendar domain shall run a check. Verification: T19.
- **F14.** When the network returns, the calendar domain shall run a check. Verification: T20.
- **F15.** If the check of an account fails without a refusal of its kept sign-in, then the calendar domain shall keep the calendars and the known events of this account, without displaying any message. Verification: T21.
- **F16.** The calendar domain shall keep the calendars and the events in memory only, except the identifiers that F19 describes. Verification: Review.
- **F17.** The calendar domain shall exclude from the known events the events of the Unwatched calendars, the all-day events, the cancelled events, the events that the user has declined, and the events whose kind is working location, out of office or focus time. Verification: T23, T41, T42, T43, T48.

### Display

- **A4.** While at least one account is Connected or Disconnected, the calendar domain shall add to the panel one tab, with the title `Calendar` and the icon `assets/calendar.svg`, at the root of the repository. Verification: T3, T6, T9, T11.
- **A5.** While an event is Displayed, the calendar domain shall display it in the tab `Calendar` as an event item of the design system, with its title, its time left, the name of its calendar and the color of its calendar. Verification: T11.
- **A6.** The calendar domain shall display the events in the order of the known events. Verification: T11, T13.
- **A7.** While an event is in progress, its time left shall be `now`. Verification: T11, T15.
- **A8.** While the start of an event is later than the local time and on the current day of the local time, its time left shall be `in`, followed by the duration until its start, rounded up to the minute, in the form `15 min` below one hour, `6 h` for a whole number of hours, `1 h 30 min` otherwise. Verification: T11, T14.
- **A9.** While the start of an event is on the day after the current day of the local time, its time left shall be `tomorrow`. Verification: T11.
- **A10.** While the start of an event is on a later day than the day after the current day of the local time, its time left shall be `in`, followed by the number of days from the current day to the day of its start, and by `days`. Verification: T12.
- **A11.** When the user clicks the event item of an event, the calendar domain shall open its link in the default browser. Verification: T22.
- **A12.** If an event has no title, then the calendar domain shall display `No title` in its place. Verification: T24.

### Tests

The tests of this feature follow the rules of the tests of the feature Account. The local time is 2 March 2026 10:00:00, unless stated otherwise. The calendars that the data sources provide are `Personal`, then `Tennis club` for `ada@example.com`; `Work` for `bob@example.com`. They are Watched, unless stated otherwise. A given event that is Displayed or known was provided by the last check, which succeeded. The events are confirmed meetings without guest, unless stated otherwise. The events of the fixed data are:

| Event | Calendar | Title | Start, in the time zone of Windows | End, in the time zone of Windows | Reminders | Link |
| --- | --- | --- | --- | --- | --- | --- |
| E1 | `Work` | `Meeting` | 2 March 2026 09:30:00 | 2 March 2026 10:30:00 | 10 minutes before | `https://example.com/1` |
| E2 | `Personal` | `Dentist` | 2 March 2026 10:15:00 | 2 March 2026 11:00:00 | 10 minutes before | `https://example.com/2` |
| E3 | `Work` | `Review` | 2 March 2026 11:30:00 | 2 March 2026 12:00:00 | 60 minutes before and 10 minutes before | `https://example.com/3` |
| E4 | `Tennis club` | `Tennis lesson` | 2 March 2026 16:00:00 | 2 March 2026 17:00:00 | None | `https://example.com/4` |
| E5 | `Personal` | `School` | 3 March 2026 09:00:00 | 3 March 2026 10:00:00 | None | `https://example.com/5` |
| E6 | `Personal` | `General meeting` | 14 March 2026 18:00:00 | 14 March 2026 20:00:00 | None | `https://example.com/6` |

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T11 | C7, F8, F9, F10, A4, A5, A6, A7, A8, A9 | Kept sign-ins of `ada@example.com` and `bob@example.com`; events E1, E2, E3, E4, E5, E6 | Start the application | The panel has a tab with the title `Calendar` and an icon; it contains five event items, in this order: `Meeting`, `now`, `Work`, in Green; `Dentist`, `in 15 min`, `Personal`, in Blue; `Review`, `in 1 h 30 min`, `Work`, in Green; `Tennis lesson`, `in 6 h`, `Tennis club`, in Red; `School`, `tomorrow`, `Personal`, in Blue |
| T12 | A10 | Kept sign-in of `ada@example.com`; event E6 | Start the application | The tab `Calendar` contains one event item, with `General meeting` and `in 12 days` |
| T13 | C7, C8, F11, A6 | Application started; `ada@example.com` and `bob@example.com` Connected; E2, E3, E4, E5 and E6 Displayed; E1 added to its calendar since the last check | 5 minutes pass since the last check | The tab `Calendar` contains E1, E2, E3, E4, E5, in this order |
| T14 | C7, C8, A8 | Application started; `ada@example.com` and `bob@example.com` Connected; known events E1, E2, E3, E4, E5, E6; local time 2 March 2026 10:29:59 | The local time reaches 10:30:00, without a check | The tab `Calendar` contains E2, E3, E4, E5, E6, in this order; the time left of E3 is `in 1 h` |
| T15 | A7 | Application started; `ada@example.com` Connected; E2 Displayed; local time 2 March 2026 10:14:59 | The local time reaches 10:15:00, without a check | The time left of E2 is `now` |
| T16 | C8 | Application started; `ada@example.com` and `bob@example.com` Connected; E1 and E2 Displayed | The user clicks `Remove ada@example.com (Google Calendar)` | The tab `Calendar` contains only E1 |
| T17 | C8 | Application started; `ada@example.com` and `bob@example.com` Connected; E1 and E2 Displayed | The data source provides a refusal of the kept sign-in of `ada@example.com` | The tab `Calendar` contains the event item of the Disconnected account `ada@example.com`, then E1 |
| T18 | F12 | Application started; no account; event E2 | The data source provides an accepted sign-in for `ada@example.com` | The tab `Calendar` contains E2 |
| T19 | F13 | Application started; `ada@example.com` Connected; no event Displayed; E2 added to its calendar since the last check | The computer resumes from sleep | The tab `Calendar` contains E2 |
| T20 | F14 | Application started; `ada@example.com` Connected; no event Displayed; E2 added to its calendar since the last check | The network returns | The tab `Calendar` contains E2 |
| T21 | F15 | Application started; `ada@example.com` Connected; E2 Displayed; the data source does not answer | 5 minutes pass since the last check | `ada@example.com` is Connected; the tab `Calendar` contains only E2 |
| T22 | A11 | Application started; `ada@example.com` Connected; E2 Displayed | The user clicks the event item of E2 | `https://example.com/2` is opened in the default browser |
| T23 | F17 | Kept sign-in of `ada@example.com`; in the calendar `Personal`, on 2 March 2026 from 14:00 to 15:00, unless stated otherwise: `Holiday`, all day on 3 March 2026; `Cancelled`, cancelled; `Declined`, declined by the user; `Office`, working location; `Away`, out of office; `Focus`, focus time; `Maybe`, to which the user has answered tentative | Start the application | The tab `Calendar` contains one event item, with the title `Maybe` |
| T24 | A12 | Kept sign-in of `ada@example.com`; an event of the calendar `Personal`, without title, on 2 March 2026 from 14:00 to 15:00 | Start the application | The tab `Calendar` contains one event item, with the title `No title` |

## Feature: Notification

### Definition

The notification reminds the user of an event at each of its reminders. The feature covers the choice of the announced event and the display of the notification.

### Life cycle

- **C9.** While none, when the local time reaches a reminder of a known event, the notification shall be Displayed. Verification: T25, T26.
- **C10.** While Displayed, when the closing that the design system describes ends, the notification shall be none. Verification: T27.

### Function

#### Data received

The data received are the ones of the feature Event.

#### Rules

The announced event is the event that the notification displays.

- **F18.** When the local time reaches a reminder, the calendar domain shall take as announced event one of the known events that have this reminder. Verification: T25.

### Display

- **A13.** When the notification takes an announced event, the calendar domain shall display the notification of the design system, with the title of this event, or `No title` when it has none, as title and its time left as message. Verification: T25, T26.
- **A14.** When the user runs the action of the notification, the calendar domain shall open the link of the announced event in the default browser. Verification: T28.

### Tests

The tests of this feature follow the rules of the tests of the feature Event, and use its events. The application is started, `ada@example.com` and `bob@example.com` are Connected, and the notification is none, unless stated otherwise.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T25 | C9, F18, A13 | Known event E2; local time 2 March 2026 10:04:59 | The local time reaches 10:05:00 | The notification is Displayed, with the title `Dentist` and the message `in 10 min` |
| T26 | C9, A13 | Known event E3, whose first reminder has been displayed; local time 2 March 2026 11:19:59 | The local time reaches 11:20:00 | The notification is Displayed, with the title `Review` and the message `in 10 min` |
| T27 | C10 | Notification Displayed; announced event E2 | The user clicks the close button of the notification, and the closing ends | The notification is none; nothing is opened in the default browser |
| T28 | A14 | Notification Displayed; announced event E2 | The user clicks the notification, outside its close button | `https://example.com/2` is opened in the default browser |

## Feature: Counter

### Definition

The counter gives the number of current events, all accounts together. The feature covers the calculation of this number and its display in the island.

### Life cycle

A known event is current from its first reminder, or from its start when it has no reminder, to its end. The total is the number of the current events, whether they are among the next events or not.

- **C11.** While none, when the total becomes greater than 0, the counter shall be Displayed. Verification: T29, T30, T31.
- **C12.** While Displayed, when the total becomes 0, the counter shall be none. Verification: T33.

### Function

#### Data received

The data received are the ones of the feature Event.

### Display

- **A15.** While the counter is Displayed, the calendar domain shall add to the island one counter of the design system, with the icon `assets/calendar.svg`, at the root of the repository, and with the total as number. Verification: T29, T30, T31, T32.

### Tests

The tests of this feature follow the rules of the tests of the feature Event, and use its events. They observe only the counter, in the island.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T29 | C11, A15 | Kept sign-ins of `ada@example.com` and `bob@example.com`; events E1, E2, E3, E4, E5, E6 | Start the application | The counter is Displayed, with an icon and the number 1 |
| T30 | C11, A15 | Application started; `bob@example.com` Connected; known event E3; local time 2 March 2026 10:29:59 | The local time reaches 10:30:00 | The counter is Displayed, with the number 1 |
| T31 | C11, A15 | Application started; `ada@example.com` Connected; known event E4; local time 2 March 2026 15:59:59 | The local time reaches 16:00:00 | The counter is Displayed, with the number 1 |
| T32 | A15 | Application started; `ada@example.com` and `bob@example.com` Connected; known events E1 and E2; local time 2 March 2026 10:04:59 | The local time reaches 10:05:00 | The counter is Displayed, with the number 2 |
| T33 | C12 | Application started; `bob@example.com` Connected; known event E1; local time 2 March 2026 10:29:59 | The local time reaches 10:30:00 | The counter is none |

## Feature: Home block

### Definition

The home block is the summary of the tab `Calendar` in the tab `Home` of the panel. The feature covers its presence and its content.

### Life cycle

The number of accounts is the number of the accounts that are Connected or Disconnected.

- **C13.** While none, when the number of accounts becomes greater than 0, the home block shall be Displayed. Verification: T34, T35.
- **C14.** While Displayed, when the number of accounts becomes 0, the home block shall be none. Verification: T39.

### Display

- **A16.** While the home block is Displayed, the calendar domain shall add to the tab `Home` one home block of the design system, with the icon `assets/calendar.svg`, at the root of the repository, and with the title `Calendar`. Verification: T34.
- **A17.** While the tab `Calendar` contains at least one event item, the home block shall contain the first three event items of the tab `Calendar`, or all of them when there are fewer than three, in the same order, with the same texts and the same colors. Verification: T35, T36.
- **A18.** While the tab `Calendar` contains no event item, the home block shall display the empty text `No event`. Verification: T34.
- **A19.** When the user clicks an event item of the home block, the calendar domain shall do what a click on the same event item of the tab `Calendar` does. Verification: T37, T38.

### Tests

The tests of this feature follow the rules of the tests of the feature Event, and use its events. The home block is observed in the panel, displayed with the tab `Home` selected.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T34 | C13, A16, A18 | Application started; no account | The data source provides an accepted sign-in for `ada@example.com` | The tab `Home` contains one home block with the title `Calendar`, with an icon and the text `No event`, without event item |
| T35 | C13, A17 | Kept sign-ins of `ada@example.com` and `bob@example.com`; events E1, E2, E3, E4 | Start the application | The home block contains three event items, in this order: `Meeting`, `now`, `Work`, in Green; `Dentist`, `in 15 min`, `Personal`, in Blue; `Review`, `in 1 h 30 min`, `Work`, in Green |
| T36 | A17 | Application started; `ada@example.com` and `bob@example.com` Connected; E1 and E2 Displayed | The data source provides a refusal of the kept sign-in of `ada@example.com` | The home block contains two event items: the one of the Disconnected account `ada@example.com`, then E1 |
| T37 | A19 | Application started; `ada@example.com` Connected; E2 Displayed | The user clicks the event item of E2 in the home block | `https://example.com/2` is opened in the default browser |
| T38 | A19 | Application started; `ada@example.com` Disconnected | The user clicks the event item of `ada@example.com` in the home block | The sign-in page of Google Calendar, for the address `ada@example.com`, is opened in the default browser |
| T39 | C14 | Application started; `ada@example.com` Connected | The user clicks `Remove ada@example.com (Google Calendar)` | The tab `Home` contains no home block with the title `Calendar` |

## Feature: Watch

### Definition

The watch is the choice, by the user, of the calendars whose events the calendar domain uses. The feature covers this choice for each calendar of each account, its display in the options and its keeping.

### Life cycle

The known calendars are the ones that the last successful check of each Connected account, since it became Connected, provided. A calendar is identified by its account and by its identifier. The kept choices are the calendars that the user has chosen not to watch, whether they are known or not.

- **C15.** While none, when the calendar becomes known and is not in the kept choices, the calendar shall be Watched. Verification: T40.
- **C16.** While none, when the calendar becomes known and is in the kept choices, the calendar shall be Unwatched. Verification: T41.
- **C17.** While Watched, when the user turns the switch of the calendar off, the calendar shall be Unwatched. Verification: T42, L3.
- **C18.** While Unwatched, when the user turns the switch of the calendar on, the calendar shall be Watched. Verification: T43.
- **C19.** While Watched, when the calendar is no longer known, the calendar shall be none. Verification: T44.
- **C20.** While Unwatched, when the calendar is no longer known, the calendar shall be none. Verification: T45.

### Function

#### Data received

The data received are the ones of the feature Event, and the following ones.

| Data | Origin | Possible values |
| --- | --- | --- |
| Identifier of a calendar | The data source, at each check | A text, unique in the account, which stays the same when the name of the calendar changes |
| Content of the settings file | The settings file of the options, when the application starts | Any content, or none when the file is absent or cannot be read |

#### Rules

- **F19.** The calendar domain shall add to the settings file of the options the key `unwatched-calendars`, whose value is a JSON object with one key for each account that has at least one calendar in the kept choices: the address of the account when its data source is Google Calendar, `Outlook Calendar:` followed by the address of the account when its data source is Outlook Calendar. The value of this key is the array of the identifiers of these calendars, in any order. Verification: T41, T42, T43, T45, T46, T47, L6.
- **F20.** When the application starts, the calendar domain shall take as kept choices the ones that the key `unwatched-calendars` gives. Verification: T41, L6.
- **F21.** If the settings file is absent, cannot be read or does not give for the key `unwatched-calendars` a value of the form that F19 describes when the application starts, then the calendar domain shall start without kept choices. Verification: T40, L1, L2.
- **F22.** When the user turns the switch of a calendar off, the calendar domain shall add this calendar to the kept choices. Verification: T42, L3.
- **F23.** When the user turns the switch of a calendar on, the calendar domain shall remove this calendar from the kept choices. Verification: T43.
- **F24.** When an account becomes none, the calendar domain shall remove the calendars of this account from the kept choices. Verification: T46.

### Display

- **A20.** While a calendar is Watched or Unwatched, the calendar domain shall display in the group box `Calendar` one switch of the design system, with the name of the calendar as text. Verification: T40, T44, T45.
- **A21.** The calendar domain shall display the switches of the calendars of an account in the order of the calendars. Verification: T40.
- **A22.** The switch of a calendar shall be on while the calendar is Watched and off while it is Unwatched. Verification: T40, T41, T42, T43.

### Tests

The tests of this feature follow the rules of the tests of the feature Event, and use its events. The identifiers of the calendars `Personal`, `Tennis club` and `Work` are `c1`, `c2` and `c3`. The test bench stands in for the settings file. In the fixed data, the settings file gives the calendars that are Unwatched, and no other one.

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| T40 | C15, F21, A1, A20, A21, A22 | Kept sign-ins of `ada@example.com` and `bob@example.com`; settings file `{"theme": "auto"}` | Start the application | The group box `Calendar` contains, in this order: the button `Remove ada@example.com (Google Calendar)`, the switches `Personal` and `Tennis club`, the button `Remove bob@example.com (Google Calendar)`, the switch `Work`, the buttons `Add a Google account` and `Add an Outlook account`; the three switches are on |
| T41 | C16, F9, F17, F19, F20, A22 | Kept sign-ins of `ada@example.com` and `bob@example.com`; settings file `{"unwatched-calendars": {"ada@example.com": ["c1"]}}`; events E1, E2, E4 | Start the application | The switch `Personal` is off, the switches `Tennis club` and `Work` are on; the tab `Calendar` contains two event items, in this order: E1, in Red; E4, in Blue |
| T42 | C17, F9, F17, F19, F22, A22 | Application started; `ada@example.com` and `bob@example.com` Connected; E1, E2 and E4 Displayed | The user turns the switch `Personal` off | The switch `Personal` is off; the tab `Calendar` contains two event items, in this order: E1, in Red; E4, in Blue; in the settings file, the key `unwatched-calendars` has the value `{"ada@example.com": ["c1"]}` |
| T43 | C18, F9, F17, F19, F23, A22 | Application started; `ada@example.com` and `bob@example.com` Connected; `Personal` Unwatched; E1, E2 and E4 provided by the last check | The user turns the switch `Personal` on, without a check | The switch `Personal` is on; the tab `Calendar` contains three event items, in this order: E1, in Green; E2, in Blue; E4, in Red; in the settings file, the key `unwatched-calendars` has the value `{}` |
| T44 | C19, A20 | Application started; `ada@example.com` Connected; `Tennis club` unchecked by the user in the data source since the last check | 5 minutes pass since the last check | The group box `Calendar` contains only one switch, `Personal` |
| T45 | C20, F19, A20 | Application started; `ada@example.com` Connected; `Personal` Unwatched | The data source provides a refusal of the kept sign-in of `ada@example.com` | The group box `Calendar` contains no switch; in the settings file, the key `unwatched-calendars` has the value `{"ada@example.com": ["c1"]}` |
| T46 | F19, F24 | Application started; `ada@example.com` and `bob@example.com` Connected; `Personal` and `Work` Unwatched | The user clicks `Remove ada@example.com (Google Calendar)` | In the settings file, the key `unwatched-calendars` has the value `{"bob@example.com": ["c3"]}` |
| T47 | F19 | Application started; `ada@example.com` Connected; `Personal` Unwatched | The user selects `Dark` in the combo box of the options | In the settings file, the key `theme` has the value `"dark"` and the key `unwatched-calendars` the value `{"ada@example.com": ["c1"]}` |
| T48 | F17 | Application started; `ada@example.com` Connected; `Personal` Unwatched; E2 provided by the last check; local time 2 March 2026 10:04:59 | The local time reaches 10:05:00 | The notification is none; the counter is none; the home block contains no event item |

### Edge cases

| Test | Requirements | Fixed data | Action | Expected result |
| --- | --- | --- | --- | --- |
| L1 | F21 | Kept sign-in of `ada@example.com`; settings file absent | Start the application | The switches `Personal` and `Tennis club` are on |
| L2 | F21 | Kept sign-in of `ada@example.com`; settings file `{"unwatched-calendars": "no"}` | Start the application | The switches `Personal` and `Tennis club` are on |
| L3 | C17, F22 | Application started; `ada@example.com` Connected; E2 and E4 Displayed; settings file `{"theme": "auto"}`, which cannot be written | The user turns the switch `Personal` off | The switch `Personal` is off; the tab `Calendar` contains only E4; no message is displayed |
| L6 | F19, F20 | Kept sign-ins of two accounts `ada@example.com`, in this order: the one of Google Calendar, which provides `Personal`, then the one of Outlook Calendar, which provides `Work`; settings file `{"unwatched-calendars": {"Outlook Calendar:ada@example.com": ["c3"]}}` | Start the application, then the user turns the switch `Personal` off | The switches `Personal` and `Work` are off; in the settings file, the key `unwatched-calendars` has the value `{"ada@example.com": ["c1"], "Outlook Calendar:ada@example.com": ["c3"]}` |
