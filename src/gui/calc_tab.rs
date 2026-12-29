//! Calc tab: live evaluation, history, variables, keypad.

use eframe::egui;

use super::CalcApp;
use crate::engine::{self, CalcError};

impl CalcApp {
    pub(crate) fn calc_tab(&mut self, ui: &mut egui::Ui) {
        // If the user edited the recalled expression, end the recall session.
        if let Some(shown) = &self.hist_shown && self.expr != *shown {
            self.end_recall();
        }
        let pal = self.pal();
        let live: Option<Result<engine::Value, CalcError>> = if self.expr.trim().is_empty() {
            None
        } else {
            Some(self.calc.eval(self.expr.trim()))
        };

        egui::Panel::right("side")
            .resizable(false)
            .min_size(230.0)
            .max_size(420.0)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.heading(egui::RichText::new("History").color(pal.text));
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .show(ui, |ui| {
                        if self.history.is_empty() {
                            ui.weak("No calculations yet.");
                        }
                        let items: Vec<(String, String)> = self.history.to_vec();
                        for (expr, result) in items {
                            if ui.add(egui::Button::new(format!("{expr} = {result}")).wrap()).clicked() {
                                // Restore the expression; the live preview
                                // below the input shows its result.
                                self.expr = expr;
                                self.pending_cursor = Some(self.expr.chars().count());
                                self.end_recall();
                                self.focus_expr = true;
                            }
                        }
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.heading(egui::RichText::new("Variables").color(pal.text));
                ui.separator();

                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.var_name).desired_width(60.0));
                    ui.label("=");
                    ui.add(egui::TextEdit::singleline(&mut self.var_expr).desired_width(80.0));
                    if ui.button("Set").clicked() {
                        self.set_var();
                    }
                });
                if let Some(err) = &self.var_error {
                    ui.weak(egui::RichText::new(err).color(pal.bad));
                }

                let mut names: Vec<String> = self.calc.vars.keys().cloned().collect();
                names.sort();
                for name in names {
                    let value = self.calc.vars[&name];
                    let value_str = engine::format_num(value);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(format!("{name} = {value_str}")).wrap()).clicked() {
                            // Append at the end (the field may not have focus yet).
                            self.insert_at(&name, None);
                            self.focus_expr = true;
                        }
                        if ui
                            .small_button("×")
                            .on_hover_text(format!("Remove {name}"))
                            .clicked()
                        {
                            self.calc.remove_var(&name);
                        }
                    });
                }
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.set_min_size(egui::vec2(380.0, 420.0));
            ui.vertical_centered(|ui| {
                ui.add_space(8.0);

                // Large input field.
                let expr_id = egui::Id::unique("calc_expr");
                let output = ui
                    .scope(|ui| {
                        ui.set_min_height(48.0);
                        egui::TextEdit::singleline(&mut self.expr)
                            .id(expr_id)
                            .font(egui::FontId::monospace(24.0))
                            .hint_text("2 + 3 * 4  ·  [[1,2],[3,4]]  ·  5!")
                            .desired_width(ui.available_width())
                            .show(ui)
                    })
                    .inner;
                let expr_response = output.response.response;
                if self.focus_expr {
                    expr_response.request_focus();
                    self.focus_expr = false;
                }
                if expr_response.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.equals();
                }
                if expr_response.has_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                    // Esc clears the input and keeps the field focused.
                    self.clear();
                }
                if expr_response.has_focus() {
                    if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                        self.recall(true);
                    }
                    if ui.ctx().input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                        self.recall(false);
                    }
                }
                // Cursor position for insert-at-cursor (None if the field has no focus).
                let cursor = output.cursor_range.map(|r| r.as_sorted_char_range().start.0);
                // Apply a pending cursor position (after insert / recall / equals).
                if let Some(pos) = self.pending_cursor.take() {
                    let mut state = output.state;
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(pos.min(self.expr.chars().count())),
                    )));
                    state.store(ui.ctx(), expr_id);
                }

                // Result right below the input, in a card.
                egui::Frame::new()
                    .fill(pal.panel)
                    .corner_radius(8)
                    .stroke(egui::Stroke::new(1.0, pal.line))
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        match &live {
                            None => {
                                ui.weak(
                                    "Result appears as you type. Press Enter to continue with it.",
                                );
                            }
                            Some(Ok(v)) => {
                                let text = engine::format_value(v);
                                ui.horizontal(|ui| {
                                    ui.strong(
                                        egui::RichText::new(format!("= {text}"))
                                            .size(28.0)
                                            .color(pal.good),
                                    );
                                    let copied = self
                                        .copied_at
                                        .map(|t| ui.ctx().input(|i| i.time) - t < 1.0)
                                        .unwrap_or(false);
                                    let resp = ui.small_button(if copied { "Copied" } else { "Copy" });
                                    // Exposed for tests: where the copy button is.
                                    ui.ctx().data_mut(|d| {
                                        d.insert_temp(egui::Id::unique("calc_copy_btn"), resp.rect)
                                    });
                                    if resp.clicked() {
                                        ui.ctx().copy_text(text);
                                        self.copied_at = Some(ui.ctx().input(|i| i.time));
                                    }
                                });
                            }
                            Some(Err(e)) => {
                                ui.weak(egui::RichText::new(e.to_string()).color(pal.bad));
                            }
                        }
                    });

                ui.add_space(8.0);

                // Function buttons grouped by category, with example tooltips.
                let groups: [(&str, &[(&str, &str)]); 4] = [
                    (
                        "trig",
                        &[
                            ("sin", "sin(30) → 0.5  (degrees)"),
                            ("cos", "cos(60) → 0.5"),
                            ("tan", "tan(45) → 1"),
                            ("asin", "asin(0.5) → 30°"),
                            ("acos", "acos(0.5) → 60°"),
                            ("atan", "atan(1) → 45°"),
                            ("sinh", "sinh(1)"),
                            ("cosh", "cosh(1)"),
                            ("tanh", "tanh(1)"),
                        ],
                    ),
                    (
                        "log",
                        &[
                            ("log", "log(100) → 2  (base 10)"),
                            ("ln", "ln(e) → 1"),
                            ("exp", "exp(1) → e"),
                        ],
                    ),
                    (
                        "round",
                        &[
                            ("floor", "floor(2.7) → 2"),
                            ("ceil", "ceil(2.1) → 3"),
                            ("round", "round(2.5) → 3"),
                        ],
                    ),
                    (
                        "other",
                        &[
                            ("sqrt", "sqrt(16) → 4"),
                            ("abs", "abs(-3) → 3"),
                            ("gamma", "gamma(5) → 24  (= 4!)"),
                            ("pow", "pow(2, 10) → 1024"),
                            ("min", "min(3, 1) → 1"),
                            ("max", "max(3, 1) → 3"),
                            ("gcd", "gcd(12, 8) → 4"),
                            ("comb", "comb(5, 2) → 10"),
                        ],
                    ),
                ];
                // All function buttons in one compact wrapped flow (inline group labels).
                ui.horizontal_wrapped(|ui| {
                    for (title, fns) in groups {
                        ui.label(egui::RichText::new(title).color(pal.muted).size(12.0));
                        for (f, tip) in fns.iter().copied() {
                            if ui
                                .add(egui::Button::new(egui::RichText::new(f).color(pal.accent)))
                                .on_hover_text(tip)
                                .clicked()
                            {
                                // Insert the function name and an open paren at the cursor.
                                let c2 = cursor.map(|c| c + f.chars().count());
                                self.insert_at(f, cursor);
                                self.insert_at("(", c2);
                                expr_response.request_focus();
                            }
                        }
                    }
                    ui.separator();
                    for (c, tip) in [
                        ("pi", "π = 3.14159…"),
                        ("e", "e = 2.71828…"),
                        ("ans", "last result"),
                    ] {
                        if ui
                            .add(egui::Button::new(egui::RichText::new(c).color(pal.gold)))
                            .on_hover_text(tip)
                            .clicked()
                        {
                            self.insert_at(c, cursor);
                            expr_response.request_focus();
                        }
                    }
                });

                ui.add_space(8.0);

                // Full-width keypad with equal columns.
                let key = |ui: &mut egui::Ui,
                          app: &mut CalcApp,
                          w: f32,
                          label: &str,
                          tip: &str,
                          color: egui::Color32,
                          act: &str| {
                    if ui
                        .add_sized(
                            egui::vec2(w, 40.0),
                            egui::Button::new(egui::RichText::new(label).color(color)),
                        )
                        .on_hover_text(tip)
                        .clicked()
                    {
                        match act {
                            "back" => app.backspace(),
                            "clear" => app.clear(),
                            _ => app.insert_at(act, cursor),
                        }
                        expr_response.request_focus();
                    }
                };
                for row in [
                    [
                        ("7", "digit 7", "7"),
                        ("8", "digit 8", "8"),
                        ("9", "digit 9", "9"),
                        ("÷", "divide — 8 / 2 → 4", "/"),
                        ("⌫", "backspace (removes function names whole)", "back"),
                    ],
                    [
                        ("4", "digit 4", "4"),
                        ("5", "digit 5", "5"),
                        ("6", "digit 6", "6"),
                        ("×", "multiply — 4 × 5 → 20", "*"),
                        ("^", "power — 2^10 → 1024", "^"),
                    ],
                    [
                        ("1", "digit 1", "1"),
                        ("2", "digit 2", "2"),
                        ("3", "digit 3", "3"),
                        ("−", "subtract — 5 − 3 → 2", "-"),
                        ("!", "factorial — 5! → 120", "!"),
                    ],
                    [
                        ("0", "digit 0", "0"),
                        (".", "decimal point", "."),
                        ("(", "open parenthesis", "("),
                        (")", "close parenthesis", ")"),
                        ("C", "clear the input", "clear"),
                    ],
                ] {
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 4.0 * ui.spacing().item_spacing.x) / 5.0;
                        for &(label, tip, act) in &row {
                            let color = if matches!(act, "/" | "*" | "^" | "-" | "!") {
                                pal.accent
                            } else if matches!(act, "(" | ")") {
                                pal.gold
                            } else if act == "back" || act == "clear" {
                                pal.bad
                            } else {
                                pal.good
                            };
                            key(ui, self, w, label, tip, color, act);
                        }
                    });
                }

                ui.add_space(8.0);
                // The one primary action on this screen, marked with the
                // theme's selection colours.
                let sel = ui.visuals().selection;
                let eq = egui::Button::new(
                    egui::RichText::new("＝").size(20.0).color(sel.stroke.color),
                )
                .fill(sel.bg_fill);
                if ui
                    .add_sized(egui::vec2(ui.available_width(), 44.0), eq)
                    .on_hover_text("Evaluate (same as Enter)")
                    .clicked()
                {
                    self.equals();
                }

                // Keyboard hints for discoverability.
                ui.weak(
                    egui::RichText::new("Enter = evaluate   ·   Esc = clear   ·   ↑ ↓ = history")
                        .size(12.0)
                        .color(pal.muted),
                );
            });
        });
    }
}
