# calculator

A small math toolbox written in Rust: a scientific calculator with graphing, matrices, calculus and fractals. Use it as a desktop app, a terminal REPL or a one-shot command.

> AI-assisted project, still a work in progress. See [Known issues](#known-issues).

## Quick start

You need a Rust toolchain recent enough for eframe 0.38.

```sh
git clone https://github.com/VoidSlayer/calculator
cd calculator
cargo run --release
```

The binary is written to `target/release/` (`calculator.exe` on Windows).

## Usage

```sh
calculator                # desktop app
calculator --repl         # interactive terminal
calculator "2 + 3 * 4"    # evaluate once
calculator --help         # help
```

In the REPL:

```text
x = 5        set a variable
x * 2        use it
ans + 1      reuse the last result
deg / rad    switch angle mode
help         list commands
quit         exit
```

## Desktop app

| Tab | What it does |
| --- | --- |
| Calc | Live results, keypad, history and variables |
| Graph | Plot f(x), drag to pan, scroll to zoom |
| Solve | Roots, numeric integrals, limits and derivatives |
| Matrix | Arithmetic, determinant, inverse, rank and solving |
| Fractal | Mandelbrot, Julia sets and f(x, y) heatmaps |

Themes: Dark, Vaporwave, AMOLED and Light.

## Expressions

**Operators:** `+ - * / % ^ !` and parentheses.

**Constants:** `pi`, `e`

| Group | Functions |
| --- | --- |
| Trigonometry | `sin cos tan sec csc cot asin acos atan` |
| Hyperbolic | `sinh cosh tanh asinh acosh atanh` |
| Powers and logs | `sqrt cbrt nthroot pow exp ln log` |
| Rounding | `abs floor ceil round sign` |
| Numbers | `min max hypot gcd lcm` |
| Combinatorics | `fact comb perm gamma digamma` |
| Matrices | `det inv transpose rank solve` |

`log` is base 10. Matrices are written row by row:

```text
[[1, 2], [3, 4]] * [[5], [6]]
[[2, 0], [0, 3]] \ [4, 9]        solve A x = b
```

## Development

```sh
cargo check
cargo test
```

| File | Contents |
| --- | --- |
| `src/engine.rs` | Parser, evaluator and matrices |
| `src/calc.rs`, `src/diff.rs` | Numeric calculus and derivatives |
| `src/gui.rs`, `src/plot.rs`, `src/theme.rs` | Desktop app |
| `src/field.rs` | Fractals and heatmaps |
| `src/repl.rs`, `src/main.rs` | Terminal and command line |

## Known issues

- Inverse trig functions are wrong in DEG mode.
- Many derivatives are wrong, and limits are unreliable.
- Some inputs crash the app, such as `pow(2)` or `rank([[0,1]])`.
- Integrals of functions with singularities can return misleading numbers.
- Very small numbers display as `0`.
- The selected tab's label is invisible.
