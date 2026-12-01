# Runtime targets, parallelism, and foreign effects

Sources: [pinned tooling guide](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/guide/GUIDE.md#tooling), [effects ABI](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/guide/EFFECTS.md), [shader/performance guide](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/guide/SHADERS.md).

## 1. Choose and exercise the lane

```bash
bend main.bend --check-only  # check imports/definitions; do not run main
bend main.bend               # check, then run main
bend main.bend -o app        # native executable
./app
bend main.bend -o app.c      # emit C
bend main.bend -o app.js     # emit runnable JavaScript
bun app.js
bend math.bend -o math.mjs   # ES module for JS callers; exports non-IO defs
```

A value-returning `main` is normalized by the checker and printed; use that for small examples, not performance work. An IO-returning `main` runs compiled. Native output needs clang 14+ (19+ with `!`); emitted JS may require Bun, especially effects using `bun:ffi`. Do not assume Node can execute every JS program. A file without `main` only checks.

Build output must not overwrite sources or imported foreign files; for example, use `app.c`, not an effect's `clock.c`. For Linux native windows install X11 headers (`libx11-dev` on Debian-family systems); for audio install ALSA headers (`libasound2-dev`). Use distribution equivalents elsewhere. JavaScript has no graphics/audio lane in this release.

For a web page importing `.bend` modules, use `bend page.html -o dist` and verify the resulting page in the actual browser. A successful bundle is not visual or interactive proof.

## 2. Parallelize balanced pure work

```python
import Base

def pow2(+n: Nat) -> U32:
  match n:
    case 0n:
      1
    case 1n+p:
      a b = pow2(p) pow2(p)
      (a + b : U32)

def main() -> IO(Unit):
  IO.print(U32.show(pow2(16n)))
```

Read `bend guide shaders` before designing a parallel app. `a b = f(x) g(y)` forks independent calls; the programmer must keep their durations balanced. The current scheduler assigns a task once, without work stealing. Divergent/unbalanced recursion can lose to CPU execution, and shared `+` data adds reference-count/atomic overhead. Minimize avoidable copying; measure rather than assuming a GPU win.

- `pow2(16n)` uses CPU parallel calls in a native executable; `pow2!(16n)` requests GPU execution for that call and its parallel descendants. JavaScript runs sequentially regardless of notation.
- An actual native GPU build also emits `app.gpu`; ship it beside `app`. Linux needs CUDA 12/13 found through `CUDA_HOME`, `CUDA_PATH`, `/usr/local/cuda`, or `/opt/cuda`; macOS uses Metal. Without the Linux CUDA toolkit, the compiler reports that `!` runs on CPU and does not build the GPU lane. Without a usable GPU at runtime, `!` can also run on CPU. Neither fallback is GPU validation.
- Runtime options follow `+RTS`: `./app +RTS --threads 8`, `./app +RTS --gpu 4GB`, or `./app +RTS --gpu off`. Use `-RTS` before subsequent application arguments. `IO.args` excludes these runtime options and includes argv[0].
- Benchmark the same input/output and release pin on one/multiple CPU threads and the requested GPU. Record hardware, heap limits, compilation separately from runtime, and whether actual GPU execution occurred.

## 3. Sequence effects and concurrent computations

`do IO<T>:` sequences effects. `IO.fork(T, action)` starts a computation and returns its channel; `IO.join(T, channel)` waits for its result. One event loop interleaves computations: pure segments can use parallel CPU/GPU work; waiting on sockets, channels, or timers lets others progress.

`IO.within(T, ms, action)` returns None on a deadline; the losing action is **not cancelled**. Explicitly design resource lifetime and timeout behavior. The program finishes after every computation completes; all remaining computations waiting is a deadlock, not success.

`Process.run(program, args, input, max_output, timeout_ms)` invokes an executable directly, not a shell. Review command/arguments as executable authority, require positive limits, and inspect the returned child status (a nonzero child exit can still be `Done`). It inherits cwd/environment and is not sandboxed. Timeouts do not kill descendants; inherited pipes can delay completion up to the timeout. The native Linux path needs glibc 2.34+; the JS lane blocks during this call.

Bind network listeners to an IPv4 literal deliberately: `127.0.0.1` is local; `0.0.0.0` exposes all interfaces. Keep authorization, filesystem boundaries, external effects, and resource limits outside claims established only by pure laws.

## 4. Integrate with JavaScript or write effects

For pure JS interop, emit `.mjs` and import its default module object, then call a non-IO def (for example `Math.add(40, 2)`). Nat crosses as a number; constructor objects use `{$: "Name", field: value}`. Arrays cross **without a copy** and may be updated in place; clone on the JS side when the caller must keep its original.

For custom effects:

1. Read `bend guide effects`, then the installed `bend2/effs/` implementations under the exact version. That guide is explicitly AI-written pending human revision; validate against the installed compiler and both requested lanes.
2. Declare an `IO(R)` def with quoted `.c` and `.js` imports. The host implementation registers with `io_eff(CID(Effect.name), host_function)`; naming a function alone is insufficient.
3. C is spliced after the runtime; use the current `Term`, `Env`, `IoWork`, constructor IDs, and result helpers. Free allocated buffers on every path. An effect taking an affine handle normally returns the same still-open handle beside the result; only its close operation consumes and closes it. Channels have their own reference-counted semantics; copy their installed pattern rather than treating them as file descriptors.
4. Blocking work must leave the event loop: use `io_work` for helper-thread work or `io_wait_on` for readiness/deadline parking. The helper callback has no `Env`; manipulate runtime terms on the event-loop side. The JS readiness counterpart uses `io_park_on`.
5. Test native and JS success, failure, resource lifetime, and repeated use. Rebuild after every compiler update: the internal C/JS runtime ABI has no compatibility promise. Foreign code is outside the proof fragment.

For a custom-foreign entry, `--check-only` exits 1 with a dependency report (`SOME PROOFS FAIL`) after ordinary checking: its foreign definitions cannot earn the pure proof verdict. Keep that boundary explicit, check the exact diagnostic, and validate the native/JS behavior separately. A type error, open law, or other diagnostic is still unresolved; do not blanket-ignore the exit status.

## 5. Publish only by explicit request

Hash imports (`import 0x<hash>/main.bend as P`) fetch content-verified packages; name/version imports resolve hub packages. Local checking can therefore involve downloads. Review those dependencies before execution.

`bend entry.bend --publish` uploads the entry and its imports. Named publication (`--publish name@version`) needs `bend login`; `bend link` names an existing hash. Before any requested publication, confirm exact files/dependencies, credentials handling, license, visibility, and version with the user. Publication is public and permanent, under [BendHub terms](https://bend-lang.com/bendai/terms#s18). The selected `LICENSE` files travel with the package; absent one, the guide says MIT-0 applies. Adding a license changes the package hash and requires a new version. Never publish as a smoke test.
