# AST — Start at sign-in: tasks

- [x] T1 — `src/autostart.rs`: `is_enabled`, `set_enabled`, `Win32_System_Registry` feature. Unit test of the `StartupApproved` first-byte rule (AC3, AC4, AC6, AC7)
- [x] T2 — Settings panel: "Start at sign-in" checkbox, read on open, write on click, revert on failure (AC1, AC2, AC5)
- [ ] T3 — Manual check on Windows: sign out / sign in with the box checked then unchecked; turn Notch off in Windows Settings > Apps > Startup and reopen the panel (AC3, AC4, AC6)
- [x] T4 — `scripts/measure.ps1` on a release build, option on (AC8)

## Verification results

2026-12-05, Windows 11, `main` at `cea025b`, release build, option on (`Run\Notch` set):

- `cargo test`: 12 passed (including `autostart::tests::startup_approved_flag`). `cargo clippy --all-targets -- -D warnings`: clean.
- `scripts/measure.ps1` (AC8): CPU at rest 0 % (budget 0.0 %), CPU expanding/collapsing every 700 ms 0.16 % (median of 0, 0.16, 0.16; budget < 2 %), private memory 5.6 MB (< 10 MB), private working set 3.7 MB (< 8 MB).
- AC5: after installing with the "Start Notch at sign-in" task, `Run\Notch` holds the installed path, the value read by the panel.
- Still to check by hand (T3): sign out / sign in with the box checked then unchecked (AC3, AC4); turning Notch off in Settings > Apps > Startup, then reopening the panel (AC6).
