#!/usr/bin/env bash
# Installs the pinned T2 oracles. Brew bottles system-wide; everything else under .tools/ (gitignored).
# libsidplayfp 3.x (brew) dropped reSID and moved reSIDfp out, so the reSID-vs-reSIDfp oracle is
# built from the last 2.x release tarballs, which bundle both engines.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TOOLS="$ROOT/.tools"
LIB_VER=2.16.1
LIB_SHA=ace0f73c2ef8645ab069ce1b298b10e31e36af7b5996109983b2b67ad60ff3ca
CLI_VER=2.16.2
CLI_SHA=887edcf2d8f9707a65e9ff9af3c33de18da85fcd9d7ac6f3ddc170f9588299a4
PREFIX="$TOOLS/sidplayfp-$CLI_VER"
JOBS="$(sysctl -n hw.ncpu 2>/dev/null || nproc)"

brew install vice pkg-config python@3.13   # vice 3.10 (vsid)
mkdir -p "$TOOLS/src"

fetch() { # url sha256 file
  [ -f "$TOOLS/src/$3" ] || curl -fsSL -o "$TOOLS/src/$3" "$1"
  echo "$2  $TOOLS/src/$3" | shasum -a 256 -c -
}

if [ ! -x "$PREFIX/bin/sidplayfp" ]; then
  fetch "https://github.com/libsidplayfp/libsidplayfp/releases/download/v$LIB_VER/libsidplayfp-$LIB_VER.tar.gz" "$LIB_SHA" "libsidplayfp-$LIB_VER.tar.gz"
  fetch "https://github.com/libsidplayfp/sidplayfp/releases/download/v$CLI_VER/sidplayfp-$CLI_VER.tar.gz" "$CLI_SHA" "sidplayfp-$CLI_VER.tar.gz"
  cd "$TOOLS/src"
  tar xzf "libsidplayfp-$LIB_VER.tar.gz" && tar xzf "sidplayfp-$CLI_VER.tar.gz"
  (cd "libsidplayfp-$LIB_VER" && ./configure --prefix="$PREFIX" --disable-shared --without-gcrypt --without-exsid --without-usbsid >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)
  (cd "sidplayfp-$CLI_VER" && PKG_CONFIG_PATH="$PREFIX/lib/pkgconfig" ./configure --prefix="$PREFIX" >/dev/null && make -j"$JOBS" >/dev/null && make install >/dev/null)
fi

# ROMs (only kernal/basic/chargen are used; sidplayfp reads them via sidplayfp.ini)
mkdir -p "$TOOLS/sidplayfp-config/sidplayfp"
cat > "$TOOLS/sidplayfp-config/sidplayfp/sidplayfp.ini" <<INI
[SIDPlayfp]
Kernal Rom = $ROOT/files/ROM/kernal.901227-03.bin
Basic Rom = $ROOT/files/ROM/basic.901226-01.bin
Chargen Rom = $ROOT/files/ROM/characters.901225-01.bin
INI

# Python metrics venv
if [ ! -x "$TOOLS/venv/bin/python" ]; then
  /opt/homebrew/bin/python3.13 -m venv "$TOOLS/venv"
  "$TOOLS/venv/bin/pip" install -q numpy==2.3.5 scipy==1.16.3
fi

"$PREFIX/bin/sidplayfp" --help 2>&1 | head -1
brew list --versions vice
"$TOOLS/venv/bin/python" -c 'import numpy, scipy; print("numpy", numpy.__version__, "scipy", scipy.__version__)'
