# Calculator — Progress Log

> AI-made. Resume: read this file, then `cargo check 2>&1 | grep -c '^error'` and `cargo test`.
> Last updated: 2026-07-24 — GUI fixes: right-panel clipping, graph overflow, fractal rendering.

## Status
- `cargo check`: **clean** (0 errors, 0 warnings).
- `cargo test`: **9 passed / 0 failed** (6 engine + 3 field tests).
- **Pushed**: origin/master + tag `v0.1.0` (github.com/VoidSlayer/calculator).
- Release binary smoke-tested: one-shot mode, solve, matrices, det, trig, factorial.
- Dead `src/graph.rs` deleted (superseded by plot.rs).
- GUI relaunched after fixes (release binary); awaiting user verification of Graph/Fractal/Calc tabs.

## GUI fixes (user-reported, 2026-07-24)

1. **Right panel (history/variables) clipped at both edges** — long `ui.button` texts
   overflowed the fixed 230px panel. Fixed with `egui::Button::new(..).wrap()` (history entries
   and variable rows); variable input row now uses `desired_width` (name 60 / expr 80) so it
   fits the panel.
2. **Graph curve drawn outside the plot area** — `plot.rs` drew with an unclipped painter;
   now `ui.painter().with_clip_rect(rect)` so curve/grid/labels clip to the plot rect.
3. **Fractals "wack"** — `field::mandelbrot` never iterated z→z²+c: it passed the x-coordinate
   to `escape_color` instead of the escape iteration count (image was just a sine gradient).
   Rewrote with real iteration + smooth (band-free) coloring via `smooth_iter`;
   flipped y in mandelbrot/julia/heatmap so math y points up; added `field::parse_complex`
   ("-0.7 + 0.27i", "0.27i", "1.3", "i") — the old gui.rs parser failed on the default
   Julia c (split at 'i' left "-0.7+0.27" as the real part → c=0).
   Added field tests: parse_complex cases, Mandelbrot inside/outside, color-vs-escape-time.

## Done in this session

### egui/eframe 0.38 API fixes (gui.rs, plot.rs)
- `egui::SidePanel` → `egui::Panel`; `ctx.style()/set_style` → `style_of/set_style_of`.
- Theme persistence via `Storage::get_string/set_string` + `Theme::as_u8/from_u8` (no `ron` feature).
- ComboBox rewritten as builder: `ComboBox::from_label(..).selected_text(..).show_ui(ui, |ui| ..)`.
- `graph_tab` rewritten around the real Plot API: `plot.render(ui, &mut view, &pal)` handles
  interaction; `plot.fit_y(&mut view, x0, x1)`; `plot.vars`/`plot.deg` set directly (no `rebuild`).
- Fractal image: `ColorImage::from_rgba_unmultiplied([w,h], &rgba)` + `ctx.load_texture_cached(.., TextureOptions::LINEAR)` + `Image::from_texture(&h)`.
- `interact`/`allocate_rect` need `Sense`; `Id::unique` (not `Id::new`); scroll via `InputState::smooth_scroll_delta()`.
- `DragValue::clamp_range` → `.range(..)`; `Stroke::new(w, color)` for line shapes.
- plot.rs: imports via `eframe::egui`, f32/f64 casts, `segments()` returns owned `Vec<Vec<(f64,f64)>>`,
  cache keyed by expr+view, aspect-preserving fit, coordinate transforms, pan/zoom interaction.

### Engine fixes (engine.rs)
- Matrix literal `[[1,2],[3,4]]` parses to `Ast::Mat(Vec<Vec<Ast>>)` (rows as nested `[...]`);
  plain `[1,2]` parses as a vector.
- `matches!` on `&Box<Ast>` fixed (`&**l`); unused `n` → `_n`; dropped redundant parens.
- `pi` and `e` are built-in constants in `eval_ast` (tests use empty var maps).
- Degree mode: only `asin`/`acos`/`atan` convert results to degrees; `sin`/`cos`/`tan` don't.
- `rref_aug` rebuilt: contiguous `n x (c+k)` augmented matrix (was cloning `data` with the wrong
  stride → out-of-bounds in solve/inv/rank); stops column loop when `rank == n`.
- `gcd`/`lcm`: Euclidean loop condition `while m != 0` (was `while n != 0` → `n % 0` panic);
  result is `n` at loop exit.
- `ln_gamma` (Lanczos): constant `0.5*ln(π)` → `0.5*ln(2π)`; sum is `C[0] + Σ C[i]/(z+i)`,
  i = 1..8 (was off by one). `gamma(x)` exact for positive integers (Γ(n) = (n−1)!).
- `format_ast`/`fmt_node`: integer-valued numbers print without `.0`; `2*x` → `2x`;
  `x^2` prints without spaces.

## Remaining (features / polish, build is green)
1. REPL advanced commands: diff, int, lim, solve, matrix (basic REPL works: vars, deg/rad, ans).
2. Cargo.toml `description`; README polish; LICENSE file.
3. GUI smoke test (fractal + graph tabs) — one-shot + REPL verified in release build.

## egui/eframe 0.38.1 API (verified against source)
- `egui::Panel::{left,right,top,bottom}` — no SidePanel/TopBottomPanel.
- `ctx.style_of(Theme) -> Arc<Style>`; `ctx.set_style_of(Theme, style)`.
- `eframe::get_value/set_value` exist but need feature `ron`; plain `Storage::get_string/set_string` always available.
- `ColorImage::from_rgba_unmultiplied([usize;2], &[u8])`; `ctx.load_texture_cached(name, Id, img, TextureOptions::LINEAR)`; `Image::from_texture(&handle)`.
- `DragValue::new(&mut x).range(RangeInclusive)`; `.prefix(..)`.
- `Response::interact(Sense) -> Response`; `InnerResponse { inner, response }` (fields).
- `InputState::smooth_scroll_delta() -> Vec2` (no `scroll`/`raw_scroll`).
- `ComboBox` is a builder: `.show_ui(ui, |ui| {}) -> InnerResponse<Option<R>>` (no `Widget`, no `.opened`).
- `Ui::interact(rect, id, PointerButton)` exists.
- `Id::unique(&source)` replaces deprecated `Id::new`.

## Actual Plot/View API (plot.rs)
- `View { x_min, x_max, y_min, y_max }`.
- `Plot { expr, vars, deg, .. }` fields are pub — set directly (no `rebuild`).
- `plot.fit_y(&mut view, x0, x1)` — 3 args, returns `()`.
- `plot.render(ui, &mut view, &pal)` — draws directly to the UI, handles pan/zoom,
  returns whether the view changed.
- `plot.error: Option<String>`, `plot.clear_error()`.
