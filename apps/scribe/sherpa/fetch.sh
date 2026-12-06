#!/bin/sh
# Fetches what mp-scribe's voice prints need (Scribe plan step 4): sherpa-onnx's own
# ready-made Linux library (libsherpa-onnx-c-api.so and the libonnxruntime.so it finds
# beside it through its RPATH $ORIGIN), release v2.0.3 (2026-11-22), Apache-2.0, the
# build without speech synthesis; and the voice model, 3D-Speaker's ERes2Net (VoxCeleb), as
# sherpa-onnx publishes it (its release tag is spelled `speaker-recongition-models`): picked
# 2026-12-06 by test, not by the makers' tables. On his Discord clip's clean lines,
# WeSpeaker's ResNet293-LM (first in its makers' table) put 30% of friend pairs wrong,
# ERes2Net 2%; on the meetings (one person on two days) 11% vs 5%; at half the memory. Both land in out/
# beside this script, where build.rs and mp-scribe look: run this once before the first
# build. Each file is pinned by the SHA-256 GitHub lists for it; a second run with this
# script unchanged does nothing. x86_64 only.
set -eu
V=2.0.3
LIB_SHA=7e8dcc277dfab8efdb4a3461df46983fa565a95313732ecb4ae1682f0b3ff58d
MODEL=3dspeaker_speech_eres2net_sv_en_voxceleb_16k.onnx
MODEL_SHA=c4947caf150b8502fdd75bbe4089b971ab1ec42e90ee3ba547faca2cde44d9ee
HERE=$(dirname "$(realpath "$0")")
OUT=$HERE/out
if [ "$(cat "$OUT/fetched" 2>/dev/null)" = "$LIB_SHA $MODEL_SHA" ]; then
    echo "sherpa-onnx $V and the voice model already in $OUT"
    exit 0
fi
rm -rf "$OUT"
mkdir -p "$OUT"
cd "$OUT"
get() { curl -sSfL -A 'MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )' -o "$1" "$2"; echo "$3  $1" | sha256sum -c -; }
get lib.tar.bz2 https://github.com/k2-fsa/sherpa-onnx/releases/download/v$V/sherpa-onnx-v$V-linux-x64-shared-no-tts-lib.tar.bz2 $LIB_SHA
tar xjf lib.tar.bz2 --strip-components=1
rm lib.tar.bz2
get $MODEL https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/$MODEL $MODEL_SHA
echo "$LIB_SHA $MODEL_SHA" > fetched
