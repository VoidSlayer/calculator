# calculator

A small, portable calculator in pure Rust. One binary, no runtime dependencies.

## Build

```sh
cargo build --release
```

Binary: `target/release/calculator.exe`

## Usage

```sh
calculator              # GUI
calculator --repl       # terminal REPL
calculator "2 + 3 * 4"  # one-shot evaluation
calculator --help       # usage
```

## Engine

- Operators: `+ - * / % ^` (`^` is right-associative), parentheses
- Functions: `sqrt sin cos tan asin acos atan log ln exp abs floor ceil round sign pow min max`
- Constants: `pi`, `e`
- Variables: `x = expr`, plus `ans` for the last result
- Trig mode: DEG / RAD (toggle in GUI, `deg`/`rad` in REPL)
