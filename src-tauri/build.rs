fn main() {
    #[cfg(target_os = "macos")]
    swift_rs::SwiftLinker::new("13.0")
        .with_package("TwentyNative", "native")
        .link();

    tauri_build::build()
}
