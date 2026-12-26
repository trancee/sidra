#!/usr/bin/env bash
# Renders the corpus.py subtunes with the pinned VICE 3.10 vsid (.tools/vice-3.10 from `cargo xtask oracles`; reSID, engine/model 256 = 6581 or
# 257 = 8580 from the tune header) to .cache/t2/render/<tune>-<n>-vice-mix.wav. vsid's WAV playback device
# only produces data at real-time speed (-warp yields an empty file), so this takes ~60 s per batch of $JOBS
# subtunes (~15 min for the full corpus with 14 cores). Multi-SID output is vsid's own mono mix.
# `cargo xtask verify t2` runs it for missing renders: sidra follows vsid's PSID driver timing (spec §4.3).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/.cache/t2/render"
JOBS="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || nproc)}"
mkdir -p "$OUT"
export ROOT OUT VSID="$ROOT/.tools/vice-3.10/bin/vsid"
python3 "$ROOT/scripts/t2-calibrate/corpus.py" >/dev/null
python3 - "$ROOT/.cache/t2/corpus.csv" <<'PY' |
import csv, sys
for r in csv.DictReader(open(sys.argv[1])):
    if r["renderable"] == "True":
        for n in r["subtunes"].split():
            print(r["path"], r["tune"], n, 257 if r["model"] == "8580" else 256)
PY
xargs -P "$JOBS" -L1 bash -c '
  sid=$ROOT/$1 wav="$OUT/$2-$3-vice-mix.wav" n=$3 engine=$4
  [ -s "$wav" ] && exit 0
  # 60 s PAL = 60 * 985248 cycles (+1 frame so the last fragment is flushed); exit code 1 = cycle limit reached.
  # -pal -keepenv forces PAL like sidplayfp -vpf: without -keepenv ("Override PSID settings for Video standard
  # and SID model", vsid -help) an NTSC header wins over -pal. The model comes from -sidenginemodel.
  "$VSID" -default -console -seed 1 -pal -keepenv \
    -kernal "$ROOT/files/ROM/kernal.901227-03.bin" -basic "$ROOT/files/ROM/basic.901226-01.bin" -chargen "$ROOT/files/ROM/characters.901225-01.bin" \
    -sidenginemodel "$engine" -soundrate 48000 -soundoutput 1 -sounddev wav -soundarg "$wav" \
    -limitcycles $((60 * 985248 + 19656)) -tune "$n" "$sid" >/dev/null 2>&1 </dev/null || [ $? -eq 1 ]
' _
ls "$OUT"/*-vice-mix.wav | wc -l
