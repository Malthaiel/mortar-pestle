#!/bin/sh
# Fetches the brand logos the browser draws for a tab's site in one colour (his asks
# 2026-12-08): Boxicons' brands (@boxicons/core 3.0.0, MIT: the same family as every other
# picture of ours) and Simple Icons (16.40.0, CC0: the rest; the logos are their owners'
# trademarks, see its DISCLAIMER.md), from npm, each tarball pinned by its SHA-256. Into
# out/ beside this script, where build.rs looks: out/bx/<name>.svg (the brands, less their
# -alt / -square / -old / -circle twins) and out/si/<slug>.svg, its viewBox widened from the
# edge-to-edge 24 to Boxicons' 20-of-24 live area so both draw the same size. A second run
# with this script unchanged does nothing.
set -eu
BX=3.0.0
BX_SHA=a8c642b4e8ba571b59444a9be5e81bb7feb8409f7596aab6b58744301a7e559b
SI=16.40.0
SI_SHA=c7293ec016844f821821714be22baf8e081a70f90fb39dab03913dd7850ee2b6
HERE=$(dirname "$(realpath "$0")")
OUT=$HERE/out
if [ "$(cat "$OUT/fetched" 2>/dev/null)" = "$BX_SHA $SI_SHA" ]; then
    echo "brand logos already in $OUT"
    exit 0
fi
rm -rf "$OUT"
mkdir -p "$OUT/bx" "$OUT/si" "$OUT/tmp"
cd "$OUT/tmp"
AGENT='MortarPestle/0.1 ( https://github.com/Malthaiel/mortar-pestle )'
curl -sSfL -A "$AGENT" -o bx.tgz https://registry.npmjs.org/@boxicons/core/-/core-$BX.tgz
curl -sSfL -A "$AGENT" -o si.tgz https://registry.npmjs.org/simple-icons/-/simple-icons-$SI.tgz
echo "$BX_SHA  bx.tgz" | sha256sum -c -
echo "$SI_SHA  si.tgz" | sha256sum -c -
tar xzf bx.tgz package/svg/brands
tar xzf si.tgz package/icons
for f in package/svg/brands/bx-*.svg; do
    case $f in *-alt.svg | *-square.svg | *-old.svg | *-circle.svg) continue ;; esac
    name=${f##*/bx-}
    cp "$f" "$OUT/bx/$name"
done
for f in package/icons/*.svg; do
    sed 's/viewBox="0 0 24 24"/viewBox="-2.4 -2.4 28.8 28.8"/' "$f" > "$OUT/si/${f##*/}"
done
cd "$OUT"
rm -rf tmp
echo "$BX_SHA $SI_SHA" > fetched
echo "brand logos: $(ls bx | wc -l) Boxicons, $(ls si | wc -l) Simple Icons in $OUT"
