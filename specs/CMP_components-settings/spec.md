# CMP — Components and settings panel

## Goal

The island's content is made of components that the user turns on or off. A turned-off component costs nothing: no CPU, no memory, no timer, no system subscription. A settings panel lists the components and toggles them.

## Expected behavior

### Components

- A component is a unit of content displayed in the island (e.g. the clock, spec CLK).
- Each component is either **enabled** (present) or **disabled** (absent).
- A disabled component holds no state, no timer, no system subscription and takes no part in rendering, exactly as if it did not exist in the application.
- Enabling or disabling a component takes effect immediately, without restarting the application.
- The enabled / disabled state of each component persists across restarts.
- On first launch, every component is enabled, except components that sign in to an online service (Outlook 365, spec OTK): they start disabled, so that nothing signs in without the user's request. Outlook 365 calendar (spec OTC), Gmail (spec GML), Google Calendar (spec GCL), GitLab (spec GLB) and GitHub (spec GHB) are among them.

### Access menu

- The application has an icon in the notification area (system tray).
- Right-clicking the tray icon or the island opens a menu with three entries: **Settings…**, **Open log** (spec LOG) and **Quit**.
- Left-clicking the tray icon opens the settings panel.
- **Quit** exits the application.

### Settings panel

- The settings panel is shown inside the island, in the island's own look (white text on black), not in a separate window. It lists every component with a checkbox (checked = enabled) and its name.
- A component's options (spec OTK) are listed under it as indented checkboxes, enabled only while the component is checked. An option may also be a text field or a list of items with a checkbox each (spec GLB). Option states persist across restarts like component states, including while the component is disabled.
- Checking or unchecking a box enables or disables the component immediately.
- A component that signs in to several accounts (spec GML) lists its signed-in accounts under its checkbox while it is checked: each account by its address, with a **Remove** button, followed by an **Add account** button.
  - **Add account** starts the component's sign-in; the new account appears in the list once signed in. A component may first ask, in the panel, what its sign-in needs (GitLab: the instance's address, then an application ID or a personal access token, spec GLB).
  - **Remove** signs the account out at once: its kept sign-in is deleted and its data leaves the island.
- Asking for the panel while it is already open shows it as it is: nothing opens a second one.
- Once closed, the panel releases all its resources.
- The panel has a **Start at sign-in** checkbox, separate from the component list, which turns start at sign-in on or off (spec SKL). The change takes effect at once and needs no administrator rights.
- The checkbox always reflects whether Notch will actually start at sign-in, whatever set it: the panel, the installer (spec INS), or the user turning Notch off in Windows' own startup apps settings.
- In a Notch installed by the installer (spec INS), the panel has a **Check for updates** checkbox, separate from the component list, which turns update checks on or off (spec UPD). It is checked by default, takes effect at once and persists across restarts. Other copies of Notch do not show it.

### Settings in the island

Added by issue #44: the separate window did not match the look of the island.

- The expanded island shows a gear icon just left of the clock, on every tab, as the pin is just right of it (spec SKL). A notification shows no gear.
- Clicking the gear opens the settings panel in the island, below the tab headers, in the place of a tab: the gear is highlighted and no tab header is. Clicking the gear again, or a tab header, closes the panel and shows that tab ("Home" for the gear).
- The island takes the height the panel needs, at the width of the expanded island, staying centered at the top of the screen. It is never higher than its monitor's work area: beyond that, the mouse wheel scrolls the panel.
- The panel stays open until the user closes it: when the island collapses and expands again, it shows the panel as it was left, scrolled the same way, with what was typed in its fields.
- Choosing **Settings…** in the access menu or left-clicking the tray icon expands the island on the panel. The island stays expanded until the mouse has entered it and left it, or until the user clicks another window.
- Clicking the gear, a checkbox or a button of the panel does not take focus: the active window keeps it.
- A text field takes the keyboard when it is clicked: a caret shows at the end of its text. Typing, Backspace, Delete, Left, Right, Home, End and Ctrl+V edit the text. Enter runs the button next to the field (a text option is kept); Esc, or a click elsewhere in the island, ends the typing. The text of a personal access token shows as dots.
- While a field is being typed in, the island stays expanded even when the mouse leaves it. When the typing ends with the mouse away from the island, it collapses; after Esc or Enter, the window that was active before the field was clicked gets the focus back.
- A text option is kept when the typing in its field ends, or when the panel closes.
- A disabled control (the options of an unchecked component, "Copy" while the code is asked for) is shown dimmed and does nothing when clicked.

## Acceptance criteria

- **AC1** — Given the application is running, then an icon is visible in the notification area.
- **AC2** — Given the application is running, when the tray icon or the island is right-clicked, then a menu with "Settings…", "Open log" (spec LOG) and "Quit" appears.
- **AC3** — Given the menu, when "Quit" is chosen, then the application exits and the tray icon disappears.
- **AC4** — Given the application is running, when "Settings…" is chosen or the tray icon is left-clicked, then the settings panel opens with one checkbox per component reflecting its current state.
- **AC5** — Replaced by AC32 (the panel is in the island: there is no window to bring to the front).
- **AC6** — Given an enabled component, when its box is unchecked, then it disappears from the island immediately.
- **AC7** — Given a disabled component, when its box is checked, then it appears in the island immediately.
- **AC8** — Given components have been toggled, when the application is restarted, then each component is in the state it was left in.
- **AC9** — Given a first launch (no saved settings), then every component is enabled, except Outlook 365, Outlook 365 calendar, Gmail, Google Calendar, GitLab, GitHub and GitHub issues, which are disabled.
- **AC10** — Given every component is disabled and the settings panel is closed, then the application uses the same CPU and memory as the same application built with no component at all, within measurement noise.
- **AC11** — Given the settings panel has been opened then closed once, when it is opened and closed again any number of times, then the memory at rest does not grow, within measurement noise.
- **AC12** — Given the settings panel is open, then it shows a "Start at sign-in" checkbox.
- **AC13** — Given Notch has never been set to start at sign-in (fresh install without the installer option, or a build launched by hand), when the settings panel opens, then the box is unchecked.
- **AC14** — Given the installer turned on "Start Notch at sign-in" (spec INS), when the settings panel opens, then the box is checked; and unchecking it stops Notch from starting at sign-in.
- **AC15** — Given start at sign-in was turned on, when the user disables Notch in Windows Settings > Apps > Startup, then the box shows unchecked the next time the panel opens.
- **AC16** — Given a standard (non-administrator) user account, when the box is checked or unchecked, then no elevation prompt appears.
- **AC17** — Given a checked component that signs in to several accounts, signed in to two accounts, when the settings panel opens, then both addresses are listed under it, each with a "Remove" button, followed by an "Add account" button.
- **AC18** — Given the account list, when "Add account" is clicked and the sign-in succeeds, then the new account appears in the list without reopening the panel.
- **AC19** — Given the account list, when "Remove" is clicked for an account, then it leaves the list and its data leaves the island immediately, and after a restart it is still signed out.
- **AC20** — Given a Notch installed by the installer, when the settings panel opens, then it shows a "Check for updates" checkbox, checked on first launch.
- **AC21** — Given a copy of Notch not installed by the installer, when the settings panel opens, then it shows no "Check for updates" checkbox.
- **AC22** — Given "Check for updates" was unchecked, when the application is restarted, then it is still unchecked.
- **AC23** — Given the expanded island, then a gear shows just left of the clock, on "Home" and on every other tab; given a notification shows, then no gear shows.
- **AC24** — Given the expanded island and an active window, when the gear is clicked, then the settings panel shows in the island below the tab headers, the gear highlighted and no header highlighted, the island resized to the panel and centered at the top of the screen, and the active window keeps the focus; no other window opens.
- **AC25** — Given the panel is shown, when the gear is clicked, then the island shows "Home"; when a tab header is clicked, then the island shows that tab.
- **AC26** — Given the panel is shown and an active window, when a checkbox or a button of the panel is clicked, then it does what it did in the separate window and the active window keeps the focus.
- **AC27** — Given the panel is shown, scrolled and with text typed in a field, when the mouse leaves the island and comes back, then the island expands on the panel, scrolled the same way, with the same text in the field.
- **AC28** — Given the island collapsed, when "Settings…" is chosen or the tray icon is left-clicked, then the island expands on the panel and stays expanded while the mouse is away; when the mouse enters then leaves the island, or another window is clicked, then it collapses.
- **AC29** — Given the panel is shown, when a text field is clicked, then a caret shows at the end of its text, and typing, Backspace, Delete, Left, Right, Home, End and Ctrl+V edit the text at the caret; when Enter is pressed, then the button next to the field runs.
- **AC30** — Given a text field is being typed in, when the mouse leaves the island, then the island stays expanded; when Esc is pressed, then the typing ends, the island collapses and the window active before the field was clicked has the focus again.
- **AC31** — Given a panel higher than the monitor's work area, then the island is no higher than the work area, and the mouse wheel over it scrolls the panel to its last line and back to its first.
- **AC32** — Given the panel is shown, when "Settings…" is chosen again, then the island still shows the same panel and no window opens.
- **AC33** — Given GitLab's "Add account" for a self-managed instance with "Personal access token" chosen, when a token is typed or pasted, then only dots show in its field.
- **AC34** — Given the panel was opened and closed several times, when the island has been at rest for 10 s, then `scripts/measure.ps1` meets every P2 budget, the panel closed.

## Impact on principles

- **P3 exception, settings in the island only (approved by the user, issue #44)**: "the island never takes focus". Typing needs the keyboard focus, and a window that never takes it receives no keys: the island takes the focus while a text field of the panel is typed in (AC29, AC30), and when the panel is opened from the tray icon or the menu, so that a click in another window closes it (AC28). Every other click on the island, the gear, the panel's checkboxes and buttons included, still leaves the focus to the active window (AC24, AC26, SKL AC66).
- **P2**: unchanged budgets. The panel draws only while it is shown in the expanded island; collapsed, it keeps only what the user left in it (the scroll, the typed text, a prompt's step), a few strings (AC34).

## Impact on existing specs

- Amended by **OTK** (approved): component options, and components that sign in start disabled (AC9).
- Amended by **OTC** (approved): Outlook 365 calendar also starts disabled (AC9).
- Amended by **GML**: Gmail also starts disabled (AC9), and lists its accounts in the panel (AC17 to AC19).
- Amended by **GCL**: Google Calendar also starts disabled (AC9), and lists its accounts in the panel (AC17 to AC19).
- Amended by **GLB**: GitLab also starts disabled (AC9) and lists its accounts in the panel (AC17 to AC19); its "Add account" asks for the instance's address, and for a self-managed instance an application ID or a personal access token; its options include a text field and a list of projects.
- Amended by **GHB**: GitHub also starts disabled (AC9) and lists its accounts in the panel (AC17 to AC19); its "Add account" shows the code to type on GitHub's page, with a "Copy" button, while the sign-in waits; its options include an editable list of watched repositories, each with a "Remove" button.
- Amended by **UPD**: the panel has a "Check for updates" checkbox in installed copies (AC20 to AC22).
- Amended by **UPD** (update icon): while a newer version is known, the expanded island shows the update icon just left of the gear (UPD AC14); the gear and its criteria are unchanged.
- Amended by **LOG**: the access menu has a third entry, "Open log", between "Settings…" and "Quit" (AC2).
- Start at sign-in (AC12 to AC16): the behavior itself is in **SKL** (SKL AC12 to AC14); **INS** turns on the same start at sign-in (AC14).

- Settings in the island (AC23 to AC34, issue #44): **SKL** gets the gear left of the clock, a panel shown in the place of a tab, an island that stays expanded while a field is typed in or after "Settings…", and AC5 (the island never takes focus) gets the exception of the text fields. **GLB** and **GHB**: their prompts, text option, project list and watched repositories are drawn in the island; their behavior is unchanged, and their designs name the new module. **OTK**, **UPD**: their design names the new module for their option and checkbox; their behavior is unchanged.

- Replaces **SKL AC11** (right-click on the island quits): right-clicking the island now opens the menu (AC2), and quitting goes through the menu (AC3). Spec SKL is updated accordingly at implementation time.
