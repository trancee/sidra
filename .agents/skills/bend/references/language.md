# Programming, ownership, and diagnostics

Read `bend guide` and the required `bend base TypeName` under the actual compiler pin. This reference targets [2.0.40's guide](https://github.com/bendlang/bend/blob/624dd9f4607cd29b0871a9b96d413bfb11e92f52/guide/GUIDE.md), not Bend 1/HVM.

## 1. Define types and annotate operations

```python
import Base

type Shape is Data:
  Square{s: U32}
  Circle{r: U32}

def area(shape: Shape) -> U32:
  match shape:
    case Square{+s}:
      (s * s : U32)
    case Circle{+r}:
      (3 * r * r : U32)
```

- Definitions use `def f(x: T) -> R:`. Annotate types at ambiguous expressions with `{value : T}` and operators with `(a + b : T)`. Inference is deliberately sparse.
- Literals: `42` is `U32`, `42n` is `Nat`, `1.5` is `F32`; `Char` and `String` use single and double quotes. The numeric types are not interchangeable. Operators need spaces; `3n+e` is special Nat successor syntax with no spaces, extending to the expression's end.
- Use `(a < b : U32)` for a Bool comparison and `U32.is_eq(a, b)` for value equality. `{a == b : T}` is a proposition type, not a runtime Boolean expression.
- Branch on a Bool parameter with `match ... case True{} / False{}`. There is no ordinary `if`, imperative loop, type class, or trait syntax in this baseline.

## 2. Account for ownership

- Plain binders are affine: use at most once; unused values may be dropped. Mark a Data-kinded binder `+x` only where multiple live uses are required. `-x` is erased: it may appear in types/proofs but not runtime computation.
- `is Data` permits copying a datatype. `is Type` keeps it affine. `Type = Kind(&1)`, `Data = Kind(&2)`, and `&0` is erased. Generic quantities use `Kind(a)`; `a <&> b` selects the smaller quantity.
- `List<U32>` abbreviates `List<&1, U32>`; `+List<U32>` uses `&2`. Match fields from reusable values inherit reusable quantities; on an affine match, `Con{+h, t}` can explicitly allow copies of a Data field.
- Closures, arrays, and IO handles are Type values. Even a closure capturing only Data is callable once; partial application also creates a closure. Prefer a top-level def for reusable behavior.
- Compile-time templates use leading `~` parameters and `~` arguments. Each argument must be closed (top-level defs are allowed; caller locals are not), and a template may call only templates defined above it. Distinct arguments specialize code, trading closure overhead for code size.

## 3. Make recursion and matches legal

```python
import Base

def sum(xs: List<U32>, acc: U32) -> U32:
  match xs:
    case Nil{}:
      acc
    case Con{h, t}:
      sum(t, (acc + h : U32))
```

1. Put the structurally shrinking parameter first. Recursive arguments are read left-to-right: leave earlier ones unchanged until one decreases to a pattern-derived subterm; later ones may change.
2. Order definitions before live callers; ordinary mutual recursion is unavailable. Refactor mutually recursive code into one definition with an explicit state/tag argument. Use a Nat fuel argument for externally bounded repeated work.
3. Match only parameters or pattern-bound variables, in binder order. A let before matching a parameter and `match f(x):` are rejected. Pass a computed result to a helper and match the helper's parameter instead.
4. Use `@unsafe`/`def f?(...)` only for an explicitly requested unchecked runtime branch. It removes termination assurance and contaminates dependent proof results; it cannot complete a requested proof.

## 4. Thread arrays and effects

- `a = [0 : U32*8n]` creates eight slots; the count must be a power of two. `[0 : U32^3n]` specifies depth instead.
- `a[5] <- 42` followed by a statement rebinds the updated array. As the final expression it returns the array. `a[5]` returns `(array, element)`, retaining single ownership, not the element alone.
- Indexes wrap around. Explicitly validate external indexes or prove the intended bound; wrapping is not an out-of-bounds error check. The index sugar assumes `Array<U32>`; use Base's `Array.get`/`set`, `swap` for non-Data elements, and explicit `clone` when required.
- Effects use `IO(T)` and `do IO<T>:`. Annotate binds (`x : T <- effect`); use `return value` to lift a pure result. `IO.try(T, effect)` unwraps a fallible Result or exits; inspect Base for the exact Result quantity arguments.
- File/socket/window operations return the affine handle beside the result; consume that returned handle in the next operation and close it explicitly.

## 5. Organize modules and fix the first diagnostic

```python
import Base
import ./math.bend as Math

def main() -> Nat:
  Math.add(40n, 2n)
```

Aliases are local to the importing file; import dependencies explicitly where referenced. Dots within definition names are characters (`Nat.add`), not implicit module lookup. File basenames allow letters, digits, `_`, `-`, with no leading digit: `math.bend` works; `math.extra.bend` does not.

For each error: read the expected/observed types and local quantities; query Base; add the smallest explicit annotation or helper; recheck the affected import graph. Keep ownership, termination, and law failures visible rather than masking them with unsafe annotations or changing data kinds globally.
