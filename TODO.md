# Calculator — Progress Log

> AI-made. Resume: read this file, then `cargo check 2>&1 | grep -c '^error'` and `cargo test`.
> Last updated: 2026-07-24 — GUI improvement step 1 (basics) done; steps 2–5 pending.

## Status
- `cargo check`: **clean** (0 errors, 0 warnings).
- `cargo test`: **32 passed / 0 failed** (engine, diff, calc, field, theme tests).
- Pushed: `origin/master` + tags `v0.1.0`, `v0.2.0` (v0.2.0 = 7 bug fixes + theme/graph + GUI step 1).

## GUI improvement plan (user request, 2026-07-24)
1. **Basics — DONE**: checkbox ticks visible; graph opens x −10..10; drag pans with
   auto-fit turning off on drag; Enter on bad expression keeps the text.
2. Layout: centre Calc tab, keypad equal columns filling width, grouped function
   buttons (trig/logs/rounding/other), large input + result right below. — next
3. Intuitive: tooltips with examples on function buttons; insert at cursor; Esc
   clears; Up/Down history recall; click history restores expression.
4. Useful: copy-result button; plot up to 3 functions in different colours; mouse
   x/y readout on graph; mouse zoom + drag on fractals.
5. Polish: consistent spacing/headings, friendly errors, small-window usability.

### Step 1 details
- Checkbox ticks: fixed in theme.rs (fg_stroke width 0.0 → 1.0; egui draws checkmarks
  with `widget_visuals.fg_stroke`).
- Graph opens at x −10..10: fixed in plot.rs (`View::aspect` no longer forces equal
  scaling; initial `View::new(10.0, 10.0)`, `auto_fit: true`).
- Drag up/down: `Plot.panned` flag set in `render` on drag; `graph_tab` turns off
  `auto_fit` when panned so vertical panning sticks (fit_y no longer overwrites y).
- Enter on bad expression: `equals()` no longer replaces the text with `"error: .."`;
  the live preview below the input already shows the error in red.
- **Pushed**: origin/master + tag `v0.1.0` (github.com/VoidSlayer/calculator).
- The 7-bug fix changes are **not yet committed/pushed** (local working tree).
- Release binary smoke-tested: one-shot mode, solve, matrices, det, trig, factorial.
- Dead `src/graph.rs` deleted (superseded by plot.rs).
- GUI relaunched after fixes (release binary); awaiting user verification of Graph/Fractal/Calc tabs.

## 7-bug fix (2026-07-24)

1. **`engine.rs` `trig1` (DEG mode)** — inverse trig inputs are ratios, not angles: only
   forward trig (`sin cos tan sec csc cot`) converts input to radians; only inverse
   (`asin acos atan`) converts the result to degrees. `asin(0.5)` in DEG → `30`.
   Test: `trig1_tests::deg_inverse_trig_not_double_converted`.
2. **`diff.rs` derivatives** — power rule: constant exponent → `v*u^(v-1)*u'`, variable
   exponent → `u^v*(v*u'/u + v'*ln(u))`; chain rule now applied exactly once (ln, log,
   sqrt, cbrt, abs bodies return `f'(a0)`); `x!` → `gamma(x+1)*digamma(x+1)`; fixed
   `cot` → `-csc^2`, `csc` → `-csc*cot`, `acosh` → `1/sqrt(x^2-1)`. Tests compare against
   central-difference numeric derivatives at several points (incl. `ln(2*x)`, `x^x`, `x!`).
3. **`calc.rs` `limit_expr`** — samples a±10^-(k+2) for k=0..29 per side, requires
   consecutive samples to converge (1e-9 relative); `|f| > 1e15` → divergence with sign;
   one-sided domains still work; differing one-sided limits → Domain error.
   `lim x^2 at 0` → `0`.
4. **`engine.rs` `eval_func` arity** — argument count checked up front (2-arg list:
   `pow min max hypot gcd lcm comb perm nthroot solve`, else 1); wrong count →
   `CalcError::Arity` instead of panic. Parser now accepts empty arg lists `f()` so they
   reach the arity check. `pow(2)` → `pow() takes 2 argument(s), got 1`.
5. **`engine.rs` `rref_aug`** — pivots only over coefficient columns (`0..c`, not `0..w`)
   and the extra row swap (`row rank ↔ row col`) that read past the buffer is removed.
   `rank([[0,1]])` → 1; `solve([[1,1],[1,1]],[1,2])` → `matrix is singular` (no panic).
6. **`calc.rs` `integrate`** — samples all n+1 points; undefined/non-finite sample →
   Domain error; spike check (max > 1e12 or max > 1e6×median) catches singularities
   between sample points. `1/x^2` over [-1,1] → error (was ≈3836).
7. **`engine.rs` `format_num`** — integers print without `.0` (`5`, not `5.0`; `0.0` → `0`);
   `|n| < 1e-4` or `|n| ≥ 1e15` print in scientific notation (`0.0000001` → `1e-7`,
   not `0`); other values keep 6-decimal trimmed format.

Verified end-to-end in one-shot mode: `0.0000001` → `1e-7`, `5` → `5`, `pow(2)` → arity
error, `rank([[0,1]])` → `1`, `solve([[1,1],[1,1]],[1,2])` → singular error.

## Theme + graph fixes (2026-07-24)

1. **`theme.rs` selection bg** — `selection.bg_fill` was the full accent, so the selected
   tab (accent bg + accent text via `selection.stroke`) was unreadable and text selection
   was a solid accent block. Now `p.accent.gamma_multiply(0.25)`: dimmed accent bg keeps
   accent-colored text readable in all four themes (Dark/Vaporwave/AMOLED/Light).
2. **`theme.rs` `fg_stroke` widths 0.0 → 1.0** — egui draws checkbox boxes, checkmarks,
   radio dots and slider handles with `widget_visuals.fg_stroke`; at width 0.0 they were
   invisible. All four widget states (noninteractive/inactive/hovered/active) now use 1.0.
3. **`plot.rs` `View::aspect`** — enforced equal scaling on both axes: when auto-fit
   shrank y to the curve (e.g. sin(x) → y ±1.15), the math aspect became "taller" than
   the rect and aspect() expanded **x** to compensate, so the graph no longer showed
   x −10..10. Now x and y map independently onto the rect: the x window is always shown
   as set (opens at −10..10 with auto-fit on) and auto-fit y actually fits the curve.
   Pan/zoom were already per-axis, so no other changes needed.
4. **Theme tests** (`theme.rs` `tests`): selection bg is the dimmed accent (darker than
   the accent) in all four themes; all fg_stroke widths ≥ 1.0; tab text/panel and
   accent/selection-bg contrast checks. Verified tabs + checkbox rendering paths in
   egui 0.38 source: `Button::selectable` (tabs) uses `selection.bg_fill`/`selection.stroke`;
   `CheckboxStyle.check_stroke = widget_visuals.fg_stroke`.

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
