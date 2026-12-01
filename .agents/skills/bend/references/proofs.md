# Laws, proofs, and assurance

Authority: [pinned guide, laws and proofs](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/guide/GUIDE.md#laws-and-proofs), [release limitations](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/README.md#limitations), and [BendTT kernel/formalization](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/bend2/bendtt.lean).

## 1. Preserve the statement

1. Read the human-owned `LAWS.bend`, every referenced definition, and the intended informal property. Identify quantified inputs, hypotheses, result types, and the exact implementation to which the law refers.
2. Check non-vacuity and coverage: sorting needs preservation of elements as well as ordered output; an IO wrapper is not specified merely because an unrelated pure helper has a theorem.
3. Change implementation and proofs against the existing laws. Draft or revise laws only when authorized; expose changed meaning rather than quietly narrowing quantifiers, adding impossible hypotheses, shadowing definitions, or replacing a function with a stub.
4. Keep runtime effects out of the proof entry's dependency graph. This is a separate pure verification boundary, not a license to delete specifications.

## 2. Wire separate law and proof files

The bundled `math.bend` implements recursive addition; `LAWS.bend` imports it and declares the law:

```python
law add_zero:
  for x: Nat
  {Math.add(x, 0n) == x : Nat}
```

`PROOF.bend` imports `./LAWS.bend as Laws` and supplies `def Laws.add_zero(x)`. Import `Base` and `./math.bend as Math` there too: aliases do not propagate from the law file. Keep the full bundled fixture together when running it.

An open law need not be a parser/type error. The proof gate is the whole proof entry, not checking `LAWS.bend` in isolation. Bend refuses a `PROOF.bend` sitting beside `LAWS.bend` without importing that file. Do not rely on that filename check to establish all intended specifications are reachable: inspect the imports.

## 3. Build a term proof

- A proposition is a type; its proof is a definition of that type. There are no Lean tactics or automated proof search to invoke.
- `{a == b : T}` states equality. `{==}` proves it only when both sides compute to the same term; it cannot assert a false equation.
- Match the quantified variable for case analysis. Recursive calls on structurally smaller arguments provide induction hypotheses.
- `%e : P` rewrites using `e : {a == b : T}`. The annotated goal `P` uses `_` for the right side `b`; rewriting changes that occurrence to the left side `a`. Inspect the actual direction rather than guessing from a tactic-language analogy.
- `exs y: T` needs a witness with its proof, returned as a pair. A variable constrained with `where P(y)` is a pair carrying the value and evidence.
- Query `bend base Equal` for `sym`, `trans`, and `cong`. For a contradiction, construct `Empty` and close with an empty match; `{a != b : T}` is equality-to-Empty, not a Bool comparison.
- `?name` reveals the goal/context; `?TODO` leaves it open. Use holes while developing, then close every hole and branch before completion.

The fixture's successor branch applies its recursive hypothesis:

```python
%Laws.add_zero(p) : {1n+Math.add(p, 0n) == 1n+_ : Nat}
{==}
```

Here the post-rewrite goal matches the induction hypothesis's left side; the remaining equality reduces by computation.

## 4. Check the right boundary

```bash
bend PROOF.bend --check-only
bend PROOF.bend --verdict
bend PROOF.bend -o PROOF.bendtt
```

1. Require successful status and `ALL PROOFS CHECK` for the full selected entry. Open claims, false claims, holes, unsafe dependencies, and foreign dependencies must remain failures, not warnings hidden by the calling shell.
2. `--verdict` rechecks translated terms with the small BendTT kernel whose metatheory is formalized in Lean. In this mode every non-Base definition must be an accepted proof in the allowed fragment; ordinary effectful app code can be checked/run separately.
3. When statement identity is high assurance, inspect the emitted `.bendtt` translation against the original law and imports. The translation itself has no correctness proof; a second checker is not a proven parser/compiler pipeline.
4. The bundled `scripts/check-proofs.py` runs standalone `--verdict`, has a bounded timeout, propagates failed checks, and requires a completed proof summary. Both `--verdict` and `--check-only` avoid running `main`, but this release refuses combining them. The helper is an automation aid for trusted local compiler output, not an independent kernel, import-coverage auditor, or sandbox.
5. Keep expected-failure probes separate from delivered laws. In a disposable copy, leaving a law open or changing `Math.add` to violate right identity must make the gate fail; restore no user files to perform that check.

## 5. State assurance precisely

A checked law establishes the elaborated proposition about Bend's semantics and modeled inputs, relative to the selected definitions, checker/kernel path, Base, and toolchain. It does not show that the formal statement matches unstated intent or covers every bug.

`@unsafe`/`def f?` bypass termination checking; foreign effects are outside pure proof assurance. F32 is axiomatic in this release; the README explicitly excludes proving floating-point behavior. Backend/runtime behavior may differ from formal semantics (including F32 NaN behavior). Runtime IO, OS/network behavior, concurrency integration, memory limits, GPU execution, and compiler correctness require separate evidence.

Report a checker/kernel disagreement or failure as such. Retain the minimal reproducer and exact outputs; never substitute a weaker law, unsafe proof, output-text spoof, or unrelated successful entry.
