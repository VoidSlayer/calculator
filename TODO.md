# Calculator — Progress Log

> AI-made project. Working session notes: what is done, what is broken, and the
> exact next steps. Last updated after the big-feature push (engine rewrite,
> calculus, plotting, fractals, themes).

## Status

`cargo check` currently fails with **155 errors** (all categorized below, each
with a known fix). No runtime testing yet. Repo: local commits only, not pushed.

## Done (written, not yet compiling)

- **Engine rewrite** (`src/engine.rs`): AST parser/evaluator, matrices
  (`[[1,2],[3,4]]`, `det/inv/transpose/rank`, `A \ B` solve), factorial `!`,
  right-associative `^`, new functions (hyperbolic, `sec/csc/cot`, `gcd`,
  `lcm`, `comb`, `perm`, `gamma`, `digamma`, `nthroot`, `hypot`), pretty
  formatter with binding levels, `Value` enum (Num | Mat), `evaluate` /
  `evaluate_num` / `parse` / `format_*` public API, unit tests.
- **Symbolic differentiation** (`src/diff.rs`): `diff(a: &Ast, var) -> Ast`
  for all engine constructs (product/quotient/power rules, trig, exp,
  log, abs, gamma, factorial via digamma).
- **Numerical calculus** (`src/calc.rs`): Simpson `integrate`,
  `integrate_expr`, `limit_expr`, `find_root`/`find_roots` (scan + bisection),
  `solve_expr` (exact quadratic/linear + numerical fallback).
- **1D plotting** (`src/plot.rs`): `View {x_min,x_max,y_min,y_max}`, `Plot`
  with cached sampling, segment splitting at discontinuities, auto-fit y,
  built-in pan (drag) + zoom (scroll) interaction, grid/axes/labels,
  theme palette support.
- **2D fields** (`src/field.rs`): `Field` RGBA buffer, `mandelbrot`, `julia`,
  `heatmap` (arbitrary f(x,y) expression).
- **Themes** (`src/theme.rs`): Dark, Vaporwave/Synthwave, AMOLED, Light —
  full `Palette` (bg/panel/text/accent/gold/plot colors), `Theme::apply`.
- **GUI rewrite** (`src/gui.rs`): tabs Calc / Graph / Solve / Matrix /
  Fractal, theme picker (persisted via `eframe::get_value`/`set_value`),
  DEG/RAD, history, variables, smart backspace, all new tabs wired.
- **Modules registered** in `src/lib.rs`: calc, diff, engine, field, gui,
  plot, repl, theme.

## Broken — exact fixes for the 155 errors

### src/diff.rs (165 → bulk of them)
`Ast::Bin` takes `Box<Ast>`; diff.rs passes bare `Ast`. Fix: wrap all
`Ast::Bin(op, l, r)` constructions in diff.rs with `Box::new(...)` on both
operand positions. ~40 sites. (Helper idea: `fn b(op: char, l: Ast, r: Ast) -> Ast`.)

### src/engine.rs (83)
1. `Ast::Mat` is `Mat(Vec<Vec<Ast>>)` but parser builds `Vec<Ast>` — the
   matrix literal parser must produce rows: `Vec<Vec<Ast>>`.
2. `fmt_node`/`show` matches on `&Box<Ast>` where `Ast` expected — use
   `matches!(&**l, ...)` / `&**r` deref (lines ~986-988).
3. Unused `let n = self.rows;` in `Matrix::pow` (warning, line 489) — use it
   or rename `_n`.

### src/plot.rs (19)
1. `use egui::...` → `use eframe::egui::{...}` (crate not a direct dep).
2. `segments()` E0506: returning `&self.cache` while also assigning
   `self.cache`. Fix: return **owned** `Vec<Vec<(f64,f64)>>` (clone from
   cache), drop the reference return type.
3. `x_at`/`y_at` f32/f64 mix: `(px - rect.left()) / rect.width()` is f32 —
   cast: `((px - rect.left()) / rect.width()) as f64 * (self.x_max - self.x_min) + self.x_min`.
4. `fit_y`: `let mut maxy: f64 = 1.0;` (ambiguous float).
5. `render()` uses `egui::Ui` — fix via the import above.
6. Unused vars `key`, `px` — prefix `_`.

### src/gui.rs (45) — egui 0.38.1 API fixes
1. **Style**: no `ctx.style()` / `ctx.set_style()` in 0.38. Use
   `ctx.style_of(egui::Visuals::light()/dark())` and
   `ctx.set_style_of(theme, style)` — **verify** the `Theme` arg type
   (`egui::Theme::Light/Dark`) before use. Simpler: keep our own Style
   clone via `ctx.style_of(...)` then `ctx.set_style_of(...)`.
2. **ComboBox**: `ComboBox` is not a `Widget` — cannot `ui.add_sized(ComboBox)`.
   Use `egui::ComboBox::from_label("").selected_text(...).show_ui(ui, |ui| {...})`
   or `show`. Check `resp.opened()` (method, not field).
3. **Images**: no `ColorImage::from_rgba_u8`, no `Image::from_color_image`.
   Use: `ctx.load_texture_cached(name, id, ColorImage::from_rgba_unmultiplied([w,h], &rgba), egui::TextureOptions::LINEAR)`
   then `ui.add(egui::Image::from_texture(&handle))`.
4. **DragValue**: `clamp_range` doesn't exist → `DragValue::new(&mut x).range(-1e6..=1e6)`.
5. **Response**: `resp.interact()` needs a `Sense` arg; `resp.opened` is a
   method `resp.opened()`.
6. **View fields**: use `x_min/x_max/y_min/y_max` (no center/half fields).
   Pan/zoom is already handled inside `Plot::render` — GUI just needs to
   call `self.plot.render(ui, &mut self.view, &pal)` and
   `self.plot.fit_y(&mut self.view, x0, x1)` (3 args, returns `()`) when
   auto_fit.
7. `ui.available_size().map(...)` — Vec2 has no `.map`; do
   `let (w, h) = (ui.available_size().x as usize, ui.available_size().y as usize);`
8. `solve_expr` returns `Vec<f64>` (not Result) — adjust match arms.
9. `parse_complex`: `s.split_at(idx)` gives `&str` but else-branch had
   `String` — make both `&str` (use `s` directly, not `s.to_string()`).
10. `raw_scroll` → `ui.ctx().input(|i| i.scroll())` (check exact name in
    `InputState`; `raw_scroll` not found).
11. Unused `f` in fractal match arm — rename `_f`.

### src/repl.rs (4)
`evaluate` now returns `Value`, not `f64`. Use `evaluate_num` for REPL
display, or match on `Value` and use `format_value`. `calc.assign` takes
`f64` — use `v.as_num()`.

### src/lib.rs (2)
Likely `Calc::eval` returning `Value` vs old `f64` expectations — align
signatures (keep `eval_num` for f64 path).

### src/calc.rs (2)
Check the two errors in the log (likely `Ast` Box issues in quadratic
helper or `format_ast` import).

### src/field.rs (1)
Single error — check log (likely `escape_color` type or `Field` field
mutability).

### src/theme.rs (6)
`eframe::serde` not found — eframe 0.38 does not re-export serde. Options:
(a) store theme as a plain `u8`/`String` via `set_value` (needs serde on
the type — u8/String are fine), or (b) add `serde` dep. Prefer (a):
persist `theme as u8` or `theme.name().to_string()`. Also `use egui` →
`use eframe::egui`.

## egui/eframe 0.38.1 API cheat sheet (verified against source)

- `eframe::get_value(storage, key)` / `eframe::set_value(storage, key, &val)`
  — serde-based persistence; `App::save(&mut self, storage)`.
- Style: `ctx.style_of(theme) -> Arc<Style>`,
  `ctx.set_style_of(theme, impl Into<Arc<Style>>)`.
- `ColorImage::from_rgba_unmultiplied([usize;2], &[u8])` (epaint).
- `ColorImage: Into<ImageData>`; `ctx.load_texture(name, image, options) -> TextureHandle`;
  `ctx.load_texture_cached(name, id: Id, image, options)` — safe per-frame;
  `Image::from_texture(impl Into<SizedTexture>)`; `SizedTexture::from_handle(&handle)`.
- `DragValue::new(&mut x).range(RangeInclusive)` (not `clamp_range`).
- `Response::opened() -> bool` (method). `Response::interact(sense)` takes arg.
- `InputState`: `scroll()` (not `raw_scroll()`).
- `Ui::interact(rect, id, PointerButton)` exists (used by plot.rs).
- `ComboBox` is a widget-builder, not a `Widget` — use `.show_ui(ui, f)` /
  `.show(ui, f)` and check returned `Response::opened()`.
- `TextBuffer::insert_at_cursor` exists.

## Next steps (in order)

1. Fix `src/diff.rs` Box wrapping (bulk of errors).
2. Fix `src/engine.rs` matrix rows + fmt deref + unused var.
3. Fix `src/plot.rs` (import, owned segments, f32 casts, maxy type).
4. Fix `src/theme.rs` (serde via u8/String, egui import).
5. Fix `src/repl.rs` + `src/lib.rs` (Value vs f64).
6. Fix `src/calc.rs` + `src/field.rs` (2 + 1 errors, see log).
7. Fix `src/gui.rs` per list above (45 errors).
8. `cargo check` clean → `cargo test`.
9. Add REPL commands: `diff`, `int`, `lim`, `solve`, matrix support.
10. Update README.md, LICENSE (MIT), Cargo.toml description; AI-made credit.
11. `cargo build --release`, run `target/release/calculator.exe`.
12. Ask user before pushing to GitHub.

## Conventions

- Small changes, verify with `cargo check` after each file.
- Local commits OK; push only after user confirmation.
- Keep one executable, minimal deps (currently only `eframe`).
