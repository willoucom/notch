//! The update described in `specs/structural/update.md`.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use slint::{ComponentHandle, Global, Timer, TimerMode, Weak};
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

use crate::{IslandWindow, UpdateDisplay, UpdateState};

/// The time between two searches.
pub const SEARCH_INTERVAL: Duration = Duration::from_secs(2 * 60 * 60);

/// The time that a started installer has to close the application.
const INSTALLATION_TIME: Duration = Duration::from_secs(10);

/// The version of every application that is not a published version.
const UNPUBLISHED: Version = Version {
    year: 0,
    month: 1,
    number: 0,
};

/// The version of a release, or of the application. The order of its fields is
/// the one of their comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    year: u32,
    month: u32,
    number: u32,
}

impl Version {
    /// The version that this text gives: three integers without leading zero,
    /// separated by dots.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.splitn(3, '.').map(|part| part.parse().ok());
        let version = Self {
            year: parts.next()??,
            month: parts.next()??,
            number: parts.next()??,
        };
        // Rust also parses an integer with a sign or with leading zeros.
        (version.to_string() == text).then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.year, self.month, self.number)
    }
}

/// How a search ends.
pub enum Outcome {
    /// The latest version is not more recent than the application.
    UpToDate,
    InstallerStarted,
    /// Nothing is installed.
    Failed,
}

/// The releases of the application, and the start of their installer.
pub trait Releases {
    /// The version of the application that runs.
    fn application_version(&self) -> Version;
    /// Runs the search with these releases, without blocking the event loop,
    /// then calls `ended` in the thread of the event loop.
    fn run(&self, search: fn(&dyn Releases) -> Outcome, ended: Box<dyn FnOnce(Outcome) + Send>);
    /// The version of the latest release, or `None` when GitHub does not give
    /// it.
    fn latest_version(&self) -> Option<Version>;
    /// The content of this file of the release, or `None` when it cannot be
    /// downloaded.
    fn download(&self, version: Version, file: &str) -> Option<Vec<u8>>;
    /// The folder of the downloaded installer, whether it exists or not.
    fn installer_folder(&self) -> PathBuf;
    /// Starts the installer of this path; `false` when it cannot be started.
    fn start_installer(&self, installer: &Path) -> bool;
}

struct Update {
    island: Weak<IslandWindow>,
    releases: Rc<dyn Releases>,
    next_search: Timer,
}

/// Displays the version of the application. When it is a published version, runs
/// a search, then again after each interval and when the user asks for it.
pub fn start(island: &IslandWindow, releases: Rc<dyn Releases>) {
    let version = releases.application_version();
    let published = version != UNPUBLISHED;
    let display = UpdateDisplay::get(island);
    display.set_version(version.to_string().into());
    display.set_published(published);
    display.set_state(UpdateState::Ready);
    if !published {
        return;
    }
    let update = Rc::new(Update {
        island: island.as_weak(),
        releases,
        next_search: Timer::default(),
    });
    update.search(false);
    // The island keeps the update.
    display.on_search(move || update.search(true));
}

/// The panel becomes none: the result of the last manual search is no longer
/// displayed.
pub fn close_panel(island: &IslandWindow) {
    let display = UpdateDisplay::get(island);
    if [UpdateState::UpToDate, UpdateState::Failed].contains(&display.get_state()) {
        display.set_state(UpdateState::Ready);
    }
}

impl Update {
    /// Runs a search, manual or automatic, then an automatic one after the
    /// interval.
    fn search(self: &Rc<Self>, manual: bool) {
        let Some(island) = self.island.upgrade() else {
            return;
        };
        let weak = Rc::downgrade(self);
        self.next_search
            .start(TimerMode::SingleShot, SEARCH_INTERVAL, move || {
                if let Some(update) = weak.upgrade() {
                    update.search(false);
                }
            });
        UpdateDisplay::get(&island).set_state(UpdateState::Searching);
        let weak = self.island.clone();
        let ended = move |outcome| {
            if let Some(island) = weak.upgrade() {
                end_search(&island, outcome, manual);
            }
        };
        self.releases.run(search, Box::new(ended));
    }
}

/// Displays how a search, manual or automatic, ends.
fn end_search(island: &IslandWindow, outcome: Outcome, manual: bool) {
    let state = match outcome {
        Outcome::InstallerStarted => {
            // The installer closes the application, unless it fails.
            let weak = island.as_weak();
            Timer::single_shot(INSTALLATION_TIME, move || {
                if let Some(island) = weak.upgrade() {
                    leave_searching(&island, UpdateState::Ready);
                }
            });
            return;
        }
        Outcome::UpToDate if manual => UpdateState::UpToDate,
        Outcome::Failed if manual => UpdateState::Failed,
        Outcome::UpToDate | Outcome::Failed => UpdateState::Ready,
    };
    leave_searching(island, state);
}

/// Gives the update this state, if it is still Searching.
fn leave_searching(island: &IslandWindow, state: UpdateState) {
    let display = UpdateDisplay::get(island);
    if display.get_state() == UpdateState::Searching {
        display.set_state(state);
    }
}

/// Starts the installer of the latest version, when it is more recent than the
/// application.
fn search(releases: &dyn Releases) -> Outcome {
    let Some(latest) = releases.latest_version() else {
        return Outcome::Failed;
    };
    if latest <= releases.application_version() {
        return Outcome::UpToDate;
    }
    let file = format!("notch-setup-{latest}.exe");
    let Some(installer) = releases.download(latest, &file) else {
        return Outcome::Failed;
    };
    let Some(checksum) = releases.download(latest, &format!("{file}.sha256")) else {
        return Outcome::Failed;
    };
    if !matches(&installer, &checksum) {
        return Outcome::Failed;
    }
    let folder = releases.installer_folder();
    let path = folder.join(file);
    if write_alone(&folder, &path, &installer).is_ok() && releases.start_installer(&path) {
        Outcome::InstallerStarted
    } else {
        Outcome::Failed
    }
}

/// Writes the installer at this path of the folder, then deletes the other files
/// of the folder.
fn write_alone(folder: &Path, path: &Path, installer: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::write(path, installer)?;
    for entry in fs::read_dir(folder)? {
        let other = entry?.path();
        if other != path && other.is_file() {
            // A file that Windows does not let the update delete does not
            // prevent the installation.
            let _ = fs::remove_file(other);
        }
    }
    Ok(())
}

/// Whether the checksum starts with the SHA-256 hash of the installer, followed
/// by a space.
fn matches(installer: &[u8], checksum: &[u8]) -> bool {
    let mut hash = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, installer, &mut hash) }
        .ok()
        .expect("Windows computes the hash");
    let hash: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
    String::from_utf8_lossy(checksum)
        .split_once(' ')
        .is_some_and(|(published, _)| published.eq_ignore_ascii_case(&hash))
}
