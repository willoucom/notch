use std::{collections::HashMap, process::Command};

fn main() {
    export_oauth_client("google");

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

/// Gives the code, as environment variables of its compilation, the identifier
/// and the secret of the OAuth client that the encrypted file of `provider`
/// holds.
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
