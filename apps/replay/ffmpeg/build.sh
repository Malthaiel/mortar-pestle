#!/bin/sh
# Builds the slim static FFmpeg mp-replay links: the hevc_vulkan and libopus encoders, the
# mp4 muxer, file output; nothing else (no programs, filters, scalers, devices or network).
# Its files land in out/ beside this script, where the root .cargo/config.toml points
# ffmpeg-sys-next (FFMPEG_DIR): run this once before the first build of the workspace.
# Built 2026-11-11 in 10.6 s (16 jobs); a second run with this script unchanged does nothing.
#
# The release is FFmpeg's own n9.0.2 tarball; its signature was checked once
# ("FFmpeg release signing key", FCF9 86EA 15E6 E293 A564 4F10 B432 2F04 D676 58D8) and
# the file is pinned by that SHA-256. Built without --enable-gpl: LGPL (Replay Engine
# plan, ledger L6). Needs the Vulkan headers (1.3.277+) and libopus (Arch: vulkan-headers,
# opus); no file of the three libraries built reads the SPIR-V headers.
# usage: build.sh [jobs]
set -eu
V=9.0.2
SHA=8c3850283eb25fa026482078a04051e0be17347b09ef81a0849bec15a96e002e
HERE=$(dirname "$(realpath "$0")")
OUT=$HERE/out
JOBS=${1:-$(nproc)}
STAMP=$(sha256sum "$HERE/build.sh" | cut -d' ' -f1)
if [ -f "$OUT/lib/libavcodec.a" ] && [ "$(cat "$OUT/built" 2>/dev/null)" = "$STAMP" ]; then
    echo "FFmpeg $V already built in $OUT"
    exit 0
fi
mkdir -p "$OUT/src"
cd "$OUT/src"
[ -f ffmpeg-$V.tar.xz ] || curl -sSfL -A 'MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )' -o ffmpeg-$V.tar.xz https://ffmpeg.org/releases/ffmpeg-$V.tar.xz
echo "$SHA  ffmpeg-$V.tar.xz" | sha256sum -c -
rm -rf ffmpeg-$V && tar xf ffmpeg-$V.tar.xz && cd ffmpeg-$V
./configure --prefix="$OUT" \
  --disable-everything --disable-autodetect --disable-doc --disable-programs --disable-x86asm --disable-network \
  --disable-avdevice --disable-avfilter --disable-swscale --disable-swresample \
  --enable-static --disable-shared --enable-pic \
  --enable-vulkan --enable-libopus \
  --enable-encoder=hevc_vulkan,libopus --enable-muxer=mp4 --enable-protocol=file
make -j"$JOBS"
make install
cd .. && rm -rf ffmpeg-$V
echo "$STAMP" > "$OUT/built"
