// Stops the build when Apple's fonts are missing: the apps' letters (SF Pro Text and SF Pro
// Display, Apple's static files) are read from the shared font folder, not built in (Apple
// Look chat 26), and the tests read fonts/out/ itself; fonts/fetch.sh downloads them there
// (they never enter git: Apple's licence).
use std::{env, path::PathBuf};

fn main() {
    let font = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("fonts/out/SF-Pro-Text-Regular.otf");
    assert!(font.exists(), "{}: missing (run crates/mp-ui/fonts/fetch.sh)", font.display());
    println!("cargo:rerun-if-changed={}", font.display());
}
