//! Builds the two C files: `cef/engine.c` (the only C that knows Chromium, against
//! Arch's `cef` headers at one fixed API version, which covers about 20 Chromium
//! releases, so a pacman update needs nothing from us) and `cef/page.c` (the page's
//! Wayland surface under our window). Links the system's `libcef.so`. Writes the brand
//! logo table (`src/brands.rs`) from what `brands/fetch.sh` put in `brands/out/`.
use std::path::Path;

fn main() {
    logos();
    cc::Build::new().file("cef/engine.c").file("cef/page.c").include("/usr/include/cef").define("CEF_API_VERSION", "15600").flag("-std=gnu11").warnings(true).compile("mpengine");
    println!("cargo:rustc-link-search=native=/usr/lib/cef");
    println!("cargo:rustc-link-lib=dylib=cef");
    println!("cargo:rustc-link-lib=dylib=wayland-client");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/cef");
    println!("cargo:rerun-if-changed=cef");
}

/// `$OUT_DIR/brands.rs`: every logo as (its name less hyphens, its file's bytes), sorted by
/// name, Boxicons' first on a clash. No `brands/out/` (run `brands/fetch.sh`): an empty table,
/// so the browser still builds and shows the sites' own logos.
fn logos() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("brands/out");
    println!("cargo:rerun-if-changed={}", root.join("fetched").display());
    let mut all: Vec<(String, String)> = Vec::new();
    for pack in ["bx", "si"] {
        let Ok(files) = std::fs::read_dir(root.join(pack)) else { continue };
        let mut files: Vec<_> = files.flatten().map(|f| f.path()).collect();
        files.sort();
        for f in files {
            let key = f.file_stem().unwrap_or_default().to_string_lossy().replace('-', "");
            if !all.iter().any(|(k, _)| *k == key) {
                all.push((key, f.display().to_string()));
            }
        }
    }
    if all.is_empty() {
        println!("cargo:warning=no brand logos: run apps/browser/brands/fetch.sh");
    }
    all.sort();
    let rows: String = all.iter().map(|(k, f)| format!("    ({k:?}, include_bytes!({f:?})),\n")).collect();
    let out = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("brands.rs");
    #[allow(clippy::disallowed_methods, reason = "a build file in OUT_DIR, made afresh each build")]
    std::fs::write(out, format!("pub static BRANDS: &[(&str, &[u8])] = &[\n{rows}];\n")).expect("brands.rs");
}
