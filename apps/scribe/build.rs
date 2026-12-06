// Links libsherpa-onnx-c-api.so (the voice prints, Scribe plan step 4) from sherpa-onnx's
// ready-made Linux release that sherpa/fetch.sh unpacks into sherpa/out/ (run it once
// before the first build), and finds it there at run time; its own RPATH ($ORIGIN) finds
// libonnxruntime.so beside it. apps/voice/build.rs's way.
use std::{env, path::PathBuf};

fn main() {
    let lib = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("sherpa/out/lib");
    let so = lib.join("libsherpa-onnx-c-api.so");
    assert!(so.exists(), "{}: missing (run apps/scribe/sherpa/fetch.sh)", so.display());
    println!("cargo:rerun-if-changed={}", so.display());
    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=dylib=sherpa-onnx-c-api");
    // shortcut: the library is found in this checkout by its full path; a package puts it beside the program ($ORIGIN) instead.
    println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.display());
}
