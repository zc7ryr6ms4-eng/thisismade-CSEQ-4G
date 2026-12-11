#!/usr/bin/env bash
# Baut das Debian-Paket (Ubuntu / Pop!_OS, GNOME und COSMIC) aus target/bundled.
# Aufruf: packaging/build-deb.sh <version>
set -euo pipefail

VERSION="${1:?Version fehlt}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUNDLED="$ROOT/target/bundled"
NAME="thisismade CSEQ-G"
PKG="thisismade-cseq-g"
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
chmod 755 "$STAGE"

install -d "$STAGE/DEBIAN" "$STAGE/usr/lib/vst3" "$STAGE/usr/lib/clap" "$STAGE/usr/share/doc/$PKG"
cp -r "$BUNDLED/$NAME.vst3" "$STAGE/usr/lib/vst3/"
cp "$BUNDLED/$NAME.clap" "$STAGE/usr/lib/clap/"
cp "$ROOT/LICENSE" "$STAGE/usr/share/doc/$PKG/copyright"
cp "$ROOT/thisismade CSEQ-G.md" "$STAGE/usr/share/doc/$PKG/README.md"
find "$STAGE/usr" -type d -exec chmod 755 {} +
find "$STAGE/usr" -type f -exec chmod 644 {} +
find "$STAGE/usr/lib" -name '*.so' -exec chmod 755 {} +
chmod 755 "$STAGE/usr/lib/clap/$NAME.clap"

SIZE="$(du -sk "$STAGE/usr" | cut -f1)"
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $VERSION
Section: sound
Priority: optional
Architecture: amd64
Installed-Size: $SIZE
Conflicts: thisismade-cseq-4g
Replaces: thisismade-cseq-4g
Depends: libc6 (>= 2.35), libx11-6, libx11-xcb1, libxcb1, libxcursor1, libgl1
Maintainer: thisismade <info@thisismade.invalid>
Homepage: https://github.com/zc7ryr6ms4-eng/thisismade-CSEQ-G
Description: thisismade CSEQ-G channel strip (VST3 + CLAP)
 Channel strip in the style of the G-Series console: high/low-pass filters,
 4-band EQ with x3 and /3, compressor and gate/expander with metering.
 Installs to /usr/lib/vst3 and /usr/lib/clap.
EOF

mkdir -p "$ROOT/dist"
dpkg-deb --build --root-owner-group "$STAGE" "$ROOT/dist/${PKG}_${VERSION}_amd64.deb"
echo "dist/${PKG}_${VERSION}_amd64.deb"
