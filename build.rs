//! Embeds `app.manifest` (Common Controls v6, Per-Monitor V2 DPI awareness)
//! with MSVC linker arguments: no resource compiler, no build dependency.
//!
//! Decrypts Notch's Google client ID and secret with SOPS (spec GML, design
//! D6) into `NOTCH_GOOGLE_CLIENT_ID` and `NOTCH_GOOGLE_CLIENT_SECRET`. Without
//! SOPS or its key, the build goes on without them and warns: only the Gmail
//! sign-in fails. The values are never printed.

use std::process::Command;

const SECRETS: &str = "secrets/google.enc.env";
const NAMES: [&str; 2] = ["NOTCH_GOOGLE_CLIENT_ID", "NOTCH_GOOGLE_CLIENT_SECRET"];

fn main() {
    google_secrets();
    println!("cargo:rerun-if-changed=app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo");
    let manifest = std::path::Path::new(&dir).join("app.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
}

fn google_secrets() {
    println!("cargo:rerun-if-changed={SECRETS}");
    println!("cargo:rerun-if-env-changed=SOPS_AGE_KEY");
    println!("cargo:rerun-if-env-changed=SOPS_AGE_KEY_FILE");
    match decrypt() {
        Ok(values) => {
            for (name, value) in values {
                println!("cargo:rustc-env={name}={value}");
            }
        }
        Err(reason) => println!(
            "cargo:warning=Gmail sign-in disabled in this build: {reason} (docs/installation.md)"
        ),
    }
}

fn decrypt() -> Result<Vec<(&'static str, String)>, String> {
    let output = Command::new("sops")
        .args(["decrypt", "--input-type", "dotenv", "--output-type", "dotenv", SECRETS])
        .output()
        .map_err(|_| "sops was not found".to_string())?;
    if !output.status.success() {
        return Err(format!("sops could not decrypt {SECRETS}"));
    }
    let text = String::from_utf8(output.stdout).map_err(|_| format!("{SECRETS} is not UTF-8"))?;
    NAMES
        .iter()
        .map(|&name| {
            text.lines()
                .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
                .map(|value| (name, value.trim_end().to_string()))
                .ok_or(format!("{name} is missing from {SECRETS}"))
        })
        .collect()
}
