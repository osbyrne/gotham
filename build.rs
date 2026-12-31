fn main() {
    println!("cargo:rerun-if-changed=blood/desktop/mac_host.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("blood/desktop/mac_host.m")
            .flag("-fobjc-arc")
            .compile("gotham_mac_host");
        for framework in [
            "AppKit",
            "ApplicationServices",
            "ServiceManagement",
            "CoreGraphics",
            "Foundation",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
