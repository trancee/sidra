#!/usr/bin/env bash
# Renders every subtune of files/**/*.sid for 60 s @ 48 kHz with reSID and reSIDfp (pinned 6581 preset):
# full mix + one solo stem per voice (other two muted with -u). Output: .cache/t2/render/<tune>-<n>-<engine>-<mix|v1|v2|v3>.wav
# Also renders the reSIDfp mix a second time (…-residfp-mix.rerun.wav) to check determinism.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SIDPLAYFP="$ROOT/.tools/sidplayfp-2.16.2/bin/sidplayfp"
OUT="$ROOT/.cache/t2/render"
export XDG_CONFIG_HOME="$ROOT/.tools/sidplayfp-config"   # sidplayfp.ini -> files/ROM/
JOBS="${JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || nproc)}"
# Pinned oracle settings: forced 6581 + PAL, no power-on delay randomness, reSIDfp 6581 filter preset
# fcurve=0.5 frange=0.5, average combined waveforms; mono 16-bit, no fade, single track.
COMMON=(-mof -vpf --delay=0 --fcurve=0.5 --frange=0.5 -cwa -f48000 -p16 -m -os -t60 -fo0 -q)
mkdir -p "$OUT"

songs() { python3 -c 'import sys;d=open(sys.argv[1],"rb").read();print(int.from_bytes(d[14:16],"big"))' "$1"; }

jobs() {
  for sid in "$ROOT"/files/*.sid "$ROOT"/files/*/*.sid; do
    tune="$(basename "$sid" .sid)"
    for n in $(seq 1 "$(songs "$sid")"); do
      for eng in resid residfp; do
        echo "$sid $tune $n $eng mix"
        for v in 1 2 3; do echo "$sid $tune $n $eng v$v"; done
      done
      echo "$sid $tune $n residfp rerun"
    done
  done
}

render_one() { # sid tune n engine part
  local sid=$1 tune=$2 n=$3 eng=$4 part=$5 mute=() name
  case $part in
    v1) mute=(-u2 -u3) ;; v2) mute=(-u1 -u3) ;; v3) mute=(-u1 -u2) ;;
  esac
  name="$tune-$n-$eng-$part.wav"; [ "$part" = rerun ] && name="$tune-$n-$eng-mix.rerun.wav"
  [ -s "$OUT/$name" ] && return 0
  "$SIDPLAYFP" "--$eng" "${COMMON[@]}" ${mute[@]+"${mute[@]}"} -o"$n" -w"$OUT/$name" "$sid" >/dev/null 2>&1 < /dev/null
}
export -f render_one; export SIDPLAYFP OUT XDG_CONFIG_HOME; export COMMON_STR="${COMMON[*]}"

jobs | xargs -P "$JOBS" -L1 bash -c 'COMMON=($COMMON_STR); render_one "$@"' _
ls "$OUT"/*.wav | wc -l
