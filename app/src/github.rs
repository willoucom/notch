//! The releases of the GitHub repository of the application.

use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
    thread,
};

use reqwest::{blocking::Client, header::LOCATION};

use crate::{
    oauth::http_client,
    update::{Outcome, Releases, SEARCH_INTERVAL, Version},
};

/// The address of the releases.
const RELEASES: &str = "https://github.com/willoucom/notch/releases";

/// GitHub itself, and the installer that Windows starts.
pub struct GitHub;

impl Releases for GitHub {
    fn application_version(&self) -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).expect("the version of the crate is valid")
    }

    fn run(&self, search: fn(&dyn Releases) -> Outcome, ended: Box<dyn FnOnce(Outcome) + Send>) {
        thread::spawn(move || {
            let outcome = search(&GitHub);
            // It fails only once the event loop has stopped, with the
            // application.
            let _ = slint::invoke_from_event_loop(move || ended(outcome));
        });
    }

    fn latest_version(&self) -> Option<Version> {
        // This client does not follow the redirection, whose address gives the
        // tag.
        let answer = http_client()
            .get(format!("{RELEASES}/latest"))
            .send()
            .ok()?;
        let address = answer.headers().get(LOCATION)?.to_str().ok()?;
        let tag = address.strip_prefix(RELEASES)?.strip_prefix("/tag/")?;
        Version::parse(tag.strip_prefix('v')?)
    }

    fn download(&self, version: Version, file: &str) -> Option<Vec<u8>> {
        // The default timeout covers the whole download: it is too short for
        // the installer on a slow connection.
        let client = Client::builder()
            .timeout(SEARCH_INTERVAL)
            .build()
            .expect("the HTTP client is created");
        let content = client
            .get(format!("{RELEASES}/download/v{version}/{file}"))
            .send()
            .ok()?
            .error_for_status()
            .ok()?
            .bytes()
            .ok()?;
        Some(content.into())
    }

    fn installer_folder(&self) -> PathBuf {
        let temp = env::var_os("TEMP").expect("Windows sets TEMP");
        PathBuf::from(temp).join("Notch")
    }

    fn start_installer(&self, installer: &Path) -> bool {
        Command::new(installer)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .spawn()
            .is_ok()
    }
}
