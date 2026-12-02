#!/usr/bin/env bash
# Reproduces the oracle open-question probes (issue 13): VICE 3.10 WAV recording from CLI flags,
# -limitcycles flushing, -warp, -seed determinism, -sounddev dump format incl. multi-SID, and
# sidplayfp render determinism per engine. Writes scratch files to .cache/t2/probes.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
P="$ROOT/.cache/t2/probes"; mkdir -p "$P"
SIDPLAYFP="$ROOT/.tools/sidplayfp-2.16.2/bin/sidplayfp"
export XDG_CONFIG_HOME="$ROOT/.tools/sidplayfp-config"
TUNE="$ROOT/files/Wizball.sid"
ROMS=(-kernal "$ROOT/files/ROM/kernal.901227-03.bin" -basic "$ROOT/files/ROM/basic.901226-01.bin" -chargen "$ROOT/files/ROM/characters.901225-01.bin")
VSID="$ROOT/.tools/vice-3.10/bin/vsid"
V=("$VSID" -default -console "${ROMS[@]}" -tune 4)
size() { echo $(( $(stat -f%z "$1" 2>/dev/null || stat -c%s "$1") - 44 )); }

echo "== VICE: WAV recording (3 s, data bytes after 44-byte header)"
"${V[@]}" -limitcycles $((3*985248)) -sounddev dummy -soundrecdev wav -soundrecarg "$P/rec.wav" "$TUNE" >/dev/null 2>&1; echo "soundrecdev wav (exit $?): $(size "$P/rec.wav")"
"${V[@]}" -limitcycles $((3*985248)) -sounddev wav -soundarg "$P/dev.wav" "$TUNE" >/dev/null 2>&1; echo "sounddev wav (exit $?): $(size "$P/dev.wav")"
"${V[@]}" -limitcycles $((3*985248)) -sounddev wav -soundarg "$P/warp.wav" -warp "$TUNE" >/dev/null 2>&1; echo "sounddev wav -warp (exit $?): $(size "$P/warp.wav")"

echo "== VICE: determinism (seed is random per run unless -seed is given)"
for r in a b; do "${V[@]}" -limitcycles $((3*985248)) -seed 1 -sounddev wav -soundarg "$P/seed-$r.wav" "$TUNE" >/dev/null 2>&1; done
for r in a b; do "${V[@]}" -limitcycles $((3*985248)) -sounddev wav -soundarg "$P/noseed-$r.wav" "$TUNE" >/dev/null 2>&1; done
shasum "$P"/seed-?.wav "$P"/noseed-?.wav

echo "== VICE: dump format (<delta_cycles> <register> <value>, decimal) and multi-SID"
python3 - "$P/3sid.sid" <<'PY'
import struct, sys
code = bytes([0xA9,0x0F,0x8D,0x18,0xD4, 0xA9,0x05,0x8D,0x38,0xD4, 0x60,
              0xA9,0x01,0x8D,0x01,0xD4, 0xA9,0x02,0x8D,0x21,0xD4, 0xA9,0x03,0x8D,0x41,0xD4, 0x60])
h = bytearray(0x7C); h[0:4] = b"PSID"
struct.pack_into(">HHHHHHHI", h, 4, 4, 0x7C, 0, 0x1000, 0x100B, 1, 1, 0)
struct.pack_into(">H", h, 0x76, 0x14); h[0x7A], h[0x7B] = 0x42, 0x44  # PAL 6581; SIDs at $D420, $D440
open(sys.argv[1], "wb").write(bytes(h) + struct.pack("<H", 0x1000) + code)
PY
"$VSID" -default -console "${ROMS[@]}" -seed 1 -warp -limitcycles 60000 -sounddev dump -soundarg "$P/3sid.dump" "$P/3sid.sid" >/dev/null 2>&1
echo "3-SID tune (init: \$D418=15, \$D438=5; play: \$D401=1, \$D421=2, \$D441=3):"; head -6 "$P/3sid.dump"
for m in "" -warp; do "${V[@]}" -limitcycles 985248 $m -sounddev dump -soundarg "$P/dump$m.txt" "$TUNE" >/dev/null 2>&1; done
shasum "$P"/dump*.txt

echo "== sidplayfp: render twice per engine (20 s)"
for e in resid residfp; do for r in a b; do
  "$SIDPLAYFP" --$e -mof -vpf --delay=0 --fcurve=0.5 --frange=0.5 -cwa -f48000 -p16 -m -os -t20 -fo0 -q -o4 -w"$P/$e-$r.wav" "$TUNE" >/dev/null 2>&1
done; cmp -s "$P/$e-a.wav" "$P/$e-b.wav" && echo "$e: identical" || echo "$e: DIFFERENT"; done
