#!/bin/sh
# Fetches the apps' letters: Apple's SF Pro as its static faces, SF Pro Text (small words)
# and SF Pro Display (20 px and up), upright and slanted, Apple Look chat 25 (his pick
# 2026-12-11: SF Pro set up the KDE Tahoe project's way, two static families, Lexend
# removed). The same files hold Apple's symbols (the bar's pictures, drawn from the font).
# Apple's licence allows its fonts only for mock-ups of apps for Apple's own systems, and
# Apple has had copies of them taken down, so its files never enter git (this repo is
# public): this script downloads Apple's own disk image from its design resources page,
# pinned by SHA-256, and keeps only the faces the apps read in out/ beside it (git-ignored),
# where mp-ui's build.rs and dots' install.sh (the link into ~/.config/mp-shell/fonts) look.
# Run it once before the first build; a second run with this script unchanged does nothing.
# Needs 7-Zip (`7z`, Arch's 7zip): Apple packs it as APFS in a dmg squeezed with LZFSE,
# which nothing else here opens.
set -eu
PRO_SHA=0ad8ad1728212cf481206c98b1e5f8afe6e8d973e14d1c37d125d6e5499ad6ed
HERE=$(dirname "$(realpath "$0")")
OUT=$HERE/out
if [ -f "$OUT/SF-Pro-Text-Regular.otf" ] && [ "$(cat "$OUT/fetched" 2>/dev/null)" = "$PRO_SHA static" ]; then
    echo "SF Pro Text and Display already in $OUT"
    exit 0
fi
command -v 7z >/dev/null || { echo "fetch.sh needs 7z: sudo pacman -S 7zip" >&2; exit 1; }
rm -rf "$OUT"
mkdir -p "$OUT/work"
cd "$OUT/work"
curl -sSfL -A 'MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )' -o SF-Pro.dmg \
    https://devimages-cdn.apple.com/design/resources/download/SF-Pro.dmg
echo "$PRO_SHA  SF-Pro.dmg" | sha256sum -c -
# The dmg holds an installer; the installer's Payload is a gzipped cpio of Library/Fonts.
7z e -y SF-Pro.dmg SFProFonts.pkg >/dev/null
7z e -y SFProFonts.pkg SFProFontsPackage.pkg/Payload >/dev/null
7z x -y Payload >/dev/null    # the gzip, unpacked as Payload~
7z x -y 'Payload~' >/dev/null # the cpio
mv Library/Fonts/SF-Pro-Text-*.otf Library/Fonts/SF-Pro-Display-*.otf "$OUT/"
cd "$OUT"
rm -rf work
echo "$PRO_SHA static" > fetched
ls "$OUT"
