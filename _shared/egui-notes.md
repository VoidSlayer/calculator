# egui notes — stable egui 0.38 API notes for GUI work

Read this before touching `src/gui/`, `src/plot.rs`, `src/export.rs`, or any headless UI test.

- Use `egui::Panel` (no SidePanel/TopBottomPanel), `style_of`/`set_style_of`, `Id::unique`.
- Storage: `get_string`/`set_string` (get_value needs `ron`).
- `DragValue::range`; `InputState::smooth_scroll_delta()`.
- `ComboBox` uses `.show_ui`.
- Per-frame data: `IdTypeMap::insert_temp`/`get_temp` (not insert/get).
- Headless UI test: `ctx.run_ui(RawInput{..}, |ui| ..)`; clear
  `out.textures_delta` before dropping; a click = press frame, then release frame.
