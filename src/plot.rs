//! 1D function plotting with pan/zoom and cached sampling.

use crate::engine;
use eframe::egui::{Pos2, Rect, Vec2};
use std::collections::HashMap;

const SAMPLES: usize = 800;

/// Visible window in math coordinates.
#[derive(Clone, Copy)]
pub struct View {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

impl View {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x_min: -x,
            x_max: x,
            y_min: -y,
            y_max: y,
        }
    }

    pub fn aspect(&self, rect: &Rect) -> Self {
        // keep equal scale on both axes
        let xw = self.x_max - self.x_min;
        let yw = self.y_max - self.y_min;
        let rect_ar = (rect.width() / rect.height().max(1.0)) as f64;
        let math_ar = xw / yw.max(1e-12);
        if rect_ar > math_ar {
            let nyw = xw / rect_ar;
            let cy = (self.y_min + self.y_max) / 2.0;
            Self {
                y_min: cy - nyw / 2.0,
                y_max: cy + nyw / 2.0,
                ..*self
            }
        } else {
            let nxw = yw * rect_ar;
            let cx = (self.x_min + self.x_max) / 2.0;
            Self {
                x_min: cx - nxw / 2.0,
                x_max: cx + nxw / 2.0,
                ..*self
            }
        }
    }

    pub fn x_to_px(&self, rect: &Rect, x: f64) -> f32 {
        rect.left() + ((x - self.x_min) / (self.x_max - self.x_min)) as f32 * rect.width()
    }
    pub fn y_to_px(&self, rect: &Rect, y: f64) -> f32 {
        rect.bottom() - ((y - self.y_min) / (self.y_max - self.y_min)) as f32 * rect.height()
    }
    pub fn px_to_x(&self, rect: &Rect, px: f32) -> f64 {
        self.x_min + (px - rect.left()) as f64 / rect.width() as f64 * (self.x_max - self.x_min)
    }
    pub fn px_to_y(&self, rect: &Rect, py: f32) -> f64 {
        self.y_min + ((rect.bottom() - py) / rect.height()) as f64 * (self.y_max - self.y_min)
    }
}

/// Cached 1D plot of an expression in x.
pub struct Plot {
    pub expr: String,
    pub deg: bool,
    pub vars: HashMap<String, f64>,
    cache: Option<(String, bool, f64, f64, Vec<Vec<(f64, f64)>>)>,
    pub error: Option<String>,
}

impl Plot {
    pub fn new() -> Self {
        Self {
            expr: "sin(x)".into(),
            deg: false,
            vars: HashMap::new(),
            cache: None,
            error: None,
        }
    }

    /// Sample the function over [x0, x1], splitting at discontinuities.
    pub fn segments(&mut self, x0: f64, x1: f64) -> Vec<Vec<(f64, f64)>> {
        let _key = (self.expr.clone(), self.deg, x0, x1);
        if let Some((e, d, a, b, segs)) = &self.cache {
            if *e == self.expr && *d == self.deg && *a == x0 && *b == x1 {
                return segs.clone();
            }
        }
        let ast = match engine::parse(&self.expr) {
            Ok(a) => a,
            Err(err) => {
                self.error = Some(err.to_string());
                self.cache = Some((self.expr.clone(), self.deg, x0, x1, vec![]));
                return vec![];
            }
        };
        let mut segs: Vec<Vec<(f64, f64)>> = vec![Vec::new()];
        let mut prev: Option<(f64, f64)> = None;
        let h = (x1 - x0) / SAMPLES as f64;
        for i in 0..=SAMPLES {
            let x = x0 + i as f64 * h;
            let mut v = self.vars.clone();
            v.insert("x".into(), x);
            let y = match engine::eval_ast(&ast, &v, self.deg) {
                Ok(val) => val.as_num(),
                Err(_) => None,
            };
            match (y, prev) {
                (Some(y), Some((_px, py))) => {
                    // break on huge jumps (asymptotes)
                    let jump = (y - py).abs() > 4.0 * (self.y_span_estimate(x0, x1));
                    if jump {
                        segs.push(Vec::new());
                    } else {
                        segs.last_mut().unwrap().push((x, y));
                    }
                }
                (Some(y), None) => {
                    segs.last_mut().unwrap().push((x, y));
                }
                (None, Some(_)) => {
                    segs.push(Vec::new());
                }
                (None, None) => {}
            }
            if y.is_some() {
                prev = y.map(|y| (x, y));
            } else {
                prev = None;
            }
        }
        self.error = None;
        self.cache = Some((self.expr.clone(), self.deg, x0, x1, segs.clone()));
        segs
    }

    fn y_span_estimate(&self, x0: f64, x1: f64) -> f64 {
        let mut maxy = 1.0f64;
        let h = (x1 - x0) / 64.0;
        let ast = match engine::parse(&self.expr) {
            Ok(a) => a,
            Err(_) => return 1.0,
        };
        for i in 0..=64 {
            let x = x0 + i as f64 * h;
            let mut v = self.vars.clone();
            v.insert("x".into(), x);
            if let Some(y) = engine::eval_ast(&ast, &v, self.deg).ok().and_then(|v| v.as_num()) {
                maxy = maxy.max(y.abs());
            }
        }
        maxy
    }

    /// Auto-fit y range for the current x window.
    pub fn fit_y(&mut self, view: &mut View, x0: f64, x1: f64) {
        let segs = self.segments(x0, x1);
        let mut lo = f64::INFINITY;
        let mut hi = -f64::INFINITY;
        for seg in &segs {
            for (_, y) in seg {
                if y.is_finite() {
                    lo = lo.min(*y);
                    hi = hi.max(*y);
                }
            }
        }
        if lo.is_finite() && hi.is_finite() && hi > lo {
            let pad = (hi - lo) * 0.15;
            view.y_min = lo - pad;
            view.y_max = hi + pad;
        }
    }

    /// Render the plot. Returns true if the view changed (pan/zoom).
    pub fn render(&mut self, ui: &mut eframe::egui::Ui, view: &mut View, palette: &crate::theme::Palette) -> bool {
        let rect = ui.available_rect_before_wrap();
        let rect = Rect::from_min_size(rect.min, Vec2::new(rect.width().max(50.0), rect.height().max(50.0)));
        ui.allocate_rect(rect, eframe::egui::Sense::hover());
        let aspect = view.aspect(&rect);
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, palette.plot_bg);
        // grid
        let (gx, gy) = nice_step((aspect.x_max - aspect.x_min) / 8.0);
        let _ = gy;
        let step_x = gx;
        let step_y = nice_step((aspect.y_max - aspect.y_min) / 8.0).0;
        let mut gx0 = (aspect.x_min / step_x).floor() * step_x;
        while gx0 <= aspect.x_max {
            let px = aspect.x_to_px(&rect, gx0);
            painter.line_segment(
                [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())],
                eframe::egui::Stroke::new(1.0, palette.grid),
            );
            if gx0.abs() > step_x * 1e-6 {
                painter.text(
                    Pos2::new(px + 2.0, rect.bottom() - 10.0),
                    eframe::egui::Align2::LEFT_CENTER,
                    format_num_short(gx0),
                    eframe::egui::FontId::monospace(11.0),
                    palette.label,
                );
            }
            gx0 += step_x;
        }
        let mut gy0 = (aspect.y_min / step_y).floor() * step_y;
        while gy0 <= aspect.y_max {
            let py = aspect.y_to_px(&rect, gy0);
            painter.line_segment(
                [Pos2::new(rect.left(), py), Pos2::new(rect.right(), py)],
                eframe::egui::Stroke::new(1.0, palette.grid),
            );
            if gy0.abs() > step_y * 1e-6 {
                painter.text(
                    Pos2::new(rect.left() + 4.0, py - 8.0),
                    eframe::egui::Align2::LEFT_CENTER,
                    format_num_short(gy0),
                    eframe::egui::FontId::monospace(11.0),
                    palette.label,
                );
            }
            gy0 += step_y;
        }
        // axes
        painter.line_segment(
            [Pos2::new(rect.left(), aspect.y_to_px(&rect, 0.0)), Pos2::new(rect.right(), aspect.y_to_px(&rect, 0.0))],
            eframe::egui::Stroke::new(1.5, palette.axis),
        );
        painter.line_segment(
            [Pos2::new(aspect.x_to_px(&rect, 0.0), rect.top()), Pos2::new(aspect.x_to_px(&rect, 0.0), rect.bottom())],
            eframe::egui::Stroke::new(1.5, palette.axis),
        );
        // curve
        for seg in self.segments(aspect.x_min, aspect.x_max) {
            let pts: Vec<Pos2> = seg
                .iter()
                .map(|(x, y)| Pos2::new(aspect.x_to_px(&rect, *x), aspect.y_to_px(&rect, *y)))
                .collect();
            if pts.len() > 1 {
                painter.add(eframe::egui::Shape::line(
                    pts,
                    eframe::egui::Stroke::new(2.0, palette.curve),
                ));
            }
        }
        // interaction: drag to pan, scroll to zoom
        let resp = ui.interact(rect, eframe::egui::Id::unique("plot"), eframe::egui::Sense::click_and_drag());
        let mut changed = false;
        if resp.dragged() {
            let d = resp.drag_delta();
            let dx = -d.x as f64 / rect.width() as f64 * (aspect.x_max - aspect.x_min);
            let dy = d.y as f64 / rect.height() as f64 * (aspect.y_max - aspect.y_min);
            view.x_min += dx;
            view.x_max += dx;
            view.y_min += dy;
            view.y_max += dy;
            changed = true;
        }
        let scroll = ui.ctx().input(|i| i.smooth_scroll_delta());
        if resp.hovered() && scroll.y != 0.0 {
            let factor = if scroll.y > 0.0 { 0.85 } else { 1.0 / 0.85 };
            let cx = (view.x_min + view.x_max) / 2.0;
            let cy = (view.y_min + view.y_max) / 2.0;
            let hw = (view.x_max - view.x_min) / 2.0 * factor;
            let hh = (view.y_max - view.y_min) / 2.0 * factor;
            view.x_min = cx - hw;
            view.x_max = cx + hw;
            view.y_min = cy - hh;
            view.y_max = cy + hh;
            changed = true;
        }
        if changed {
            ui.ctx().request_repaint();
        }
        changed
    }
}

fn format_num_short(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e6 {
        format!("{n:.0}")
    } else {
        format!("{n:.2}")
    }
}

/// Pick a "nice" grid step (1, 2, or 5 * 10^k).
fn nice_step(raw: f64) -> (f64, f64) {
    let mag = 10f64.powf(raw.abs().log10().floor());
    let n = raw / mag;
    let s = if n < 1.5 { 1.0 } else if n < 3.5 { 2.0 } else if n < 7.5 { 5.0 } else { 10.0 };
    let step = s * mag;
    (step, step)
}
