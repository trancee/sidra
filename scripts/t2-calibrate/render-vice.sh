#!/usr/bin/env bash
# Optional: renders every subtune with brew VICE 3.10 vsid (reSID 6581, engine/model 256) to
# .cache/t2/render/<tune>-<n>-vice-mix.wav. vsid's WAV playback device only produces data at
# real-time speed (-warp yields an empty file), so this takes ~60 s per batch of $JOBS subtunes.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="$ROOT/.cache/t2/render"
JOBS="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || nproc)}"
mkdir -p "$OUT"
export ROOT OUT
songs() { python3 -c 'import sys;d=open(sys.argv[1],"rb").read();print(int.from_bytes(d[14:16],"big"))' "$1"; }
for sid in "$ROOT"/files/*.sid "$ROOT"/files/*/*.sid; do
  for n in $(seq 1 "$(songs "$sid")"); do echo "$sid $n"; done
done | xargs -P "$JOBS" -L1 bash -c '
  sid=$1 n=$2 wav="$OUT/$(basename "$sid" .sid)-$n-vice-mix.wav"
  [ -s "$wav" ] && exit 0
  # 60 s PAL = 60 * 985248 cycles (+1 frame so the last fragment is flushed); exit code 1 = cycle limit reached
  vsid -default -console -seed 1 \
    -kernal "$ROOT/files/ROM/kernal.901227-03.bin" -basic "$ROOT/files/ROM/basic.901226-01.bin" -chargen "$ROOT/files/ROM/characters.901225-01.bin" \
    -sidenginemodel 256 -soundrate 48000 -soundoutput 1 -sounddev wav -soundarg "$wav" \
    -limitcycles $((60 * 985248 + 19656)) -tune "$n" "$sid" >/dev/null 2>&1 </dev/null || [ $? -eq 1 ]
' _
ls "$OUT"/*-vice-mix.wav | wc -l
