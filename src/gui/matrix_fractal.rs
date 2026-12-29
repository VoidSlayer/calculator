//! Matrix tab and Fractal tab (Mandelbrot / Julia / heatmap).

use eframe::egui;

use super::{CalcApp, FractalKind};
use crate::engine;

impl CalcApp {
    pub(crate) fn matrix_tab(&mut self, ui: &mut egui::Ui) {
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
                        .desired_width(ui.available_width().min(280.0)),
                );
            });
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("B =").color(pal.muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.mat_b)
                        .font(egui::FontId::monospace(15.0))
                        .desired_width(ui.available_width().min(280.0)),
                );
            });
            ui.horizontal_wrapped(|ui| {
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

    pub(crate) fn fractal_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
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
                // The one primary action on this screen.
                let sel = ui.visuals().selection;
                let render = egui::Button::new(
                    egui::RichText::new("Render").color(sel.stroke.color),
                )
                .fill(sel.bg_fill);
                if ui.add(render).clicked() {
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
