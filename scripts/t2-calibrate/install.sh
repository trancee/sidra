#!/usr/bin/env bash
# Installs the pinned T2 oracles: see `cargo xtask oracles` and verification/oracles.toml.
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo xtask oracles
.tools/sidplayfp-2.16.2/bin/sidplayfp --help 2>&1 | head -1
ls .tools/vice-3.10/bin/vsid
ls -d .cache/vice-testprogs-r*/ .cache/suites/nestest/
.tools/venv/bin/python -c 'import numpy, scipy; print("numpy", numpy.__version__, "scipy", scipy.__version__)'
