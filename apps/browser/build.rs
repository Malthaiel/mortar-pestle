//! Builds the two C files: `cef/engine.c` (the only C that knows Chromium, against
//! Arch's `cef` headers at one fixed API version, which covers about 20 Chromium
//! releases, so a pacman update needs nothing from us) and `cef/page.c` (the page's
//! Wayland surface under our window). Links the system's `libcef.so`.
fn main() {
    cc::Build::new()
        .file("cef/engine.c")
        .file("cef/page.c")
        .include("/usr/include/cef")
        .define("CEF_API_VERSION", "15600")
        .flag("-std=gnu11")
        .warnings(true)
        .compile("mpengine");
    println!("cargo:rustc-link-search=native=/usr/lib/cef");
    println!("cargo:rustc-link-lib=dylib=cef");
    println!("cargo:rustc-link-lib=dylib=wayland-client");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/cef");
    println!("cargo:rerun-if-changed=cef");
}
