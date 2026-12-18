fn main() {
    #[cfg(target_os = "windows")]
    for lib in [
        "d3d11",
        "dxgi",
        "mf",
        "mfplat",
        "mfuuid",
        "user32",
        "ws2_32",
        "ole32",
        "oleaut32",
        "wmcodecdspuuid",
    ] {
        println!("cargo:rustc-link-lib={lib}");
    }
    #[cfg(target_os = "macos")]
    for lib in [
        "CoreGraphics",
        "ScreenCaptureKit",
        "VideoToolbox",
        "CoreMedia",
        "CoreVideo",
        "Metal",
        "QuartzCore",
        "Foundation",
        "IOKit",
        "AppKit",
        "CoreImage",
    ] {
        println!("cargo:rustc-link-lib=framework={lib}");
    }
    println!("cargo:rerun-if-changed=src");
    #[cfg(windows)]
    {
        println!("cargo:rustc-link-lib=cfgmgr32");
        cc::Build::new()
            .cpp(true)
            .flags(["/std:c++17", "/EHsc", "/utf-8"])
            .file("src/display/windows.cpp")
            .compile("prism");
    }
    #[cfg(target_os = "macos")]
    cc::Build::new()
        .cpp(true)
        .flags(["-std=c++17", "-fobjc-arc", "-fblocks"])
        .file("src/display/macos.mm")
        .compile("prism");
    tauri_build::build();
}
