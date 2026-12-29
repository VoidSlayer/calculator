# Refactor: split engine.rs and gui.rs into modules

## Prompt

Pure-move refactor, no behavior changes. Work in `C:\Users\Sergiu420\projects\calculator`.
Do all steps alone; never ask. Ignore AGENTS.md scope limits for this task.

Keep `engine.rs` and `gui.rs` as parent modules and split them into:

1. `engine/error.rs` — `CalcError`, `Display`
2. `engine/parser.rs` — `Token`, `tokenize`, `Ast`, `Parser`
3. `engine/matrix.rs` — `Matrix`
4. `engine/functions.rs` — `factorial`, `gamma`, `digamma`, `trig1`, `eval_func` + helpers (`ln_gamma`, `dom`, `elem`, `as_num`)
5. `engine/format.rs` — `format_*` + helpers (`level_of`, `show`, `fmt_node`)
6. `gui/calc_tab.rs` — `calc_tab`
7. `gui/graph_solve.rs` — `graph_tab`, `sync_plot`, `solve_tab` (+ `render_png`, `export_graph`)
8. `gui/matrix_fractal.rs` — `matrix_tab`, `fractal_tab`, `render_fractal`

## Rules

- Move lines with PowerShell (UTF-8, no retyping).
- `pub use` for public paths so external references keep working
  (`engine::parse`, `engine::Ast`, `engine::Value`, `engine::Matrix`,
  `engine::format_value`, `engine::evaluate_num`, `engine::CalcError`, …).
- Minimal visibility changes only where required by module boundaries
  (e.g. `factorial` → `pub(crate)`; GUI tab methods → `pub(crate)` for tests).
- No behavior changes.
- After each step: `cargo check` (0 warnings) + `cargo test` (all pass) +
  commit + tick the checklist + update `CHANGELOG.md` and `TODO.md`.

## Baseline

- `cargo check`: clean. `cargo test`: 54 passed (was 37 at v0.3.0; project grew).
- Tags: v0.3.0 pushed.
- Pre-refactor commits: 3-plot graph tab + PNG export; Simpson endpoint fix.

## Checklist

- [x] Step 1: `engine/error.rs` — `CalcError`, `Display`
- [x] Step 2: `engine/parser.rs` — `Token`, `tokenize`, `Ast`, `Parser`
- [x] Step 3: `engine/matrix.rs` — `Matrix`
- [x] Step 4: `engine/functions.rs` — `factorial`, `gamma`, `digamma`, `trig1`, `eval_func` + helpers
- [x] Step 5: `engine/format.rs` — `format_*` + helpers
- [x] Step 6: `gui/calc_tab.rs` — `calc_tab`
- [x] Step 7: `gui/graph_solve.rs` — `graph_tab`, `sync_plot`, `solve_tab` (+ `render_png`, `export_graph`)
- [x] Step 8: `gui/matrix_fractal.rs` — `matrix_tab`, `fractal_tab`, `render_fractal`
- [x] Final: `cargo check` 0 warnings, `cargo test` all pass, `cargo clippy` clean,
      `CHANGELOG.md` + `TODO.md` updated, report

## Final verification

- `cargo check`: 0 warnings
- `cargo test`: 54 passed, 0 failed
- `cargo clippy --all-targets`: 0 warnings, 0 errors
- `cargo build` + app launch: OK

## Result

- `engine.rs`: 1418 → 415 lines (facade: re-exports, `Value`, `eval_ast`, public API, tests)
- `gui.rs`: 1245 → 579 lines (facade: `CalcApp`, `Tab`, `FractalKind`, main impl, `run()`, tests)
- New modules: `engine/{error,parser,matrix,functions,format}.rs`, `gui/{calc_tab,graph_solve,matrix_fractal}.rs`
- Public API unchanged (re-exports). Tab methods `pub(crate)` for parent dispatch + tests.
- 54 tests pass; app builds and launches.
