# Installation and version selection

Baseline: [Bend v2.0.40](https://github.com/bendlang/bend/releases/tag/v2.0.40), commit `624dd9f4607cd29b0871a9b96d413bfb11e92f52`. Refresh the [official site](https://bend-lang.com/), [installer](https://bend-lang.com/install.sh), and release notes before selecting a newer version. Keep a project's existing pin unless migration is requested.

## 1. Select the host

- Official archives: Linux/glibc and macOS, each arm64 or x64. Windows uses WSL; run the installation and builds inside it. The installer rejects native Windows shells, unsupported CPUs, and Termux/bionic.
- Installer tools: POSIX shell, HTTPS-capable curl, tar, and `sha256sum` or `shasum`. No sudo is required for the default user-local installation.
- CPU native compiler: clang 14+; for GPU use LLVM clang 19+ or Apple clang 17+ (LLVM 19). Confirm the actual clang version separately from GCC's `cc --version`.
- Linux GPU: CUDA 12/13; macOS GPU: Metal. Headers for X11/ALSA are needed only for Linux graphics/audio branches; see the runtime reference.

Bend tries the executable named by `CC`, then `clang` and versioned clang commands, accepting a sufficiently new clang. `CC` names one executable, not a command with flags. If an SDK-distributed clang lacks ordinary C headers, select a complete installation with `CC=/path/to/clang bend main.bend -o app`; repair its headers/sysroot rather than bypassing compilation. This selection does not change the global toolchain.

## 2. Install deliberately

The official quickstart is `curl -fsSL https://bend-lang.com/install.sh | sh`. Prefer saving and inspecting the script first:

```bash
installer=$(mktemp)
curl --proto '=https' --tlsv1.2 -fsSL https://bend-lang.com/install.sh -o "$installer"
# Read the saved file before the next block.
```

After reviewing its target/version/download/checksum/deletion behavior:

```bash
BEND_HOME="${BEND_HOME:-$HOME/.bend}" sh "$installer"
rm "$installer"
export PATH="${BEND_HOME:-$HOME/.bend}/bin:$PATH"
bend version
bend --help
bend guide
```

Use a fresh task-owned `BEND_HOME` for a disposable installation. The script replaces Bend-owned `bin/bend`, `bend2/`, `guide/` and old launcher state under that directory; point it only at a dedicated Bend installation. It prints a PATH instruction but does not edit shell startup files. Persist PATH using the user's shell conventions only when requested. Fish uses `fish_add_path` instead of POSIX `export`.

The script's embedded hashes verify the downloaded GitHub archive. This is integrity relative to that trusted installer/release, not an independent publisher signature. A failed hash is a stop, not permission to skip verification.

## 3. Pin without changing the user installation

For the tested Linux x64 baseline:

```bash
curl --proto '=https' --tlsv1.2 -fL \
  https://github.com/bendlang/bend/releases/download/v2.0.40/bend-2.0.40-linux-x64.tar.gz \
  -o bend-2.0.40-linux-x64.tar.gz
printf '%s  %s\n' \
  c9ff8d67bd903fb6ad9a26b43d8a62c01021de82a44d55ce4a3dcd4732113d6b \
  bend-2.0.40-linux-x64.tar.gz | sha256sum -c -
# Extract only after checksum success, in a fresh directory.
tar -xzf bend-2.0.40-linux-x64.tar.gz
./bend/bin/bend version
```

For other hosts, obtain the exact artifact name and SHA-256 from the selected official release. On macOS use `shasum -a 256` if needed. Keep the entire extracted `bend/` directory: the executable needs sibling `bend2/base.bend`, effect files, and `guide/`. Moving only `bin/bend` breaks resource lookup.

The release notes also list Homebrew (`brew install bendlang/bend/bend`) and Nix (`nix profile install github:bendlang/bend`) as alternative managers. Follow that manager's pin/update semantics; do not overlay the shell installer onto a managed installation.

## 4. Enable the BendTT verdict

The 2.0.40 binary bundles `bend2/bendtt.lean`, **not** a ready-built kernel. Its first `--verdict` needs Lean **4.34.0** and `leanc`, even if a newer Lean is installed. With an existing elan installation:

```bash
elan toolchain install leanprover/lean4:v4.34.0
bend PROOF.bend --verdict
```

For fresh elan or a standalone Lean distribution, follow the [official manual installation](https://lean-lang.org/install/manual/). Keep a standalone distribution complete and put its `bin` on the process PATH; verify `lean --version` and `leanc --help`. Do not change another Lean project's default/pin to fix Bend. The bundled build first looks in `~/.elan/toolchains/leanprover--lean4---v4.34.0/bin`, then PATH; it does not use a custom `ELAN_HOME` directly. Select a matching toolchain installed elsewhere through PATH explicitly.

The first verdict builds with `lean -c` and `leanc -O3`, then caches the executable under `~/.bend/bendtt/<source-and-version-hash>/bendtt`. That cache is under HOME, not `BEND_HOME`. Alternatively set `BENDTT` to an explicitly trusted kernel built from the matching bundled source. This override executes the supplied program and bypasses automatic build/version selection; an arbitrary script printing success is not a trusted checker.

Lean missing, wrong version, build failure, or timeout is an infrastructure failure, **not** an accepted or rejected theorem. Preserve the exact error; `--check-only` can still provide the weaker Bend checker result, labeled as such. `--verdict` stands alone; combining it with `--check-only` is rejected.

## 5. Verify and update

1. Run `bend version` (`--version` is rejected in 2.0.40), `bend --help`, `bend guide`, and `bend base --types` from the intended environment.
2. Check the fixture proof, then run/build its IO entry using the selected absolute executable path when multiple installations coexist.
3. Bend does not automatically upgrade itself. The installed command normally checks once daily for updates, sending its version, OS, and CPU type to bend-lang.com; set `BEND_NO_TELEMETRY=1` to disable that request. This does not disable explicit package imports/downloads/publication.
4. Upgrade only deliberately: `bend update` invokes the installer, or rerun the reviewed installer. Rebuild custom effects after upgrades; there is no stable foreign ABI.

Sources: [pinned README](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/README.md), [pinned release installer template](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/release/install.sh.in), [pinned language guide](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/guide/GUIDE.md), [CLI compiler selection](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/bend2/main.ts), and [kernel build/version selection](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/bend2/safe.ts).
