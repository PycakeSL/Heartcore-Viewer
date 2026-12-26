//! The icon and the version block of the Unlocker's executable (see the
//! viewer's build script).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = "../../assets/branding/heartcore.ico";
        println!("cargo:rerun-if-changed={icon}");
        let version = std::env::var("DEP_AURORA_VERSION_DISPLAY").expect("aurora-version's build script supplies the version");
        winresource::WindowsResource::new()
            .set_icon(icon)
            .set("ProductName", "Heartcore Viewer")
            .set("FileDescription", "Heartcore Unlocker")
            .set("OriginalFilename", "heartcore-unlock.exe")
            .set("ProductVersion", &version)
            .set("FileVersion", &version)
            .compile_for("aurora-unlock")
            .expect("rc.exe of the Windows SDK embeds the icon and the version");
    }
}
