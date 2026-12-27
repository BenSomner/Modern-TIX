//! Adds the icon, version details and manifest to the exe.

fn main() {
    println!("cargo::rerun-if-changed=../TixClock.ico");
    println!("cargo::rerun-if-changed=app.manifest");

    winresource::WindowsResource::new()
        .set_icon("../TixClock.ico")
        .set_manifest_file("app.manifest")
        .set("ProductName", "Modern TIX")
        // Shown as the app's name in Task Manager
        .set("FileDescription", "Modern TIX")
        .set("LegalCopyright", "Copyright © 2026 Ben Somner")
        .compile()
        .expect("couldn't add the icon and version details; is the Windows SDK installed?");
}
