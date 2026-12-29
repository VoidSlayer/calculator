# TODO

Resume: read this, then `cargo check` and `cargo test`. Old detail is in git history.

## Status
- cargo check clean; 34 tests pass.
- origin/master has tags v0.1.0, v0.2.0.
- Done: 7 engine/calc bugs, theme (tabs, checkboxes), graph range, GUI step 1.
- Enter keeping bad input: needs a manual check.
- Fixed: huge comb()/perm() no longer hang (symmetry + log-gamma for k > 1024).
- Fixed: variable lookup is case-insensitive (`X = 3` then `X` works; PI/E too).
- Done: GUI step 2 (layout) — centred Calc tab, full-width equal keypad,
  grouped function buttons (trig/log/round/other), large input with result below.
- Done: GUI step 3 (intuitive):
  - Tooltips with examples on every function/constant/keypad button.
  - Buttons insert at the cursor position (caret lands after the insert).
  - Esc clears the input (field keeps focus).
  - Up/Down recall history; typing ends the session; Down past the newest
    entry restores the pre-recall text.
  - Clicking a history entry restores its expression (live preview shows
    the result); clicking a variable appends its name at the end.

## Next
1. Useful: copy result, plot 3 functions, mouse x/y on graph, fractal zoom/drag.
2. Polish: spacing, friendly errors, small windows.

## Later
- REPL: diff, int, lim, solve, matrix.
- Cargo.toml description, LICENSE, README.

## egui 0.38 notes
- Use `egui::Panel` (no SidePanel/TopBottomPanel), `style_of`/`set_style_of`, `Id::unique`.
- Storage: `get_string`/`set_string` (get_value needs `ron`).
- `DragValue::range`; `InputState::smooth_scroll_delta()`.
- `ComboBox` uses `.show_ui`.
