//! Graph tab (3 plots, PNG export) and Solve tab (roots, integral, limit, derivative).

use eframe::egui;

use super::CalcApp;
use crate::engine;

impl CalcApp {
    pub(crate) fn graph_tab(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(4.0);
            let mut needs_sync = false;
            for (i, plot) in self.plots.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("f{}(x) = ", i + 1)).color(pal.muted));
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut plot.expr)
                            .font(egui::FontId::monospace(15.0))
                            .hint_text("sin(x) * x")
                            .desired_width(ui.available_width().min(320.0)),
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
            ui.horizontal_wrapped(|ui| {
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
                    // Success vs failure, colour + wording (not colour alone).
                    let ok = status.starts_with("Saved");
                    ui.weak(
                        egui::RichText::new(status).color(if ok { pal.good } else { pal.bad }),
                    );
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
    pub(crate) fn render_png(&mut self) -> Result<Vec<u8>, String> {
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

    pub(crate) fn solve_tab(&mut self, ui: &mut egui::Ui) {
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
                        .desired_width(ui.available_width().min(300.0)),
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
            ui.horizontal_wrapped(|ui| {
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
