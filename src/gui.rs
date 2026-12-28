//! GUI front-end built on egui/eframe 0.38.
//!
//! Launch with `calculator` (no arguments), or call [`run`].

use eframe::egui;

use crate::engine::{self, CalcError};
use crate::Calc;

/// Maximum number of history entries to keep.
const MAX_HISTORY: usize = 100;

/// Palette.
const ACCENT: egui::Color32 = egui::Color32::from_rgb(122, 162, 255);
const GOOD: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);
const BAD: egui::Color32 = egui::Color32::from_rgb(240, 130, 130);
const GOLD: egui::Color32 = egui::Color32::from_rgb(232, 190, 110);

/// Function prefixes that get a "smart backspace" (one press removes `name(`).
const FUNC_PREFIXES: &[&str] = &[
    "sqrt(", "sin(", "cos(", "tan(", "asin(", "acos(", "atan(", "log(", "ln(", "exp(", "abs(",
    "floor(", "ceil(", "round(", "sign(", "pow(", "min(", "max(",
];

struct CalcApp {
    calc: Calc,
    expr: String,
    history: Vec<(String, String)>, // (expression, result), newest first
    var_name: String,
    var_expr: String,
    var_error: Option<String>,
    /// Focus the expression field on the first frame.
    focus_expr: bool,
}

impl CalcApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // Dark theme + chunky buttons.
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|style| {
            style.spacing.interact_size = egui::vec2(44.0, 36.0);
            style.spacing.item_spacing = egui::vec2(6.0, 6.0);
        });

        CalcApp {
            calc: Calc::new(),
            expr: String::new(),
            history: Vec::new(),
            var_name: String::new(),
            var_expr: String::new(),
            var_error: None,
            focus_expr: true,
        }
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
        if let Ok(v) = self.calc.eval(&trimmed) {
            let result = engine::format_num(v);
            self.calc.assign("ans", v);
            self.history.insert(0, (trimmed, result.clone()));
            self.history.truncate(MAX_HISTORY);
            self.expr = result;
        }
        // On error the live display already shows the message.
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
                self.calc.assign(&name, v);
                self.var_error = None;
                self.var_name.clear();
                self.var_expr.clear();
            }
            Err(e) => self.var_error = Some(e.to_string()),
        }
    }
}

impl eframe::App for CalcApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Live evaluation for the display.
        let live: Option<Result<f64, CalcError>> = if self.expr.trim().is_empty() {
            None
        } else {
            Some(self.calc.eval(self.expr.trim()))
        };

        egui::Panel::top("top").show(ui, |ui| {
            top_bar(ui, &mut self.calc);
        });
        side_panel(ui, self);
        central(ui, self, &live);
    }
}

// ============================ Panels ============================

fn top_bar(ui: &mut egui::Ui, calc: &mut Calc) {
    ui.horizontal(|ui| {
        ui.heading(egui::RichText::new("Calculator").color(ACCENT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.radio_value(&mut calc.deg_mode, true, "DEG");
            ui.radio_value(&mut calc.deg_mode, false, "RAD");
        });
    });
}

fn side_panel(ui: &mut egui::Ui, app: &mut CalcApp) {
    egui::Panel::right("side")
        .resizable(false)
        .min_size(230.0)
        .max_size(420.0)
        .show(ui, |ui| {
            ui.add_space(4.0);

            // ---- History ----
            ui.heading("History");
            ui.separator();
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                if app.history.is_empty() {
                    ui.weak("No calculations yet.");
                }
                let items: Vec<(String, String)> = app.history.iter().cloned().collect();
                for (expr, result) in items {
                    if ui.button(format!("{expr} = {result}")).clicked() {
                        app.insert(&result);
                    }
                }
            });

            ui.add_space(4.0);
            ui.separator();

            // ---- Variables ----
            ui.heading("Variables");
            ui.separator();

            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut app.var_name).desired_width(80.0));
                ui.label("=");
                ui.text_edit_singleline(&mut app.var_expr);
                if ui.button("Set").clicked() {
                    app.set_var();
                }
            });
            if let Some(err) = &app.var_error {
                ui.weak(egui::RichText::new(err).color(BAD));
            }

            let mut names: Vec<String> = app.calc.vars.keys().cloned().collect();
            names.sort();
            for name in names {
                let value = app.calc.vars[&name];
                let value_str = engine::format_num(value);
                ui.horizontal(|ui| {
                    if ui.button(format!("{name} = {value_str}")).clicked() {
                        app.insert(&name);
                    }
                    if ui.small_button("×").clicked() {
                        app.calc.remove_var(&name);
                    }
                });
            }
        });
}

fn central(ui: &mut egui::Ui, app: &mut CalcApp, live: &Option<Result<f64, CalcError>>) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.set_min_size(egui::vec2(380.0, 420.0));
        ui.add_space(4.0);

        // ---- Expression input ----
        let expr_response = ui.add_sized(
            egui::vec2(ui.available_width(), 44.0),
            egui::TextEdit::singleline(&mut app.expr)
                .font(egui::FontId::monospace(18.0))
                .hint_text("2 + 3 * 4"),
        );
        if app.focus_expr {
            expr_response.request_focus();
            app.focus_expr = false;
        }
        if expr_response.lost_focus() && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
            app.equals();
        }

        // ---- Live result / error display ----
        match live {
            None => {
                ui.weak("Result appears as you type. Press Enter to continue with it.");
            }
            Some(Ok(v)) => {
                ui.strong(
                    egui::RichText::new(format!("= {}", engine::format_num(*v)))
                        .size(22.0)
                        .color(GOOD),
                );
            }
            Some(Err(e)) => {
                ui.weak(egui::RichText::new(e.to_string()).color(BAD));
            }
        }

        ui.add_space(4.0);

        // ---- Function buttons ----
        ui.horizontal_wrapped(|ui| {
            for f in [
                "sqrt", "sin", "cos", "tan", "asin", "acos", "atan", "log", "ln", "exp", "abs",
                "floor", "ceil", "round", "pow", "min", "max",
            ] {
                if ui.button(egui::RichText::new(f).color(ACCENT)).clicked() {
                    app.insert(f);
                    app.insert("(");
                    expr_response.request_focus();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for c in ["pi", "e", "ans"] {
                if ui.button(egui::RichText::new(c).color(GOLD)).clicked() {
                    app.insert(c);
                    expr_response.request_focus();
                }
            }
        });

        ui.add_space(4.0);

        // ---- Number pad ----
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
            [("1", "1"), ("2", "2"), ("3", "3"), ("−", "-"), ("%", "%")],
            [("0", "0"), (".", "."), ("(", "("), (")", ")"), ("C", "clear")],
        ] {
            ui.horizontal(|ui| {
                for &(label, act) in &row {
                    let color = if matches!(act, "/" | "*" | "^" | "-" | "%") {
                        ACCENT
                    } else if matches!(act, "(" | ")") {
                        GOLD
                    } else if act == "back" || act == "clear" {
                        BAD
                    } else {
                        GOOD
                    };
                    key(ui, app, label, color, act);
                }
            });
        }

        ui.add_space(4.0);

        // ---- Equals ----
        if ui
            .add_sized(
                egui::vec2(ui.available_width(), 48.0),
                egui::Button::new(egui::RichText::new("＝").size(20.0).color(GOOD)),
            )
            .clicked()
        {
            app.equals();
        }
    });
}

// ============================ Entry point ============================

/// Run the GUI (blocking).
pub fn run() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Calculator")
            .with_inner_size(egui::vec2(860.0, 560.0)),
        ..Default::default()
    };
    eframe::run_native("Calculator", options, Box::new(|cc| Ok(Box::new(CalcApp::new(cc)))))
}
