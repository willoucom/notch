//! Embeds the icon of the application in the executable.

fn main() {
    println!("cargo:rerun-if-changed=notch.rc");
    println!("cargo:rerun-if-changed=../assets/notch.ico");
    embed_resource::compile("notch.rc", embed_resource::NONE)
        .manifest_required()
        .expect("the resource compiler of the Windows SDK compiles notch.rc");
}
