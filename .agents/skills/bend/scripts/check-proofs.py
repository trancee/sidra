#!/usr/bin/env python3
"""Run Bend 2's standalone BendTT verdict without executing main (POSIX hosts)."""

import argparse
import math
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys


def positive_seconds(value):
    seconds = float(value)
    if not math.isfinite(seconds) or seconds <= 0:
        raise argparse.ArgumentTypeError("timeout must be a finite positive number")
    return seconds


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("entry", type=Path, help="proof entry file, usually PROOF.bend")
    parser.add_argument("--bend", default="bend", help="trusted Bend executable or PATH name")
    parser.add_argument("--timeout", type=positive_seconds, default=120.0,
                        help="deadline in seconds, including first kernel build (default: 120)")
    args = parser.parse_args()
    entry = args.entry.resolve()
    if not entry.is_file():
        parser.error(f"proof entry is not a file: {entry}")
    executable = shutil.which(args.bend)
    if executable is None:
        parser.error(f"Bend executable not found: {args.bend}; install Bend or pass --bend")
    executable = str(Path(executable).resolve())
    env = dict(os.environ, BEND_NO_TELEMETRY="1")
    try:
        with subprocess.Popen([executable, str(entry), "--verdict"], cwd=entry.parent,
                              env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                              start_new_session=True) as process:
            try:
                output, _ = process.communicate(timeout=args.timeout)
            except subprocess.TimeoutExpired:
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                output, _ = process.communicate()
                sys.stdout.write(output.decode("utf-8", errors="replace"))
                print(f"ERROR: Bend verdict exceeded {args.timeout:g}s; no proof verdict",
                      file=sys.stderr)
                return 124
    except OSError as error:
        print(f"ERROR: could not run Bend verdict: {error}", file=sys.stderr)
        return 1
    text = output.decode("utf-8", errors="replace")
    sys.stdout.write(text)
    plain = re.sub(r"\x1b\[[0-?]*[ -/]*[@-~]", "", text).strip()
    if process.returncode != 0:
        print(f"ERROR: Bend verdict exited {process.returncode}; proofs not accepted",
              file=sys.stderr)
        return 1
    if plain != "ALL PROOFS CHECK":
        print("ERROR: Bend returned no exact completed BendTT verdict; proofs not accepted",
              file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
