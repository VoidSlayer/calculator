//! 1D function plotting with pan/zoom and cached sampling.

use crate::engine;
use eframe::egui::{Pos2, Rect};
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

    /// The x and y windows map independently onto the rect (no forced
    /// equal scaling), so the x range the user set is always shown as-is
    /// and auto-fit y actually fits the curve to the plot height.
    pub fn aspect(&self, _rect: &Rect) -> Self {
        *self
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

/// Cached sample of an expression over a range.
struct PlotCache {
    expr: String,
    deg: bool,
    x0: f64,
    x1: f64,
    segs: Vec<Vec<(f64, f64)>>,
}

/// Cached 1D plot of an expression in x.
pub struct Plot {
    pub expr: String,
    pub deg: bool,
    pub vars: HashMap<String, f64>,
    cache: Option<PlotCache>,
    pub error: Option<String>,
}

impl Default for Plot {
    fn default() -> Self {
        Self::new()
    }
}

impl Plot {
    /// A plot with the default example expression.
    pub fn new() -> Self {
        Self::with_expr("sin(x)")
    }

    /// A plot with no expression: draws nothing, shows no error.
    pub fn empty() -> Self {
        Self::with_expr("")
    }

    pub fn with_expr(expr: impl Into<String>) -> Self {
        Self {
            expr: expr.into(),
            deg: false,
            vars: HashMap::new(),
            cache: None,
            error: None,
        }
    }

    /// Sample the function over [x0, x1], splitting at discontinuities.
    pub fn segments(&mut self, x0: f64, x1: f64) -> Vec<Vec<(f64, f64)>> {
        if self.expr.trim().is_empty() {
            // No expression: nothing to draw, no error to show.
            self.error = None;
            return Vec::new();
        }
        if let Some(c) = &self.cache
            && c.expr == self.expr
            && c.deg == self.deg
            && c.x0 == x0
            && c.x1 == x1
        {
            return c.segs.clone();
        }
        let ast = match engine::parse(&self.expr) {
            Ok(a) => a,
            Err(err) => {
                self.error = Some(err.to_string());
                self.cache = Some(PlotCache {
                    expr: self.expr.clone(),
                    deg: self.deg,
                    x0,
                    x1,
                    segs: vec![],
                });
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
        self.cache = Some(PlotCache {
            expr: self.expr.clone(),
            deg: self.deg,
            x0,
            x1,
            segs: segs.clone(),
        });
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

    /// Draw this curve (in `color`) into `rect`. The frame (grid/axes)
    /// must already have been drawn with [`draw_frame`].
    pub fn draw_curve(&mut self, painter: &eframe::egui::Painter, view: &View, rect: &Rect, color: eframe::egui::Color32) {
        let painter = painter.with_clip_rect(*rect);
        for seg in self.segments(view.x_min, view.x_max) {
            let pts: Vec<Pos2> = seg
                .iter()
                .map(|(x, y)| Pos2::new(view.x_to_px(rect, *x), view.y_to_px(rect, *y)))
                .collect();
            if pts.len() > 1 {
                painter.add(eframe::egui::Shape::line(
                    pts,
                    eframe::egui::Stroke::new(2.0, color),
                ));
            }
        }
    }
}

/// Result of one frame of user interaction with the plot area.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Interaction {
    /// The user dragged the view (panning).
    pub panned: bool,
    /// The view changed (pan or zoom).
    pub changed: bool,
}

/// Auto-fit the y range of `view` to the union of all curves over `[x0, x1]`.
pub fn fit_y_all(plots: &mut [Plot], view: &mut View, x0: f64, x1: f64) {
    let mut lo = f64::INFINITY;
    let mut hi = -f64::INFINITY;
    for plot in plots.iter_mut() {
        for seg in plot.segments(x0, x1) {
            for (_, y) in &seg {
                if y.is_finite() {
                    lo = lo.min(*y);
                    hi = hi.max(*y);
                }
            }
        }
    }
    if lo.is_finite() && hi.is_finite() && hi > lo {
        let pad = (hi - lo) * 0.15;
        view.y_min = lo - pad;
        view.y_max = hi + pad;
    }
}

/// Draw the plot background, grid and axes into `rect`.
pub fn draw_frame(painter: &eframe::egui::Painter, view: &View, rect: &Rect, palette: &crate::theme::Palette) {
    let painter = painter.with_clip_rect(*rect);
    painter.rect_filled(*rect, 0.0, palette.plot_bg);
    // grid
    let step_x = nice_step((view.x_max - view.x_min) / 8.0).0;
    let step_y = nice_step((view.y_max - view.y_min) / 8.0).0;
    let mut gx0 = (view.x_min / step_x).floor() * step_x;
    while gx0 <= view.x_max {
        let px = view.x_to_px(rect, gx0);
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
    let mut gy0 = (view.y_min / step_y).floor() * step_y;
    while gy0 <= view.y_max {
        let py = view.y_to_px(rect, gy0);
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
        [Pos2::new(rect.left(), view.y_to_px(rect, 0.0)), Pos2::new(rect.right(), view.y_to_px(rect, 0.0))],
        eframe::egui::Stroke::new(1.5, palette.axis),
    );
    painter.line_segment(
        [Pos2::new(view.x_to_px(rect, 0.0), rect.top()), Pos2::new(view.x_to_px(rect, 0.0), rect.bottom())],
        eframe::egui::Stroke::new(1.5, palette.axis),
    );
}

/// Apply one frame of user interaction (drag to pan, scroll to zoom) to `view`.
pub fn apply_interaction(ui: &mut eframe::egui::Ui, rect: &Rect, view: &mut View) -> Interaction {
    let resp = ui.interact(*rect, eframe::egui::Id::unique("plot"), eframe::egui::Sense::click_and_drag());
    let mut inter = Interaction::default();
    if resp.dragged() {
        let d = resp.drag_delta();
        let dx = -d.x as f64 / rect.width() as f64 * (view.x_max - view.x_min);
        let dy = d.y as f64 / rect.height() as f64 * (view.y_max - view.y_min);
        view.x_min += dx;
        view.x_max += dx;
        view.y_min += dy;
        view.y_max += dy;
        inter.panned = true;
        inter.changed = true;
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
        inter.changed = true;
    }
    if inter.changed {
        ui.ctx().request_repaint();
    }
    inter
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_plot_has_no_segments_or_error() {
        let mut p = Plot::empty();
        let segs = p.segments(-10.0, 10.0);
        assert!(segs.is_empty());
        assert!(p.error.is_none());
    }

    #[test]
    fn fit_y_all_covers_all_curves() {
        let mut plots = vec![Plot::with_expr("sin(x)"), Plot::with_expr("10 * x")];
        let mut view = View::new(10.0, 10.0);
        fit_y_all(&mut plots, &mut view, -10.0, 10.0);
        // 10*x reaches +/-100 on [-10, 10]; the fit must cover it.
        assert!(view.y_max > 100.0, "y_max was {}", view.y_max);
        assert!(view.y_min < -100.0, "y_min was {}", view.y_min);
    }

    #[test]
    fn fit_y_all_ignores_empty_plots() {
        let mut plots = vec![Plot::empty(), Plot::with_expr("sin(x)")];
        let mut view = View::new(10.0, 10.0);
        fit_y_all(&mut plots, &mut view, -10.0, 10.0);
        assert!(view.y_max > 1.0 && view.y_max < 5.0, "y_max was {}", view.y_max);
        assert!(plots[0].error.is_none());
    }

    #[test]
    fn fit_y_all_no_curves_keeps_view() {
        let mut plots = vec![Plot::empty()];
        let mut view = View::new(10.0, 10.0);
        let (y0, y1) = (view.y_min, view.y_max);
        fit_y_all(&mut plots, &mut view, -10.0, 10.0);
        assert_eq!((view.y_min, view.y_max), (y0, y1));
    }
}
