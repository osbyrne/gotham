fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/mac.m");
        for framework in ["AppKit", "ApplicationServices", "ServiceManagement"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        cc::Build::new()
            .file("src/mac.m")
            .flag("-fobjc-arc")
            .compile("mac");
    }
    tauri_build::build()
}
