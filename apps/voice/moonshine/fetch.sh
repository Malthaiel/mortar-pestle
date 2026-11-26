#!/bin/sh
# Fetches the Moonshine library mp-voice links: the makers' own ready-made Linux build
# (libmoonshine.so, the libonnxruntime.so.1 it was built with and found beside it through
# its RUNPATH $ORIGIN, and the C header), release v0.1.6 = commit
# d8d8fa29d05ca67441a7719e70099f9f48917a93 (2026-11-06), MIT. Its files land in out/ beside
# this script, where build.rs looks: run this once before the first build. The tarball is
# pinned by the SHA-256 GitHub lists for it; a second run with this script unchanged does
# nothing. x86_64 only (the makers also publish linux-arm64).
set -eu
V=0.1.6
SHA=0e6074838d47f174b0188533f1819d502f376e77dccb771df5c09380737b76ec
HERE=$(dirname "$(realpath "$0")")
OUT=$HERE/out
if [ -f "$OUT/lib/libmoonshine.so" ] && [ "$(cat "$OUT/fetched" 2>/dev/null)" = "$SHA" ]; then
    echo "Moonshine $V already in $OUT"
    exit 0
fi
rm -rf "$OUT"
mkdir -p "$OUT"
cd "$OUT"
curl -sSfL -A 'MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )' -o lib.tar.gz \
  https://github.com/moonshine-ai/moonshine/releases/download/v$V/moonshine-voice-linux-x86_64.tar.gz
echo "$SHA  lib.tar.gz" | sha256sum -c -
tar xzf lib.tar.gz --strip-components=1
rm lib.tar.gz
echo "$SHA" > fetched
