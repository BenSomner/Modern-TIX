//! Compiles the settings window, and adds the icon, version details and manifest to the exe.

fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/settings.slint", config)
        .expect("couldn't compile the settings window");

    println!("cargo::rerun-if-changed=assets/icon.ico");
    println!("cargo::rerun-if-changed=app.manifest");

    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set_manifest_file("app.manifest")
        .set("ProductName", "Modern TIX")
        // Shown as the app's name in Task Manager
        .set("FileDescription", "Modern TIX")
        .set("LegalCopyright", "Copyright © 2026 Ben Somner")
        .compile()
        .expect("couldn't add the icon and version details; is the Windows SDK installed?");
}
