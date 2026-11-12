// ffmpeg-sys-next's FFMPEG_DIR route links only the libav* archives; the outside libraries
// they lean on are the `Libs:` line of each of FFmpeg's own .pc files (a static build lists
// them there: `-pthread -lm -latomic -lopus` for n9.0.2). And the colour pass's shader is
// made from its source with glslc (shaderc) on every change.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    let ffmpeg = PathBuf::from(env::var_os("FFMPEG_DIR").expect("FFMPEG_DIR (root .cargo/config.toml)"));
    let mut libs: Vec<String> = Vec::new();
    for name in ["libavformat", "libavcodec", "libavutil"] {
        let pc = ffmpeg.join(format!("lib/pkgconfig/{name}.pc"));
        let text = fs::read_to_string(&pc).unwrap_or_else(|e| panic!("{}: {e} (run apps/replay/ffmpeg/build.sh)", pc.display()));
        println!("cargo:rerun-if-changed={}", pc.display());
        let line = text.lines().find_map(|l| l.strip_prefix("Libs:")).unwrap_or_default();
        for word in line.split_whitespace() {
            let lib = match word.strip_prefix("-l") {
                Some(l) if !l.starts_with("av") => l,
                _ if word == "-pthread" => "pthread",
                _ => continue,
            };
            if !libs.iter().any(|l| l == lib) {
                libs.push(lib.to_owned());
            }
        }
    }
    for lib in &libs {
        println!("cargo:rustc-link-lib={lib}");
    }

    println!("cargo:rerun-if-changed=shader/nv12.comp");
    let spv = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("nv12.spv");
    let made = Command::new("glslc").args(["-O", "--target-env=vulkan1.3", "shader/nv12.comp", "-o"]).arg(&spv).status();
    assert!(made.is_ok_and(|s| s.success()), "glslc could not build shader/nv12.comp (Arch: shaderc)");
}
