//! Embeds `app.manifest` (Common Controls v6, Per-Monitor V2 DPI awareness)
//! and the `assets/notch.ico` logo (spec INS) with MSVC linker arguments: no
//! resource compiler, no build dependency.
//!
//! Decrypts with SOPS Notch's Google client ID and secret (spec GML, design
//! D6) into `NOTCH_GOOGLE_CLIENT_ID` and `NOTCH_GOOGLE_CLIENT_SECRET`, and its
//! GitLab.com application ID (spec GLB, design D7) into
//! `NOTCH_GITLAB_CLIENT_ID`, its GitHub OAuth App client ID (spec GHB, design
//! D8) into `NOTCH_GITHUB_CLIENT_ID`, and its Microsoft application ID (spec
//! OTK, design D2) into `NOTCH_MICROSOFT_CLIENT_ID`. Without SOPS or its key, the build
//! goes on without them and warns: only the sign-ins that need them fail. When
//! `NOTCH_REQUIRE_SIGN_INS` is `true`, as in the CI with the key (spec REL), the
//! build fails instead. The values are never printed.

use std::process::Command;

/// Each encrypted file, the variables it holds, and the sign-in that fails
/// without them.
const SECRETS: [(&str, &[&str], &str); 4] = [
    ("../secrets/google.enc.env", &["NOTCH_GOOGLE_CLIENT_ID", "NOTCH_GOOGLE_CLIENT_SECRET"], "Gmail sign-in"),
    ("../secrets/gitlab.enc.env", &["NOTCH_GITLAB_CLIENT_ID"], "GitLab.com sign-in"),
    ("../secrets/github.enc.env", &["NOTCH_GITHUB_CLIENT_ID"], "GitHub sign-in"),
    ("../secrets/microsoft.enc.env", &["NOTCH_MICROSOFT_CLIENT_ID"], "Outlook 365 sign-in"),
];
const ICON: &str = "../assets/notch.ico";

fn main() {
    resources();
    // Last, so that no other failure of the script shows the values it prints
    // (spec REL, AC33).
    secrets();
}

fn resources() {
    println!("cargo:rerun-if-changed=app.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo");
    let manifest = std::path::Path::new(&dir).join("app.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());

    println!("cargo:rerun-if-changed={ICON}");
    let ico = std::fs::read(std::path::Path::new(&dir).join(ICON)).expect("assets/notch.ico is readable");
    let out = std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
    let res = std::path::Path::new(&out).join("icon.res");
    std::fs::write(&res, icon_res(&ico)).expect("OUT_DIR is writable");
    // The MSVC linker takes compiled resource files as input.
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

/// Turns an ICO file into a compiled resource file: one `RT_ICON` per image
/// and the `RT_GROUP_ICON` 1 that lists them, the first group Explorer shows.
/// Formats: ICO `ICONDIR`, resource `RESOURCEHEADER` and `GRPICONDIR`
/// (learn.microsoft.com, "Resource-Definition Statements" > "Resource File Formats").
fn icon_res(ico: &[u8]) -> Vec<u8> {
    let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
    let dword = |at: usize| u32::from_le_bytes([ico[at], ico[at + 1], ico[at + 2], ico[at + 3]]);
    let count = word(4);

    // A .res file starts with an empty entry.
    let mut res = Vec::new();
    resource(&mut res, 0, 0, &[]);

    let mut group = Vec::new();
    group.extend_from_slice(&[0, 0, 1, 0]);
    group.extend_from_slice(&count.to_le_bytes());
    for i in 0..count {
        let entry = 6 + 16 * usize::from(i);
        let size = dword(entry + 8) as usize;
        let offset = dword(entry + 12) as usize;
        let id = i + 1;
        resource(&mut res, RT_ICON, id, &ico[offset..offset + size]);
        // GRPICONDIRENTRY: the ICONDIRENTRY with the image id instead of its offset.
        group.extend_from_slice(&ico[entry..entry + 12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    resource(&mut res, RT_GROUP_ICON, 1, &group);
    res
}

/// Appends one `RESOURCEHEADER` with ordinal type and name, then its data,
/// padded to a 4-byte boundary.
fn resource(res: &mut Vec<u8>, kind: u16, name: u16, data: &[u8]) {
    const HEADER_SIZE: u32 = 32;
    const MOVEABLE_DISCARDABLE: u16 = 0x1010;
    let len = u32::try_from(data.len()).expect("an icon image is smaller than 4 GB");
    res.extend_from_slice(&len.to_le_bytes());
    res.extend_from_slice(&HEADER_SIZE.to_le_bytes());
    for ordinal in [kind, name] {
        res.extend_from_slice(&0xFFFFu16.to_le_bytes());
        res.extend_from_slice(&ordinal.to_le_bytes());
    }
    res.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    let flags = if kind == 0 { 0 } else { MOVEABLE_DISCARDABLE };
    res.extend_from_slice(&flags.to_le_bytes());
    res.extend_from_slice(&0u16.to_le_bytes()); // LanguageId: neutral
    res.extend_from_slice(&0u32.to_le_bytes()); // Version
    res.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    res.extend_from_slice(data);
    res.resize(res.len().next_multiple_of(4), 0);
}

fn secrets() {
    println!("cargo:rerun-if-env-changed=SOPS_AGE_KEY");
    println!("cargo:rerun-if-env-changed=SOPS_AGE_KEY_FILE");
    println!("cargo:rerun-if-env-changed=NOTCH_REQUIRE_SIGN_INS");
    let mut values = Vec::new();
    let mut disabled = Vec::new();
    for (file, names, sign_in) in SECRETS {
        println!("cargo:rerun-if-changed={file}");
        match decrypt(file, names) {
            Ok(found) => values.extend(found),
            Err(reason) => disabled.push(format!("{sign_in} disabled in this build: {reason}")),
        }
    }
    // The CI asks for every sign-in when it has the key (spec REL, AC31). Exits
    // before printing any value: cargo shows a failed build script's stdout.
    if !disabled.is_empty() && std::env::var("NOTCH_REQUIRE_SIGN_INS").as_deref() == Ok("true") {
        for line in &disabled {
            eprintln!("{line}");
        }
        std::process::exit(1);
    }
    for line in disabled {
        println!("cargo:warning={line} (docs/installation.md)");
    }
    for (name, value) in values {
        println!("cargo:rustc-env={name}={value}");
    }
}

fn decrypt(file: &str, names: &[&'static str]) -> Result<Vec<(&'static str, String)>, String> {
    let output = Command::new("sops")
        .args(["decrypt", "--input-type", "dotenv", "--output-type", "dotenv", file])
        .output()
        .map_err(|_| "sops was not found".to_string())?;
    if !output.status.success() {
        return Err(format!("sops could not decrypt {file}"));
    }
    let text = String::from_utf8(output.stdout).map_err(|_| format!("{file} is not UTF-8"))?;
    names
        .iter()
        .map(|&name| {
            text.lines()
                .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
                .map(|value| (name, value.trim_end().to_string()))
                .ok_or(format!("{name} is missing from {file}"))
        })
        .collect()
}
