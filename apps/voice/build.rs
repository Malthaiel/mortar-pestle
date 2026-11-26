// Links libmoonshine.so from the makers' ready-made Linux release that moonshine/fetch.sh
// unpacks into moonshine/out/ (run it once before the first build), and finds it there at
// run time; its own RUNPATH ($ORIGIN) finds libonnxruntime.so.1 beside it.
use std::{env, path::PathBuf};

fn main() {
    let lib = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("moonshine/out/lib");
    let so = lib.join("libmoonshine.so");
    assert!(so.exists(), "{}: missing (run apps/voice/moonshine/fetch.sh)", so.display());
    println!("cargo:rerun-if-changed={}", so.display());
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=moonshine");
    // shortcut: the library is found in this checkout by its full path; a package puts it beside the program ($ORIGIN) instead.
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
}
