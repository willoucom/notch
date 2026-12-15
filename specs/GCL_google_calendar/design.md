# GCL — Google Calendar component: design

## Decisions

- **D1 — Scopes**: `https://www.googleapis.com/auth/calendar.events.owned.readonly`, "See the events on Google calendars you own", the narrowest read-only access to events (<https://developers.google.com/workspace/calendar/api/auth>): the primary calendar is the user's own. Plus `openid email`, for the account's address (D2).
- **D2 — Account address**: the Gmail component reads it from Gmail's `GET /profile`, which needs a Gmail scope. Google Calendar reads it from the `email` claim of the ID token returned with the tokens: "The user's email address. Provided only if you included the `email` scope in your request" (<https://developers.google.com/identity/openid-connect/openid-connect>). The ID token comes straight from Google's token endpoint over HTTPS; only its payload is decoded (base64url, then JSON), its signature is not checked. The primary calendar's id is not used: Google only says it "usually matches the user's primary email address" (<https://developers.google.com/workspace/calendar/api/concepts/events-calendars>).
- **D3 — `google` module shared, one worker per component**: the sign-in, the kept sign-ins, the HTTP client and the worker thread of spec GML become generic over a `Service` (name, scopes, credential prefix, period, address, fetch); Gmail and Google Calendar each start their own worker with their own `Service`. Each component keeps its own accounts and sign-ins (spec "Account and access"), and is created and dropped on its own (CMP). Both enabled cost two sleeping threads; if AC17 fails, one worker shared by both components comes back for a decision, as for OTC D6.
- **D4 — Event filter in Notch**: all-day events (`start.date` instead of `start.dateTime`), cancelled events (`status`), events the user declined (the attendee with `self` true has `responseStatus` `declined`) and the `workingLocation`, `outOfOffice` and `focusTime` event types are left out after parsing (<https://developers.google.com/workspace/calendar/api/v3/reference/events>), so that the rules have unit tests (CAL AC3, spec AC19). The `eventTypes` parameter of `events.list` is not used.
- **D5 — Icon**: "CalendarSolid" (U+EA89), the filled calendar, next to the outline "Calendar" (U+E787) of Outlook 365 calendar, as Gmail's "MailFill" stands next to Outlook 365's "Mail" (GML D4). Both fonts list it at that code point (<https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-fluent-icons-font>, <https://learn.microsoft.com/en-us/windows/apps/design/style/segoe-ui-symbol-font>); checked on screen at verification.
- **D6 — Order**: Google Calendar comes right after Outlook 365 calendar in `REGISTRY`, so the two calendar components are next to each other in the settings panel and in the lists.

## Risks checked first (task T2)

Not settled by any official source; checked with `app/examples/google_calendar_probe.rs` and the author's test accounts before any other task. If one fails, implementation stops and the design comes back for a decision.

- **Scope**: `calendar.events.owned.readonly` is enough for `events.list` on the `primary` calendar. Checked: HTTP 200 for both accounts.
- **Address**: the code exchange returns an `id_token` with an `email` claim when `openid email` is requested. Checked for both accounts, with `email` in its short form although the console lists it as `userinfo.email`.
- **Event link**: `htmlLink` has no documented format. The probe prints its host and path, to write the link check of `google::open_link`, and opens it with `authuser=<address>` added, for a personal and a Workspace account: Google documents no way to open an event in a given account. Without one that works, the event opens in the browser's current Google account and spec AC9 comes back for a decision. Observed: `https://www.google.com/calendar/event` followed by a query, for every event; with `authuser=<address>` added, it opens in the browser's active account for both accounts. Other shapes tried, with a personal and a Workspace account both signed in to the browser: `https://calendar.google.com/calendar/event?eid=<eid>&authuser=<address>` opens only the event's day, in its own account (redirected to `/calendar/u/0/r/day/…` for one, `/calendar/u/1/r/day/…` for the other); `https://calendar.google.com/calendar/u/<address>/r/eventedit/<eid>` answers 404; `https://calendar.google.com/calendar/r/eventedit/<eid>?authuser=<address>` and the same with `/u/0/` before `r/` open the event itself, in edit mode, in its own account, for both accounts. Notch uses `r/eventedit/<eid>?authuser=<address>`, which hard-codes no account number, with the `eid` of `htmlLink`.
- **Times**: with `timeZone=UTC`, whether `start.dateTime` ends in `Z`; the parser accepts any RFC 3339 offset either way. Observed: `Z` for every event.

## Modules

| File | Role |
| --- | --- |
| `app/src/google/mod.rs` | `Service`: what differs between the Google components; the constants `GMAIL` and `GOOGLE_CALENDAR`, here rather than in the components so that each probe uses its component's own `Service`. `event_link(address, html_link)` builds the link of T2 from the `eid` of `htmlLink`; `open_link` also accepts `https://calendar.google.com/` links. Still self-contained, for both probes. |
| `app/src/google/auth.rs` | `sign_in(client, service, login_hint)`: the scopes and the page texts ("Notch is signed in to Google Calendar…") come from the `Service`; the address from `Service::address`. `Tokens` keeps the `id_token`; `id_token_email(id_token)` decodes its `email` claim (D2). Gmail's `/profile` request becomes `gmail_address`, its `Service::address`. |
| `app/src/google/store.rs` | Every function takes the credential prefix: `Notch/Gmail/` and `Notch/GoogleCalendar/`. Gmail's kept sign-ins are unchanged. `delete_all` deletes one prefix only. |
| `app/src/google/http.rs` | `Host::Calendar`: `www.googleapis.com`. |
| `app/src/google/worker.rs` | `Worker::start(post, sign_in, service, fetch)`; the period comes from the `Service` (60 s for Gmail, 5 minutes for Google Calendar). Nothing else changes. |
| `app/src/components/gmail/mod.rs` | Starts its worker with `google::GMAIL`: "Gmail", `gmail.metadata`, `Notch/Gmail/`, 60 s, `gmail_address`. No behavior change. |
| `app/src/components/google_calendar/mod.rs` | `GoogleCalendar` component: a `Calendar` (spec CAL) with its labels, fed by its worker; its accounts for the settings panel (CMP AC17 to AC19), dropped from the island as soon as the worker no longer lists them (CMP AC19); `on_disable` deletes its kept sign-ins at once, as Gmail does (spec GML, design "Kept sign-ins"), then stops its worker. |
| `app/src/components/google_calendar/events.rs` | The calendar request, its parsing and filter (D4). |
| `app/src/components/mod.rs` | `REGISTRY` entry after `outlook365_calendar` (D6). |
| `app/examples/gmail_probe.rs` | Follows the new signatures. |
| `app/examples/google_calendar_probe.rs` | T2 checks. |
| `docs/maintainer/gmail-registration.md` | The Google registration also enables the Google Calendar API and adds the scopes of D1. Title and introduction cover both Google components; the file keeps its name, which spec GML and the code cite. |

## `Service` (`google/mod.rs`)

```rust
pub struct Service {
    pub name: &'static str,           // page texts: "Gmail", "Google Calendar"
    pub scopes: &'static str,         // space-separated
    pub prefix: &'static str,         // "Notch/GoogleCalendar/"
    pub period: Duration,             // between two rounds of checks
    pub address: fn(&Client, &Tokens) -> Result<String, AuthError>,
}
```

## Calendar request (`events.rs`)

- `GET https://www.googleapis.com/calendar/v3/calendars/primary/events?timeMin={now}&timeMax={now + 7 days}&singleEvents=true&orderBy=startTime&maxResults=50&timeZone=UTC` (<https://developers.google.com/workspace/calendar/api/v3/reference/events/list>): recurring events expanded, sorted by start; `timeMin` is a lower bound on the end time, so events in progress are included.
- Fields read: `summary`, `location`, `start.dateTime`, `end.dateTime`, `htmlLink`, `status`, `eventType`, `attendees[].self`, `attendees[].responseStatus`. Times: RFC 3339 with an offset, turned into UTC `FILETIME` ticks.
- Filtered as D4, the first 10 kept (as OTC: 3 displayed, the others serve the indicator).
- The link: `https://calendar.google.com/calendar/r/eventedit/<eid>?authuser=<address>`, the `eid` taken from `htmlLink` (spec AC9, checked in T2).
- HTTP 401 → `FetchError::Unauthorized` (one token refresh, then `NeedsSignIn`); other errors → `Unavailable`, as Gmail's requests.

## Component (`google_calendar`)

- Descriptor: id `google_calendar`, name "Google Calendar", disabled by default, no option, `accounts: true`.
- Labels: U+EA89 (D5), "Sign in to see your Google Calendar", "Your organization requires an administrator to approve Notch".
- `Update::Round` → `Calendar::update_all` with each account's events (spec CAL, "Several accounts"); `Update::Accounts` → the settings panel. `Click::SignIn(address)` → `Command::SignIn(address)`, or `Command::AddAccount` with no account, as Gmail. The `#[expect(dead_code)]` on the address of `calendar::Click::SignIn` is removed: Google Calendar reads it.
- Timer: the component's timer id, given to its `Calendar`.

## Settings

- `google_calendar=0|1`. Disabled on first launch (CMP AC9).

## System APIs

- None added: WinHTTP, `Windows.Data.Json`, `NetworkInformation`, the Credential Manager and DPAPI, as Gmail.

## Budget impact

- At rest, enabled: one more sleeping thread and WinHTTP session (D3), one access token per account, the text layouts of 3 rows (spec CAL), one one-shot timer.
- Per check (every 5 minutes): one HTTPS request of a few KB per account.
- Disabled: nothing (spec AC18).
- No new crate, no new `windows` feature.
