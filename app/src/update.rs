//! The update described in `specs/structural/update.md`.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use slint::Timer;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

/// The time between two searches.
pub const SEARCH_INTERVAL: Duration = Duration::from_secs(2 * 60 * 60);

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

/// The releases of the application, and the start of their installer.
pub trait Releases {
    /// The version of the application that runs.
    fn application_version(&self) -> Version;
    /// Runs the search with these releases, without blocking the event loop.
    fn run(&self, search: fn(&dyn Releases));
    /// The version of the latest release, or `None` when GitHub does not give
    /// it.
    fn latest_version(&self) -> Option<Version>;
    /// The content of this file of the release, or `None` when it cannot be
    /// downloaded.
    fn download(&self, version: Version, file: &str) -> Option<Vec<u8>>;
    /// The folder of the downloaded installer, whether it exists or not.
    fn installer_folder(&self) -> PathBuf;
    /// Starts the installer of this path. When it fails, nothing happens.
    fn start_installer(&self, installer: &Path);
}

/// Runs a search, then again after each interval, when the application is a
/// published version.
pub fn start(releases: Rc<dyn Releases>) {
    if releases.application_version() != UNPUBLISHED {
        search_at_intervals(releases);
    }
}

fn search_at_intervals(releases: Rc<dyn Releases>) {
    releases.run(search);
    Timer::single_shot(SEARCH_INTERVAL, move || search_at_intervals(releases));
}

/// Starts the installer of the latest version, when it is more recent than the
/// application.
fn search(releases: &dyn Releases) {
    let Some(latest) = releases.latest_version() else {
        return;
    };
    if latest <= releases.application_version() {
        return;
    }
    let file = format!("notch-setup-{latest}.exe");
    let Some(installer) = releases.download(latest, &file) else {
        return;
    };
    let Some(checksum) = releases.download(latest, &format!("{file}.sha256")) else {
        return;
    };
    if !matches(&installer, &checksum) {
        return;
    }
    let folder = releases.installer_folder();
    let path = folder.join(file);
    if write_alone(&folder, &path, &installer).is_ok() {
        releases.start_installer(&path);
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
