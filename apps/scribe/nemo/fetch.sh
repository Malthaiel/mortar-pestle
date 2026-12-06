#!/bin/sh
# Fetches NVIDIA NeMo-Speech.cpp, the speech engine mp-scribe runs as a child: the makers'
# own ready-made Linux CUDA build (the nemo-speech command line, its libraries and the
# CUDA runtime it was built with), release v0.3.1 (2026-12-02), Apache-2.0. Its files land
# in out/ beside this script: run this once before the first job. The tarball (671 MiB) is
# pinned by the SHA-256 the release lists beside it (its .sha256 file, the same digest
# GitHub shows); a second run with this script unchanged does nothing. x86_64 only. The
# models are not in it: nemo-speech downloads them itself on first use, each checked
# against its own pinned size and SHA-256, into NEMO_SPEECH_MODEL_DIR.
set -eu
V=0.3.1
SHA=b9e5e436bb0e1b1958f1a1ddaacf99f68631f0dde7cfb11ecba33464b4f6396a
HERE=$(dirname "$(realpath "$0")")
OUT=$HERE/out
if [ "$(cat "$OUT/fetched" 2>/dev/null)" = "$SHA" ]; then
    echo "NeMo-Speech.cpp $V already in $OUT"
    exit 0
fi
rm -rf "$OUT"
mkdir -p "$OUT"
cd "$OUT"
curl -sSfL -A 'MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )' -o lib.tar.gz \
  https://github.com/NVIDIA/NeMo-Speech.cpp/releases/download/v$V/nemo-speech-$V-linux-x86_64-cuda.tar.gz
echo "$SHA  lib.tar.gz" | sha256sum -c -
tar xzf lib.tar.gz --strip-components=1
rm lib.tar.gz
echo "$SHA" > fetched
