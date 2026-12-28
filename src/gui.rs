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
    // graph tab
    plot: crate::plot::Plot,
    view: crate::plot::View,
    auto_fit: bool,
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
            .and_then(|s| eframe::get_value(s, "theme"))
            .unwrap_or(Theme::Dark);
        let mut calc = Calc::new();
        calc.assign("pi", std::f64::consts::PI);
        calc.assign("e", std::f64::consts::E);
        let ctx = cc.egui_ctx;
        let mut style = ctx.style().clone();
        theme.apply(&mut style);
        style.spacing.interact_size = egui::vec2(44.0, 36.0);
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        ctx.set_style(style);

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
            plot: crate::plot::Plot::new(),
            view: crate::plot::View::new(10.0, 10.0),
            auto_fit: true,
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

    fn insert(&mut self, s: &str) {
        self.expr.push_str(s);
    }

    fn backspace(&mut self) {
        if let Some(prefix) = FUNC_PREFIXES.iter().find(|f| self.expr.ends_with(**f)) {
            self.expr.truncate(self.expr.len() - prefix.len());
        } else {
            self.expr.pop();
        }
    }

    fn clear(&mut self) {
        self.expr.clear();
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
            Err(e) => {
                self.expr = format!("error: {e}");
            }
        }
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
        let mut style = ctx.style().clone();
        self.theme.apply(&mut style);
        style.spacing.interact_size = egui::vec2(44.0, 36.0);
        style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        ctx.set_style(style);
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
                    if ui
                        .add_sized(
                            egui::vec2(110.0, 24.0),
                            egui::ComboBox::from_label("").selected_text(self.theme.name()),
                        )
                        .opened
                    {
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
                    }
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
        eframe::set_value(storage, "theme", &self.theme);
    }
}

impl CalcApp {
    fn calc_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        let live: Option<Result<engine::Value, CalcError>> = if self.expr.trim().is_empty() {
            None
        } else {
            Some(self.calc.eval(self.expr.trim()))
        };

        egui::SidePanel::right("side")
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
                            if ui.button(format!("{expr} = {result}")).clicked() {
                                self.insert(&result);
                            }
                        }
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.heading(egui::RichText::new("Variables").color(pal.text));
                ui.separator();

                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.var_name).desired_width(80.0));
                    ui.label("=");
                    ui.text_edit_singleline(&mut self.var_expr);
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
                        if ui.button(format!("{name} = {value_str}")).clicked() {
                            self.insert(&name);
                        }
                        if ui.small_button("×").clicked() {
                            self.calc.remove_var(&name);
                        }
                    });
                }
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.set_min_size(egui::vec2(380.0, 420.0));
            ui.add_space(4.0);

            let expr_response = ui.add_sized(
                egui::vec2(ui.available_width(), 44.0),
                egui::TextEdit::singleline(&mut self.expr)
                    .font(egui::FontId::monospace(18.0))
                    .hint_text("2 + 3 * 4  ·  [[1,2],[3,4]]  ·  5!"),
            );
            if self.focus_expr {
                expr_response.request_focus();
                self.focus_expr = false;
            }
            if expr_response.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
                self.equals();
            }

            match &live {
                None => {
                    ui.weak("Result appears as you type. Press Enter to continue with it.");
                }
                Some(Ok(v)) => {
                    ui.strong(
                        egui::RichText::new(format!("= {}", engine::format_value(v)))
                            .size(22.0)
                            .color(pal.good),
                    );
                }
                Some(Err(e)) => {
                    ui.weak(egui::RichText::new(e.to_string()).color(pal.bad));
                }
            }

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for f in [
                    "sqrt", "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh",
                    "log", "ln", "exp", "abs", "floor", "ceil", "round", "gamma", "pow", "min",
                    "max", "gcd", "comb",
                ] {
                    if ui.button(egui::RichText::new(f).color(pal.accent)).clicked() {
                        self.insert(f);
                        self.insert("(");
                        expr_response.request_focus();
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                for c in ["pi", "e", "ans"] {
                    if ui.button(egui::RichText::new(c).color(pal.gold)).clicked() {
                        self.insert(c);
                        expr_response.request_focus();
                    }
                }
            });

            ui.add_space(4.0);
            let key = |ui: &mut egui::Ui, app: &mut CalcApp, label: &str, color: egui::Color32, act: &str| {
                if ui
                    .add_sized(
                        egui::vec2(52.0, 40.0),
                        egui::Button::new(egui::RichText::new(label).color(color)),
                    )
                    .clicked()
                {
                    match act {
                        "back" => app.backspace(),
                        "clear" => app.clear(),
                        _ => app.insert(act),
                    }
                    expr_response.request_focus();
                }
            };
            for row in [
                [("7", "7"), ("8", "8"), ("9", "9"), ("÷", "/"), ("⌫", "back")],
                [("4", "4"), ("5", "5"), ("6", "6"), ("×", "*"), ("^", "^")],
                [("1", "1"), ("2", "2"), ("3", "3"), ("−", "-"), ("!", "!")],
                [("0", "0"), (".", "."), ("(", "("), (")", ")"), ("C", "clear")],
            ] {
                ui.horizontal(|ui| {
                    for &(label, act) in &row {
                        let color = if matches!(act, "/" | "*" | "^" | "-" | "!") {
                            pal.accent
                        } else if matches!(act, "(" | ")") {
                            pal.gold
                        } else if act == "back" || act == "clear" {
                            pal.bad
                        } else {
                            pal.good
                        };
                        key(ui, self, label, color, act);
                    }
                });
            }

            ui.add_space(4.0);
            if ui
                .add_sized(
                    egui::vec2(ui.available_width(), 48.0),
                    egui::Button::new(egui::RichText::new("＝").size(20.0).color(pal.good)),
                )
                .clicked()
            {
                self.equals();
            }
        });
    }
}

impl CalcApp {
    fn graph_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("f(x) =").color(pal.muted));
                let resp = ui.add_sized(
                    egui::vec2(320.0, 32.0),
                    egui::TextEdit::singleline(&mut self.plot.expr)
                        .font(egui::FontId::monospace(15.0))
                        .hint_text("sin(x) * x"),
                );
                if resp.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.plot.rebuild(&self.calc.vars, self.calc.deg_mode);
                }
                if ui.button("Plot").clicked() {
                    self.plot.rebuild(&self.calc.vars, self.calc.deg_mode);
                }
                if ui.button("Fit").clicked() {
                    self.auto_fit = true;
                    self.plot.rebuild(&self.calc.vars, self.calc.deg_mode);
                }
                if ui.button("Reset").clicked() {
                    self.view = crate::plot::View::new(10.0, 10.0);
                    self.auto_fit = true;
                    self.plot.rebuild(&self.calc.vars, self.calc.deg_mode);
                }
                ui.checkbox(&mut self.auto_fit, "auto-fit y");
                if let Some(err) = &self.plot.error {
                    ui.weak(egui::RichText::new(err).color(pal.bad));
                }
            });
            ui.horizontal(|ui| {
                ui.weak(
                    egui::RichText::new(
                        "drag: pan · wheel: zoom · double-click: zoom in · shift+double-click: zoom out",
                    )
                    .color(pal.muted),
                );
            });

            let mut view = self.view;
            if self.auto_fit {
                if let Some((lo, hi)) = self.plot.fit_y(&view) {
                    view.y_center = (lo + hi) / 2.0;
                    view.y_half = ((hi - lo) / 2.0).max(1e-9);
                }
            }
            let (w, h) = ui.available_size().map(|v| v as usize).max(egui::vec2(10, 10));
            let image = self.plot.render(&view, w, h, &pal);
            let img = egui::ColorImage::from_rgba_u8(&image);
            let resp = ui.add(
                egui::Image::from_color_image(img).max_size(egui::vec2(w as f32, h as f32)),
            );
            // pan (drag) and zoom (wheel / double-click)
            if resp.interact() {
                let delta = ui.ctx().input(|i| i.pointer.delta());
                let scale_x = view.x_half / (w / 2.0);
                let scale_y = view.y_half / (h / 2.0);
                view.x_center -= delta.x as f64 * scale_x;
                view.y_center += delta.y as f64 * scale_y;
            }
            let scroll = ui.ctx().input(|i| i.raw_scroll());
            let dbl = ui.ctx().input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
            if scroll.y.abs() > 0.01 {
                let factor = if scroll.y > 0.0 { 0.9 } else { 1.1 };
                view.x_half *= factor;
                view.y_half *= factor;
            }
            if dbl {
                view.x_half *= 0.5;
                view.y_half *= 0.5;
            }
            self.view = view;
        });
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
                        .clamp_range(-1e6..=1e6),
                );
                ui.label("to");
                ui.add(
                    egui::DragValue::new(&mut self.solve_b)
                        .prefix("b =")
                        .clamp_range(-1e6..=1e6),
                );
            });
            ui.horizontal(|ui| {
                if ui.button("Find roots").clicked() {
                    self.solve_result = Some(match crate::calc::solve_expr(
                        &self.solve_expr,
                        self.solve_a,
                        self.solve_b,
                        &self.calc.vars,
                        self.calc.deg_mode,
                    ) {
                        Ok(r) => format!("roots: {r}"),
                        Err(e) => format!("error: {e}"),
                    });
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
                        .clamp_range(10..=2000)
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
                    let img = egui::ColorImage::from_rgba_u8(&f.pixels);
                    ui.add(
                        egui::Image::from_color_image(img)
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
                let (cr, ci) = match parse_complex(&self.fractal_c) {
                    Some(c) => c,
                    None => {
                        self.fractal_err = Some("c must look like -0.7 + 0.27i".into());
                        return;
                    }
                };
                Some(crate::field::julia(w, h, x_min, y_min, x_max, y_max, cr, ci, self.fractal_iter))
            }
            FractalKind::Heatmap => match crate::field::heatmap(
                w, h, x_min, y_min, x_max, y_max, &self.fractal_expr, &vars, deg,
            ) {
                (f, Some(e)) => {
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

/// Parse a complex literal like "-0.7 + 0.27i" or "0.3".
fn parse_complex(s: &str) -> Option<(f64, f64)> {
    let s = s.trim().replace(" ", "");
    let (re, im) = if let Some(idx) = s.find('i') {
        let (re, im) = s.split_at(idx);
        (re, im.trim_start_matches('i'))
    } else {
        (s, "0")
    };
    let re: f64 = re.parse().ok()?;
    let im: f64 = im.parse().ok()?;
    Some((re, im))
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
