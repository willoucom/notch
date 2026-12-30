use std::{collections::HashMap, process::Command};

fn main() {
    export_oauth_client("google");
    export_oauth_client("github");
    export_oauth_client("gitlab");
    export_oauth_client("microsoft");
    embed_icon();

    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(HashMap::from([(
            "design-system".into(),
            design_system::SLINT.into(),
        )]))
        // The test bench finds the elements of the island, of the panel and
        // of the notification with it.
        .with_debug_info(true);
    slint_build::compile_with_config("ui/island.slint", config).expect("the island compiles");
}

/// Gives the executable its icon.
fn embed_icon() {
    println!("cargo:rerun-if-changed=notch.rc");
    println!("cargo:rerun-if-changed=../assets/notch.ico");
    embed_resource::compile("notch.rc", embed_resource::NONE)
        .manifest_required()
        .expect("the icon compiles");
}

/// Gives the code, as environment variables of its compilation, the OAuth client
/// that the encrypted file of `provider` holds: its identifier, and its secret
/// when it has one.
fn export_oauth_client(provider: &str) {
    let file = format!("../secrets/{provider}.enc.env");
    println!("cargo:rerun-if-changed={file}");
    let output = Command::new("sops")
        .args(["decrypt", &file])
        .output()
        .expect("SOPS is installed");
    assert!(
        output.status.success(),
        "SOPS decrypts {file}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let variables = String::from_utf8(output.stdout).expect("the file is in UTF-8");
    for variable in variables.lines() {
        println!("cargo:rustc-env={variable}");
    }
}
