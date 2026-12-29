//! GUI front-end built on egui/eframe 0.38.
//!
//! Tabs: Calc, Graph, Solve, Matrix, Fractal. Themes: Dark, Vaporwave,
//! AMOLED, Light (persisted via eframe storage).

use eframe::egui;

use crate::engine;
use crate::theme::{Palette, Theme};
use crate::Calc;

mod calc_tab;
mod graph_solve;
mod matrix_fractal;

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
            (Some(p), true) => p.saturating_sub(1),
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
            self.var_error = Some(
                "Names start with a letter or _, then letters/digits/_".into(),
            );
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
                    self.var_error = Some("The value must be a number".into());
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
        self.show(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("theme", self.theme.as_u8().to_string());
    }
}

impl CalcApp {
    /// Draw the top bar and the active tab.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::Panel::top("top").show(ui, |ui| {
            // One wrapping row: everything flows left-to-right and wraps to a
            // second line instead of clipping when the window is narrow.
            ui.horizontal_wrapped(|ui| {
                ui.heading(egui::RichText::new("calculator").color(pal.accent));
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
                ui.radio_value(&mut self.calc.deg_mode, true, "DEG");
                ui.radio_value(&mut self.calc.deg_mode, false, "RAD");
                // The label doubles as the combo box's accessible name.
                egui::ComboBox::from_label("Theme")
                    .selected_text(self.theme.name())
                    .width(92.0)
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
        match self.tab {
            Tab::Calc => self.calc_tab(ui),
            Tab::Graph => self.graph_tab(ui),
            Tab::Solve => self.solve_tab(ui),
            Tab::Matrix => self.matrix_tab(ui),
            Tab::Fractal => self.fractal_tab(ui),
        }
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

    /// Render the calc tab (with a live result) to a PNG for visual review.
    /// Writes `target/screenshot_calc.png`.
    #[test]
    fn screenshot_calc_tab() {
        use crate::export::{encode_png, font_atlas, rasterize};
        let ctx = egui::Context::default();
        // Apply the theme to the context so the screenshot reflects it.
        {
            let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
            Theme::Dark.apply(&mut style);
            style.spacing.interact_size = egui::vec2(44.0, 36.0);
            style.spacing.item_spacing = egui::vec2(6.0, 6.0);
            ctx.set_style_of(egui::Theme::Dark, style);
        }
        let mut app = test_app("2^10");
        let (w, h) = (820, 640);
        let scale = 2.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(w as f32, h as f32),
                )),
                events: Vec::new(),
                ..Default::default()
            },
            |ui| app.calc_tab(ui),
        );
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        let font = font_atlas(&out.textures_delta);
        let (pw, ph) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
        let rgba = rasterize(&prims, pw, ph, scale as f64, font);
        out.textures_delta.clear();
        let png = encode_png(pw, ph, &rgba).unwrap();
        std::fs::write("target/screenshot_calc.png", png).unwrap();
    }

    /// Render the full app (top bar + active tab) at the smallest supported
    /// window size, in both themes, for visual review. Writes
    /// `target/screenshot_full-{theme}.png`.
    #[test]
    fn screenshot_full_app() {
        use crate::export::{encode_png, font_atlas, rasterize};
        for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
            let ctx = egui::Context::default();
            {
                let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
                theme.apply(&mut style);
                style.spacing.interact_size = egui::vec2(44.0, 36.0);
                style.spacing.item_spacing = egui::vec2(6.0, 6.0);
                ctx.set_style_of(egui::Theme::Dark, style);
            }
            let mut app = test_app("2^10");
            app.theme = theme;
            let (w, h) = (680, 620); // near the smallest supported window
            let scale = 2.0;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::pos2(0.0, 0.0),
                        egui::vec2(w as f32, h as f32),
                    )),
                    events: Vec::new(),
                    ..Default::default()
                },
                |ui| app.show(ui),
            );
            // Nothing may be clipped: every shape's visual bounds must fit the window.
            let mut max_r = 0.0f32;
            let mut max_b = 0.0f32;
            for s in &out.shapes {
                let r = s.shape.visual_bounding_rect();
                max_r = max_r.max(r.right());
                max_b = max_b.max(r.bottom());
            }
            assert!(
                max_r <= w as f32 + 1.0 && max_b <= h as f32 + 1.0,
                "[{}] content clipped: max_right={max_r}, max_bottom={max_b}, window={w}x{h}",
                name
            );
            let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
            let font = font_atlas(&out.textures_delta);
            let (pw, ph) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
            let rgba = rasterize(&prims, pw, ph, scale as f64, font);
            out.textures_delta.clear();
            let png = encode_png(pw, ph, &rgba).unwrap();
            let path = std::path::Path::new("target").join(format!("screenshot_full-{name}.png"));
            std::fs::write(&path, png).unwrap();
        }
    }

    /// At a narrow window the top bar must wrap (grow taller) rather than
    /// clip. Renders at 420px wide and asserts no shape is clipped, then
    /// reports the top-bar height (rows of the top panel).
    #[test]
    fn top_bar_wraps_at_narrow_width() {
        let ctx = egui::Context::default();
        {
            let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
            Theme::Dark.apply(&mut style);
            style.spacing.interact_size = egui::vec2(44.0, 36.0);
            style.spacing.item_spacing = egui::vec2(6.0, 6.0);
            ctx.set_style_of(egui::Theme::Dark, style);
        }
        let mut app = test_app("2^10");
        // 400px is just above the app's minimum width (~396px, set by
        // calc_tab's set_min_size). At this width the top bar's content is too
        // wide for one line, so it must wrap rather than clip.
        let (w, h) = (400, 620);
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(w as f32, h as f32),
                )),
                events: Vec::new(),
                ..Default::default()
            },
            |ui| app.show(ui),
        );
        // No clipping: every shape fits the window.
        let mut max_r = 0.0f32;
        for s in &out.shapes {
            max_r = max_r.max(s.shape.visual_bounding_rect().right());
        }
        assert!(
            max_r <= w as f32 + 1.0,
            "top bar clipped at narrow width: max_right={max_r}, w={w}"
        );
        // Measure the top panel's height via its full-width background rect.
        // A wrapped (multi-line) bar is taller than a single line (~40px).
        let mut top_bar_bottom = 0.0f32;
        for s in &out.shapes {
            if let egui::epaint::Shape::Rect(r) = &s.shape {
                if r.rect.top() <= 1.0 && r.rect.width() >= w as f32 * 0.9 {
                    top_bar_bottom = top_bar_bottom.max(r.rect.bottom());
                }
            }
        }
        out.textures_delta.clear();
        assert!(
            top_bar_bottom > 55.0,
            "expected wrapped (multi-line) top bar, got height={top_bar_bottom}px"
        );
    }

    /// Render the full app (dark theme, smallest window) and print an ASCII map
    /// so the layout can be reviewed without a display. cell=8.
    #[test]
    fn ascii_full_app() {
        use crate::export::{font_atlas, rasterize};
        let ctx = egui::Context::default();
        {
            let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
            Theme::Dark.apply(&mut style);
            style.spacing.interact_size = egui::vec2(44.0, 36.0);
            style.spacing.item_spacing = egui::vec2(6.0, 6.0);
            ctx.set_style_of(egui::Theme::Dark, style);
        }
        let mut app = test_app("2^10");
        let (w, h) = (680, 620);
        let scale = 2.0;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(w as f32, h as f32),
                )),
                events: Vec::new(),
                ..Default::default()
            },
            |ui| app.show(ui),
        );
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        let font = font_atlas(&out.textures_delta);
        let (pw, ph) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
        let rgba = rasterize(&prims, pw, ph, scale as f64, font);
        out.textures_delta.clear();
        let (pw, ph) = (pw as usize, ph as usize);
        let cell = 8usize;
        let cols = pw / cell;
        let rows = ph / cell;
        eprintln!("full app {}x{} (cell=8): space=bg . =panel # =text G=green A=accent b=btn |=border", cols, rows);
        for r in 0..rows {
            let mut line = String::new();
            for c in 0..cols {
                let x = c * cell + cell / 2;
                let y = r * cell + cell / 2;
                let i = (y * pw + x) * 4;
                let (cr, cg, cb) = (rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32);
                let ch = if cr < 12 && cg < 12 && cb < 12 {
                    ' '
                } else if cr > 170 && cg > 170 && cb > 170 {
                    '#'
                } else if cg > cr + 25 && cg > cb + 5 {
                    'G'
                } else if cr > 150 && cb > 120 && cg < cr {
                    'A'
                } else if cr > 45 && cr < 75 && cg > 48 && cb > 60 {
                    'b'
                } else if cr > 45 && cr < 70 && cg > 48 && cg < 70 && cb > 60 {
                    '|'
                } else {
                    '.'
                };
                line.push(ch);
            }
            eprintln!("{}", line);
        }
    }

    /// Decode the calc screenshot and print an ASCII color map for review.
    #[test]
    fn analyze_screenshot() {
        let data = std::fs::read("target/screenshot_calc.png").unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(&data)).read_info().unwrap();
        let (w, h) = (reader.info().width as usize, reader.info().height as usize);
        let mut px = vec![0u8; w * h * 4];
        reader.next_frame(&mut px).unwrap();
        let px = &px;
        let pal: [((u8, u8, u8), char); 15] = [
            ((22, 24, 30), ' '),
            ((28, 31, 38), '.'),
            ((34, 37, 46), 'i'),
            ((40, 44, 54), 'b'),
            ((42, 46, 58), 'g'),
            ((52, 56, 68), '|'),
            ((96, 102, 124), 'x'),
            ((140, 145, 160), '-'),
            ((150, 155, 170), 'l'),
            ((228, 230, 236), '#'),
            ((86, 156, 255), 'A'),
            ((120, 200, 255), 'a'),
            ((80, 200, 130), 'G'),
            ((255, 100, 100), 'B'),
            ((240, 190, 90), 'Y'),
        ];
        // Count pixels near each palette color and report bounding boxes for
        // the distinctive ones (green result text, muted keyboard hint, line border).
        let mut counts: std::collections::HashMap<char, usize> = std::collections::HashMap::new();
        let mut bbox: std::collections::HashMap<char, (usize, usize, usize, usize)> =
            std::collections::HashMap::new();
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let (cr, cg, cb) = (px[i] as i32, px[i + 1] as i32, px[i + 2] as i32);
                let mut best: (i32, char) = (i32::MAX, '?');
                for ((pr, pg, pb), ch) in pal {
                    let d = (cr - pr as i32).pow(2) + (cg - pg as i32).pow(2) + (cb - pb as i32).pow(2);
                    if d < best.0 {
                        best = (d, ch);
                    }
                }
                let (_, ch) = best;
                *counts.entry(ch).or_insert(0) += 1;
                match bbox.get_mut(&ch) {
                    Some((x0, y0, x1, y1)) => {
                        *x0 = (*x0).min(x);
                        *y0 = (*y0).min(y);
                        *x1 = (*x1).max(x);
                        *y1 = (*y1).max(y);
                    }
                    None => {
                        bbox.insert(ch, (x, y, x, y));
                    }
                }
            }
        }
        eprintln!("screenshot {}x{}", w, h);
        for ch in [' ', '.', 'i', 'b', 'g', '|', 'x', '-', 'l', '#', 'A', 'a', 'G', 'B', 'Y'] {
            if let Some(&n) = counts.get(&ch) {
                if let Some(&(x0, y0, x1, y1)) = bbox.get(&ch) {
                    eprintln!(
                        "  {:?}: {:>7} px   bbox x[{}..{}] y[{}..{}]",
                        ch, n, x0, x1, y0, y1
                    );
                }
            }
        }
        // ASCII render: ' ' = bg/black, '.' = panel, '#' = light text, 'G' green,
        // 'A' accent, 'b' button, '|' border. cell=8.
        let cell = 8usize;
        let cols = w / cell;
        let rows = h / cell;
        eprintln!("\n{}x{} grid (cell=8): space=bg . =panel # =text G=green A=accent b=btn |=border", cols, rows);
        for r in 0..rows {
            let mut line = String::new();
            for c in 0..cols {
                let x = c * cell + cell / 2;
                let y = r * cell + cell / 2;
                let i = (y * w + x) * 4;
                let (cr, cg, cb) = (px[i] as i32, px[i + 1] as i32, px[i + 2] as i32);
                let ch = if cr < 12 && cg < 12 && cb < 12 {
                    ' '
                } else if cr > 170 && cg > 170 && cb > 170 {
                    '#'
                } else if cg > cr + 25 && cg > cb + 5 {
                    'G'
                } else if cr > 150 && cb > 120 && cg < cr {
                    'A'
                } else if cr > 45 && cr < 75 && cg > 48 && cb > 60 {
                    'b'
                } else if cr > 45 && cr < 70 && cg > 48 && cg < 70 && cb > 60 {
                    '|'
                } else {
                    '.'
                };
                line.push(ch);
            }
            eprintln!("{}", line);
        }
    }
}
