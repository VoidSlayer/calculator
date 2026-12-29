//! GUI front-end built on egui/eframe 0.38.
//!
//! Tabs: Calc, Graph, Solve, Matrix, Fractal. Themes: Dark, Vaporwave,
//! AMOLED, Light (persisted via eframe storage).

use eframe::egui;

use crate::engine::{self, CalcError};
use crate::theme::{Palette, Theme};
use crate::Calc;

/// Maximum number of history entries to keep.
const MAX_HISTORY: usize = 100;

/// Function prefixes that get a "smart backspace" (one press removes `name(`).
const FUNC_PREFIXES: &[&str] = &[
    "sqrt(", "sin(", "cos(", "tan(", "asin(", "acos(", "atan(", "log(", "ln(", "exp(", "abs(",
    "floor(", "ceil(", "round(", "sign(", "pow(", "min(", "max(", "det(", "inv(", "solve(",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Calc,
    Graph,
    Solve,
    Matrix,
    Fractal,
}

impl Tab {
    const ALL: [Tab; 5] = [Tab::Calc, Tab::Graph, Tab::Solve, Tab::Matrix, Tab::Fractal];

    fn name(self) -> &'static str {
        match self {
            Tab::Calc => "Calc",
            Tab::Graph => "Graph",
            Tab::Solve => "Solve",
            Tab::Matrix => "Matrix",
            Tab::Fractal => "Fractal",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum FractalKind {
    Mandelbrot,
    Julia,
    Heatmap,
}

struct CalcApp {
    calc: Calc,
    theme: Theme,
    tab: Tab,
    // calc tab
    expr: String,
    history: Vec<(String, String)>,
    var_name: String,
    var_expr: String,
    var_error: Option<String>,
    focus_expr: bool,
    // Time (ctx input time) when the result was last copied, for "Copied" feedback.
    copied_at: Option<f64>,
    // history recall (Up/Down) and cursor placement
    hist_pos: Option<usize>,
    hist_saved: Option<String>,
    hist_shown: Option<String>,
    pending_cursor: Option<usize>,
    // graph tab
    plots: Vec<crate::plot::Plot>,
    view: crate::plot::View,
    auto_fit: bool,
    /// Last-drawn plot area in screen points; used as the export size.
    plot_rect: egui::Rect,
    /// Outcome of the last Export PNG action, shown in the toolbar.
    export_status: Option<String>,
    // solve tab
    solve_expr: String,
    solve_a: f64,
    solve_b: f64,
    solve_result: Option<String>,
    // matrix tab
    mat_a: String,
    mat_b: String,
    mat_result: Option<String>,
    // fractal tab
    fractal: FractalKind,
    fractal_expr: String,
    fractal_c: String,
    fractal_view: (f64, f64, f64, f64),
    fractal_iter: u32,
    fractal_field: Option<crate::field::Field>,
    fractal_err: Option<String>,
}

impl CalcApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let theme = cc
            .storage
            .and_then(|s| s.get_string("theme"))
            .and_then(|s| s.parse().ok())
            .map(Theme::from_u8)
            .unwrap_or(Theme::Dark);
        let mut calc = Calc::new();
        calc.assign("pi", std::f64::consts::PI);
        calc.assign("e", std::f64::consts::E);
        let ctx = cc.egui_ctx.clone();
        let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
        theme.apply(&mut style);
        style.spacing.interact_size = egui::vec2(44.0, 36.0);
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        ctx.set_style_of(egui::Theme::Dark, style);

        CalcApp {
            calc,
            theme,
            tab: Tab::Calc,
            expr: String::new(),
            history: Vec::new(),
            var_name: String::new(),
            var_expr: String::new(),
            var_error: None,
            focus_expr: true,
            copied_at: None,
            hist_pos: None,
            hist_saved: None,
            hist_shown: None,
            pending_cursor: None,
            plots: vec![
                crate::plot::Plot::new(),
                crate::plot::Plot::empty(),
                crate::plot::Plot::empty(),
            ],
            view: crate::plot::View::new(10.0, 10.0),
            auto_fit: true,
            plot_rect: egui::Rect::NOTHING,
            export_status: None,
            solve_expr: "x^2 - 2".into(),
            solve_a: -10.0,
            solve_b: 10.0,
            solve_result: None,
            mat_a: "[[1, 2], [3, 4]]".into(),
            mat_b: "[[1, 0], [0, 1]]".into(),
            mat_result: None,
            fractal: FractalKind::Mandelbrot,
            fractal_expr: "x^2 + y^2".into(),
            fractal_c: "-0.7 + 0.27i".into(),
            fractal_view: (-2.5, -1.25, 1.0, 1.25),
            fractal_iter: 120,
            fractal_field: None,
            fractal_err: None,
        }
    }

    fn pal(&self) -> Palette {
        self.theme.palette()
    }

    /// Insert `s` at the cursor position (or at the end if the field has no focus).
    /// Sets `pending_cursor` so the caret lands right after the insertion.
    fn insert_at(&mut self, s: &str, cursor: Option<usize>) {
        let pos = match cursor {
            Some(i) => i.min(self.expr.chars().count()),
            None => self.expr.chars().count(),
        };
        let byte = self
            .expr
            .char_indices()
            .nth(pos)
            .map(|(b, _)| b)
            .unwrap_or(self.expr.len());
        self.expr.insert_str(byte, s);
        self.pending_cursor = Some(pos + s.chars().count());
    }

    fn backspace(&mut self) {
        if let Some(prefix) = FUNC_PREFIXES.iter().find(|f| self.expr.ends_with(**f)) {
            self.expr.truncate(self.expr.len() - prefix.len());
        } else {
            self.expr.pop();
        }
        self.end_recall();
        self.pending_cursor = Some(self.expr.chars().count());
    }

    fn clear(&mut self) {
        self.expr.clear();
        self.end_recall();
        self.pending_cursor = Some(0);
    }

    /// Evaluate the current expression; on success push to history and continue with the result.
    fn equals(&mut self) {
        let trimmed = self.expr.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        match self.calc.eval(&trimmed) {
            Ok(v) => {
                let result = engine::format_value(&v);
                if let Some(n) = v.as_num() {
                    self.calc.assign("ans", n);
                }
                self.history.insert(0, (trimmed, result.clone()));
                self.history.truncate(MAX_HISTORY);
                self.expr = result;
            }
            // Keep the user's text on error; the live preview below the
            // input already shows the error message in red.
            Err(_e) => {}
        }
        self.end_recall();
        self.pending_cursor = Some(self.expr.chars().count());
    }

    /// Leave the Up/Down recall session (user typed, cleared, or evaluated).
    fn end_recall(&mut self) {
        self.hist_pos = None;
        self.hist_saved = None;
        self.hist_shown = None;
    }

    /// Step through history: `older = true` goes up (older), `false` down (newer).
    fn recall(&mut self, older: bool) {
        if self.history.is_empty() {
            return;
        }
        if self.hist_pos.is_none() {
            self.hist_saved = Some(std::mem::take(&mut self.expr));
        }
        let len = self.history.len();
        let pos = match (self.hist_pos, older) {
            (Some(p), true) => p.saturating_sub(1).max(0),
            (Some(p), false) => p.saturating_add(1).min(len),
            (None, _) => 0,
        };
        if pos == len {
            // Below the newest entry: restore what was typed before recall.
            self.expr = self.hist_saved.take().unwrap_or_default();
            self.hist_pos = None;
        } else {
            self.hist_pos = Some(pos);
            self.expr = self.history[pos].0.clone();
        }
        self.hist_shown = Some(self.expr.clone());
        self.pending_cursor = Some(self.expr.chars().count());
    }

    fn set_var(&mut self) {
        let name = self.var_name.trim().to_lowercase();
        let valid = !name.is_empty()
            && name
                .chars()
                .next()
                .map(|c| c.is_ascii_alphabetic() || c == '_')
                .unwrap_or(false)
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            self.var_error = Some("invalid variable name".into());
            return;
        }
        match self.calc.eval(self.var_expr.trim()) {
            Ok(v) => {
                if let Some(n) = v.as_num() {
                    self.calc.assign(&name, n);
                    self.var_error = None;
                    self.var_name.clear();
                    self.var_expr.clear();
                } else {
                    self.var_error = Some("variables must be numbers".into());
                }
            }
            Err(e) => self.var_error = Some(e.to_string()),
        }
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
        self.theme.apply(&mut style);
        style.spacing.interact_size = egui::vec2(44.0, 36.0);
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        ctx.set_style_of(egui::Theme::Dark, style);
    }
}

impl eframe::App for CalcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let pal = self.pal();
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("calculator").color(pal.accent));
                ui.separator();
                for t in Tab::ALL {
                    let active = self.tab == t;
                    let label = egui::RichText::new(t.name()).color(if active {
                        pal.accent
                    } else {
                        pal.muted
                    });
                    if ui.selectable_label(active, label).clicked() {
                        self.tab = t;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.radio_value(&mut self.calc.deg_mode, true, "DEG");
                    ui.radio_value(&mut self.calc.deg_mode, false, "RAD");
                    ui.separator();
                    ui.label(egui::RichText::new("theme").color(pal.muted));
                    egui::ComboBox::from_label("")
                        .selected_text(self.theme.name())
                        .width(110.0)
                        .show_ui(ui, |ui| {
                            for t in Theme::ALL {
                                if ui
                                    .selectable_label(
                                        self.theme == t,
                                        egui::RichText::new(t.name()).color(t.palette().accent),
                                    )
                                    .clicked()
                                {
                                    self.theme = t;
                                    self.apply_theme(ui.ctx());
                                }
                            }
                        });
                });
            });
        });
        match self.tab {
            Tab::Calc => self.calc_tab(ui),
            Tab::Graph => self.graph_tab(ui),
            Tab::Solve => self.solve_tab(ui),
            Tab::Matrix => self.matrix_tab(ui),
            Tab::Fractal => self.fractal_tab(ui),
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("theme", self.theme.as_u8().to_string());
    }
}

impl CalcApp {
    fn calc_tab(&mut self, ui: &mut egui::Ui) {
        // If the user edited the recalled expression, end the recall session.
        if let Some(shown) = &self.hist_shown {
            if self.expr != *shown {
                self.end_recall();
            }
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
                        let items: Vec<(String, String)> = self.history.iter().cloned().collect();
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
                        if ui.small_button("×").clicked() {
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
                        ui.set_min_height(56.0);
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

                // Result right below the input.
                match &live {
                    None => {
                        ui.weak(
                            egui::RichText::new("Result appears as you type. Press Enter to continue with it.")
                                .size(14.0),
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
                        ui.weak(egui::RichText::new(e.to_string()).color(pal.bad).size(14.0));
                    }
                }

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
                for (title, fns) in groups {
                    ui.label(egui::RichText::new(title).color(pal.muted).size(12.0));
                    ui.horizontal_wrapped(|ui| {
                        for (f, tip) in fns.iter().copied() {
                            if ui
                                .button(egui::RichText::new(f).color(pal.accent))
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
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    for (c, tip) in [
                        ("pi", "π = 3.14159…"),
                        ("e", "e = 2.71828…"),
                        ("ans", "last result"),
                    ] {
                        if ui
                            .button(egui::RichText::new(c).color(pal.gold))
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
                            egui::vec2(w, 44.0),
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
                if ui
                    .add_sized(
                        egui::vec2(ui.available_width(), 52.0),
                        egui::Button::new(egui::RichText::new("＝").size(22.0).color(pal.good)),
                    )
                    .on_hover_text("evaluate (same as Enter)")
                    .clicked()
                {
                    self.equals();
                }
            });
        });
    }
}

impl CalcApp {
    fn graph_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            let mut needs_sync = false;
            for (i, plot) in self.plots.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("f{}(x) = ", i + 1)).color(pal.muted));
                    let resp = ui.add_sized(
                        egui::vec2(320.0, 32.0),
                        egui::TextEdit::singleline(&mut plot.expr)
                            .font(egui::FontId::monospace(15.0))
                            .hint_text("sin(x) * x"),
                    );
                    if resp.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
                        needs_sync = true;
                    }
                    if let Some(err) = &plot.error {
                        ui.weak(egui::RichText::new(err).color(pal.bad));
                    }
                });
            }
            if needs_sync {
                self.sync_plot();
            }
            ui.horizontal(|ui| {
                if ui.button("Plot").clicked() {
                    self.sync_plot();
                }
                if ui.button("Fit").clicked() {
                    self.auto_fit = true;
                    self.sync_plot();
                }
                if ui.button("Reset").clicked() {
                    self.view = crate::plot::View::new(10.0, 10.0);
                    self.auto_fit = true;
                    self.sync_plot();
                }
                if ui.button("Export PNG").clicked() {
                    self.export_status = self.export_graph();
                }
                ui.checkbox(&mut self.auto_fit, "auto-fit y");
                if let Some(status) = &self.export_status {
                    ui.weak(status);
                }
                ui.weak(egui::RichText::new("drag: pan · wheel: zoom").color(pal.muted));
            });

            let mut view = self.view;
            if self.auto_fit {
                let (x0, x1) = (view.x_min, view.x_max);
                crate::plot::fit_y_all(&mut self.plots, &mut view, x0, x1);
            }
            let rect = ui.available_rect_before_wrap();
            let rect = egui::Rect::from_min_size(
                rect.min,
                egui::vec2(rect.width().max(50.0), rect.height().max(50.0)),
            );
            self.plot_rect = rect;
            ui.allocate_rect(rect, egui::Sense::hover());
            crate::plot::draw_frame(ui.painter(), &view, &rect, &pal);
            for (i, plot) in self.plots.iter_mut().enumerate() {
                plot.draw_curve(ui.painter(), &view, &rect, pal.curves[i]);
            }
            let inter = crate::plot::apply_interaction(ui, &rect, &mut view);
            // Manual panning wins over auto-fit: once the user drags, stop
            // re-fitting y every frame so vertical drags stick.
            if inter.panned {
                self.auto_fit = false;
            }
            self.view = view;
        });
    }

    /// Render the current plot to PNG bytes at 2x scale.
    fn render_png(&mut self) -> Result<Vec<u8>, String> {
        let pal = self.pal();
        let size = self.plot_rect.size();
        if size.x < 1.0 || size.y < 1.0 {
            return Err("Export needs a visible plot area".into());
        }
        let w = size.x.round() as u32;
        let h = size.y.round() as u32;
        let scale = crate::export::EXPORT_SCALE;
        let rgba = crate::export::render_rgba(&mut self.plots, &self.view, w, h, &pal, scale)
            .map_err(|e| format!("Export failed: {e}"))?;
        crate::export::encode_png(w * scale as u32, h * scale as u32, &rgba)
            .map_err(|e| format!("PNG encode failed: {e}"))
    }

    /// Render the current plot to a PNG and save it via a native dialog.
    /// Returns a status message for the toolbar; `None` if cancelled.
    fn export_graph(&mut self) -> Option<String> {
        let png_bytes = match self.render_png() {
            Ok(p) => p,
            Err(e) => return Some(e),
        };
        let path = crate::export::save_dialog()?;
        match std::fs::write(&path, &png_bytes) {
            Ok(()) => Some(format!("Saved {}", path.display())),
            Err(e) => Some(format!("Save failed: {e}")),
        }
    }

    /// Copy the current variables/degree mode into all plots.
    fn sync_plot(&mut self) {
        for plot in &mut self.plots {
            plot.vars = self.calc.vars.clone();
            plot.deg = self.calc.deg_mode;
        }
    }

    fn solve_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            ui.heading(egui::RichText::new("Solve & calculus").color(pal.accent));
            ui.weak("Equations in x, numeric integration, limits, symbolic derivatives.");
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("f(x) =").color(pal.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.solve_expr)
                        .font(egui::FontId::monospace(15.0))
                        .desired_width(300.0),
                );
                ui.label("from");
                ui.add(
                    egui::DragValue::new(&mut self.solve_a)
                        .prefix("a =")
                        .range(-1e6..=1e6),
                );
                ui.label("to");
                ui.add(
                    egui::DragValue::new(&mut self.solve_b)
                        .prefix("b =")
                        .range(-1e6..=1e6),
                );
            });
            ui.horizontal(|ui| {
                if ui.button("Find roots").clicked() {
                    let roots = crate::calc::solve_expr(
                        &self.solve_expr,
                        self.solve_a,
                        self.solve_b,
                        &self.calc.vars,
                        self.calc.deg_mode,
                    );
                    self.solve_result = Some(format!("roots: {roots:?}"));
                }
                if ui.button("Integrate").clicked() {
                    self.solve_result = Some(match crate::calc::integrate_expr(
                        &self.solve_expr,
                        self.solve_a,
                        self.solve_b,
                        &self.calc.vars,
                        self.calc.deg_mode,
                    ) {
                        Ok(v) => format!("∫ f dx ≈ {}", engine::format_num(v)),
                        Err(e) => format!("error: {e}"),
                    });
                }
                if ui.button("Limit at a").clicked() {
                    self.solve_result = Some(match crate::calc::limit_expr(
                        &self.solve_expr,
                        self.solve_a,
                        &self.calc.vars,
                        self.calc.deg_mode,
                    ) {
                        Ok(v) => format!("lim x→{} f(x) ≈ {}", self.solve_a, engine::format_num(v)),
                        Err(e) => format!("error: {e}"),
                    });
                }
                if ui.button("Derivative").clicked() {
                    self.solve_result = Some(match engine::parse(&self.solve_expr) {
                        Ok(ast) => {
                            let d = crate::diff::diff(&ast, "x");
                            format!("f'(x) = {}", engine::format_ast(&d))
                        }
                        Err(e) => format!("error: {e}"),
                    });
                }
            });
            if let Some(res) = &self.solve_result {
                ui.monospace(egui::RichText::new(res).color(pal.good));
            }
        });
    }
}

impl CalcApp {
    fn matrix_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            ui.heading(egui::RichText::new("Matrices").color(pal.accent));
            ui.weak("Enter matrices like [[1, 2], [3, 4]]. Operations: A*B, A+B, A^2, det, inv, transpose, rank, A\\B (solve).");
            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("A =").color(pal.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.mat_a)
                        .font(egui::FontId::monospace(15.0))
                        .desired_width(280.0),
                );
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("B =").color(pal.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.mat_b)
                        .font(egui::FontId::monospace(15.0))
                        .desired_width(280.0),
                );
            });
            ui.horizontal(|ui| {
                for op in ["A * B", "A + B", "A - B", "A ^ 2", "det(A)", "inv(A)", "transpose(A)", "rank(A)", "A \\ B"] {
                    if ui.button(op).clicked() {
                        let expr = match op {
                            "A * B" => format!("{} * {}", self.mat_a, self.mat_b),
                            "A + B" => format!("{} + {}", self.mat_a, self.mat_b),
                            "A - B" => format!("{} - {}", self.mat_a, self.mat_b),
                            "A ^ 2" => format!("{} ^ 2", self.mat_a),
                            "det(A)" => format!("det({})", self.mat_a),
                            "inv(A)" => format!("inv({})", self.mat_a),
                            "transpose(A)" => format!("transpose({})", self.mat_a),
                            "rank(A)" => format!("rank({})", self.mat_a),
                            "A \\ B" => format!("{} \\ {}", self.mat_a, self.mat_b),
                            _ => unreachable!(),
                        };
                        self.mat_result = Some(match self.calc.eval(&expr) {
                            Ok(v) => format!("{op} = {}", engine::format_value(&v)),
                            Err(e) => format!("{op} → error: {e}"),
                        });
                    }
                }
            });
            if let Some(res) = &self.mat_result {
                ui.monospace(egui::RichText::new(res).color(pal.good));
            }
        });
    }

    fn fractal_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for k in [FractalKind::Mandelbrot, FractalKind::Julia, FractalKind::Heatmap] {
                    let label = match k {
                        FractalKind::Mandelbrot => "Mandelbrot",
                        FractalKind::Julia => "Julia",
                        FractalKind::Heatmap => "Heatmap f(x,y)",
                    };
                    if ui.selectable_label(self.fractal == k, label).clicked() {
                        self.fractal = k;
                        self.fractal_err = None;
                    }
                }
                ui.separator();
                if self.fractal == FractalKind::Julia {
                    ui.label(egui::RichText::new("c =").color(pal.muted));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.fractal_c)
                            .font(egui::FontId::monospace(14.0))
                            .desired_width(120.0),
                    );
                }
                if self.fractal == FractalKind::Heatmap {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.fractal_expr)
                            .font(egui::FontId::monospace(14.0))
                            .desired_width(180.0),
                    );
                }
                ui.add(
                    egui::DragValue::new(&mut self.fractal_iter)
                        .range(10..=2000)
                        .prefix("iter"),
                );
                if ui.button("Render").clicked() {
                    self.render_fractal();
                }
                if let Some(err) = &self.fractal_err {
                    ui.weak(egui::RichText::new(err).color(pal.bad));
                }
            });

            match &self.fractal_field {
                Some(f) => {
                    let img = egui::ColorImage::from_rgba_unmultiplied([f.w, f.h], &f.pixels);
                    let tex = ui
                        .ctx()
                        .load_texture("fractal", img, egui::TextureOptions::LINEAR);
                    ui.add(
                        egui::Image::from_texture(&tex)
                            .max_size(egui::vec2(700.0, 500.0)),
                    );
                }
                None => {
                    ui.weak("Pick a fractal and press Render.");
                }
            }
        });
    }

    fn render_fractal(&mut self) {
        let (x_min, y_min, x_max, y_max) = self.fractal_view;
        let (w, h) = (700, 500);
        let vars = self.calc.vars.clone();
        let deg = self.calc.deg_mode;
        let field = match self.fractal {
            FractalKind::Mandelbrot => {
                Some(crate::field::mandelbrot(w, h, x_min, y_min, x_max, y_max, self.fractal_iter))
            }
            FractalKind::Julia => {
                let (cr, ci) = crate::field::parse_complex(&self.fractal_c);
                Some(crate::field::julia(w, h, x_min, y_min, x_max, y_max, cr, ci, self.fractal_iter))
            }
            FractalKind::Heatmap => match crate::field::heatmap(
                w, h, x_min, y_min, x_max, y_max, &self.fractal_expr, &vars, deg,
            ) {
                (_f, Some(e)) => {
                    self.fractal_err = Some(e);
                    return;
                }
                (f, None) => Some(f),
            },
        };
        self.fractal_field = field;
        self.fractal_err = None;
    }
}

/// Run the GUI (blocking).
pub fn run() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("calculator")
            .with_inner_size(egui::vec2(1100.0, 700.0)),
        ..Default::default()
    };
    eframe::run_native("calculator", options, Box::new(|cc| Ok(Box::new(CalcApp::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a CalcApp without going through `eframe::CreationContext`.
    fn test_app(expr: &str) -> CalcApp {
        let mut calc = Calc::new();
        calc.assign("pi", std::f64::consts::PI);
        calc.assign("e", std::f64::consts::E);
        CalcApp {
            calc,
            theme: Theme::Dark,
            tab: Tab::Calc,
            expr: expr.into(),
            history: Vec::new(),
            var_name: String::new(),
            var_expr: String::new(),
            var_error: None,
            focus_expr: false,
            copied_at: None,
            hist_pos: None,
            hist_saved: None,
            hist_shown: None,
            pending_cursor: None,
            plots: vec![
                crate::plot::Plot::new(),
                crate::plot::Plot::empty(),
                crate::plot::Plot::empty(),
            ],
            view: crate::plot::View::new(10.0, 10.0),
            auto_fit: true,
            plot_rect: egui::Rect::NOTHING,
            export_status: None,
            solve_expr: "x^2 - 2".into(),
            solve_a: -10.0,
            solve_b: 10.0,
            solve_result: None,
            mat_a: "[[1, 2], [3, 4]]".into(),
            mat_b: "[[1, 0], [0, 1]]".into(),
            mat_result: None,
            fractal: FractalKind::Mandelbrot,
            fractal_expr: "x^2 + y^2".into(),
            fractal_c: "-0.7 + 0.27i".into(),
            fractal_view: (-2.5, -1.25, 1.0, 1.25),
            fractal_iter: 120,
            fractal_field: None,
            fractal_err: None,
        }
    }

    /// Run one frame of the calc tab with the given pointer events.
    fn frame(ctx: &egui::Context, app: &mut CalcApp, events: Vec<egui::Event>) -> egui::PlatformOutput {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(800.0, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ui| app.calc_tab(ui),
        );
        out.textures_delta.clear();
        out.platform_output
    }

    fn copy_btn_rect(ctx: &egui::Context) -> Option<egui::Rect> {
        ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("calc_copy_btn")))
    }

    /// Frame the Graph tab instead of the Calc tab.
    fn graph_frame(ctx: &egui::Context, app: &mut CalcApp, events: Vec<egui::Event>) -> egui::PlatformOutput {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(800.0, 600.0),
                )),
                events,
                ..Default::default()
            },
            |ui| app.graph_tab(ui),
        );
        out.textures_delta.clear();
        out.platform_output
    }

    #[test]
    fn copy_button_shown_for_valid_result() {
        let ctx = egui::Context::default();
        let mut app = test_app("2 + 3");
        frame(&ctx, &mut app, Vec::new());
        assert!(copy_btn_rect(&ctx).is_some());
    }

    #[test]
    fn copy_button_hidden_for_error_and_empty_input() {
        let ctx = egui::Context::default();
        let mut app = test_app("2 +");
        frame(&ctx, &mut app, Vec::new());
        assert!(copy_btn_rect(&ctx).is_none());

        let mut app = test_app("");
        frame(&ctx, &mut app, Vec::new());
        assert!(copy_btn_rect(&ctx).is_none());
    }

    #[test]
    fn copy_button_copies_formatted_result() {
        let ctx = egui::Context::default();
        let mut app = test_app("2 + 3");
        frame(&ctx, &mut app, Vec::new());
        let pos = copy_btn_rect(&ctx).expect("copy button").center();
        let click = |pressed: bool| {
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]
        };
        frame(&ctx, &mut app, click(true));
        let out = frame(&ctx, &mut app, click(false));
        let copied = out.commands.iter()
            .find_map(|c| match c {
                egui::OutputCommand::CopyText(t) => Some(t.clone()),
                _ => None,
            });
        assert_eq!(copied, Some("5".to_string()));
        assert!(app.copied_at.is_some());
    }

    #[test]
    fn graph_tab_has_three_plots() {
        let app = test_app("");
        assert_eq!(app.plots.len(), 3);
        assert_eq!(app.plots[0].expr, "sin(x)");
        assert!(app.plots[1].expr.is_empty());
        assert!(app.plots[2].expr.is_empty());
    }

    #[test]
    fn graph_tab_empty_plots_show_no_error() {
        let ctx = egui::Context::default();
        let mut app = test_app("");
        graph_frame(&ctx, &mut app, Vec::new());
        assert!(app.plots[0].error.is_none());
        assert!(app.plots[1].error.is_none());
        assert!(app.plots[2].error.is_none());
    }

    #[test]
    fn graph_tab_invalid_expr_shows_error() {
        let ctx = egui::Context::default();
        let mut app = test_app("");
        app.plots[1].expr = "2 +".into();
        graph_frame(&ctx, &mut app, Vec::new());
        assert!(app.plots[1].error.is_some());
        assert!(app.plots[0].error.is_none());
    }

    #[test]
    fn graph_tab_auto_fit_covers_all_curves() {
        let ctx = egui::Context::default();
        let mut app = test_app("");
        app.plots[1].expr = "10 * x".into();
        graph_frame(&ctx, &mut app, Vec::new());
        // 10*x reaches +/-100 on [-10, 10]; auto-fit must cover it.
        assert!(app.view.y_max > 100.0, "y_max was {}", app.view.y_max);
        assert!(app.view.y_min < -100.0, "y_min was {}", app.view.y_min);
    }

    #[test]
    fn graph_tab_drag_disables_auto_fit() {
        let ctx = egui::Context::default();
        let mut app = test_app("");
        app.auto_fit = false;
        graph_frame(&ctx, &mut app, Vec::new());
        let x0 = app.view.x_min;
        let press = vec![egui::Event::PointerButton {
            pos: egui::pos2(400.0, 400.0),
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }];
        graph_frame(&ctx, &mut app, press);
        let move_ev = vec![egui::Event::PointerMoved(egui::pos2(450.0, 400.0))];
        graph_frame(&ctx, &mut app, move_ev);
        let release = vec![egui::Event::PointerButton {
            pos: egui::pos2(450.0, 400.0),
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }];
        graph_frame(&ctx, &mut app, release);
        assert!(!app.auto_fit);
        assert!(app.view.x_min < x0, "view should pan left, x_min {} -> {}", x0, app.view.x_min);
    }

    #[test]
    fn graph_tab_export_renders_png() {
        let ctx = egui::Context::default();
        let mut app = test_app("");
        // Lay out the graph tab once so the plot area has a size.
        graph_frame(&ctx, &mut app, Vec::new());
        assert!(app.plot_rect.width() > 0.0 && app.plot_rect.height() > 0.0);
        let png = app.render_png().unwrap();
        let reader = png::Decoder::new(std::io::Cursor::new(&png)).read_info().unwrap();
        assert_eq!(reader.info().width, (app.plot_rect.width().round() as u32) * 2);
        assert_eq!(reader.info().height, (app.plot_rect.height().round() as u32) * 2);
        assert!(png.len() > 8);
    }

    #[test]
    fn graph_tab_export_without_plot_area_fails() {
        let mut app = test_app("");
        assert!(app.plot_rect.size().x < 1.0);
        let err = app.render_png().unwrap_err();
        assert!(err.contains("visible plot area"));
    }
}
