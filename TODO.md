# Calculator — TODO

## Done
- [x] Pure-Rust expression engine in `src/engine.rs` (tokenizer, Pratt parser, vars, deg/rad, tests).
- [x] Crate split: `lib.rs` (Calc state), `engine.rs`, `repl.rs`, `gui.rs`, thin `main.rs`.
- [x] CLI: no args → GUI, `--repl`/`repl` → REPL, `--help`/`-h`/`help` → usage, other args → one-shot eval.
- [x] GUI on eframe/egui **0.38.1** (lockfile version — NOT 0.33):
  - `eframe::App::ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame)` (no `update`).
  - Panels: `egui::Panel::top/right`, `CentralPanel::default().show(ui, |ui| …)` — all take `&mut Ui`.
  - Theme: `ctx.set_theme(egui::Theme::Dark)` + `ctx.all_styles_mut(|s| …)` (no `style()`/`set_style`).
  - `Spacing::interact_size` (no `button_min_size`); `Color32` re-exported by egui.
  - Enter key: `ui.ctx().input(|i| i.key_pressed(egui::Key::Enter))`.
- [x] GUI features: dark theme, DEG/RAD radios, history panel (click to insert), variables
  (set/remove), live result + error, function buttons, constants, number pad, smart backspace,
  focus kept in expression field after button clicks.
- [x] Vibecode pass: palette consts (ACCENT/GOOD/BAD/GOLD), colored keys (operators accent,
  parens gold, backspace/C red, digits green), big result text, big ＝ button.
- [x] Efficiency: number pad is a data table + one `key` closure + loop (no per-key closures,
  no `format!` allocs in button handlers).
- [x] `cargo check` clean (0 warnings), `cargo test` 6/6 pass.
- [x] `cargo build --release` → single portable binary `target/release/calculator.exe` (~14 MB).
- [x] GUI smoke test: binary launches and stays alive (no panic).
- [x] README.md, .gitignore, first commit `7fec107`.
- [x] Pushed to https://github.com/VoidSlayer/calculator (public, branch `master`).

## Broken
- (nothing known)

## Next
- (idle — waiting for ideas: e.g. keyboard shortcuts, scientific-notation input,
  expression highlighting, icon, or a second commit when features are added)

## Rules (AGENTS.md)
- Windows, Rust, minimal — no extra crates/features unless asked.
- Small files, small edits; don't rewrite whole files.
- Don't theorize compile errors: run `cargo check`, fix first, repeat.
- Same fix failed twice → simpler design.
- Done = `cargo check` + `cargo test` pass.
- Never push/merge/force/delete/install without asking.
