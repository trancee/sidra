#!/usr/bin/env bash
# Renders the corpus from corpus.py (.cache/t2/corpus.csv) for 60 s @ 48 kHz with reSID and reSIDfp, each
# subtune with its header SID model: full mono mix + one solo stem per voice (all other voices muted with -u;
# multi-SID tunes have voices 1..3*sids). Output: .cache/t2/render/<tune>-<n>-<engine>-<mix|v1..v9>.wav.
# Also renders the reSIDfp mix a second time (…-residfp-mix.rerun.wav) to check determinism.
# Failures go to .cache/t2/render-failures.txt; v5 files (rejected by sidplayfp 2.16) are skipped.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SIDPLAYFP="$ROOT/.tools/sidplayfp-2.16.2/bin/sidplayfp"
OUT="$ROOT/.cache/t2/render"
FAIL="$ROOT/.cache/t2/render-failures.txt"
export XDG_CONFIG_HOME="$ROOT/.tools/sidplayfp-config"   # sidplayfp.ini -> files/ROM/
JOBS="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || nproc)}"
# Pinned oracle settings: forced PAL, no power-on delay randomness, reSIDfp filter presets fcurve=0.5 (6581)
# and frange=0.5 (8580, the default), average combined waveforms; mono 16-bit, no fade, single track.
# The model (-mof 6581 / -mnf 8580) is forced per tune from its header; it applies to every SID of the tune.
COMMON=(-vpf --delay=0 --fcurve=0.5 --frange=0.5 -cwa -f48000 -p16 -m -os -t60 -fo0 -q)
mkdir -p "$OUT"; rm -f "$OUT"/.part-*; : > "$FAIL"
python3 "$ROOT/scripts/t2-calibrate/corpus.py" >/dev/null

jobs() {
  python3 - "$ROOT/.cache/t2/corpus.csv" <<'PY'
import csv, sys
for r in csv.DictReader(open(sys.argv[1])):
    if r["renderable"] != "True":
        continue
    for n in r["subtunes"].split():
        for eng in ("resid", "residfp"):
            for part in ["mix"] + [f"v{v}" for v in range(1, 3 * int(r["sids"]) + 1)]:
                print(r["path"], r["tune"], n, r["model"], r["sids"], eng, part)
        print(r["path"], r["tune"], n, r["model"], r["sids"], "residfp", "rerun")
PY
}

render_one() { # path tune n model sids engine part
  local sid=$ROOT/$1 tune=$2 n=$3 model=$4 sids=$5 eng=$6 part=$7 mute=() name v
  if [[ $part == v* ]]; then
    for v in $(seq 1 $((3 * sids))); do [ "v$v" = "$part" ] || mute+=("-u$v"); done
  fi
  name="$tune-$n-$eng-$part.wav"; [ "$part" = rerun ] && name="$tune-$n-$eng-mix.rerun.wav"
  [ -s "$OUT/$name" ] && return 0
  if [ "$model" = 8580 ]; then m=-mnf; else m=-mof; fi
  # Render to a .part file and rename, so an interrupted run never leaves a truncated WAV that the next run skips.
  "$SIDPLAYFP" "--$eng" "$m" "${COMMON[@]}" ${mute[@]+"${mute[@]}"} -o"$n" -w"$OUT/.part-$name" "$sid" >/dev/null 2>&1 < /dev/null \
    && mv "$OUT/.part-$name" "$OUT/$name" \
    || { echo "$name exit $?" >> "$FAIL"; rm -f "$OUT/.part-$name"; }
}
export -f render_one; export ROOT SIDPLAYFP OUT FAIL XDG_CONFIG_HOME; export COMMON_STR="${COMMON[*]}"

jobs | xargs -P "$JOBS" -L1 bash -c 'COMMON=($COMMON_STR); render_one "$@"' _
ls "$OUT"/*.wav | wc -l
[ -s "$FAIL" ] && { echo "render failures:"; cat "$FAIL"; } || true
