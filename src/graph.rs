//! Function graphing: samples `f(x)` over a fixed range and draws a clean plot.
//!
//! The curve is sampled once when the expression, angle mode, or variables
//! change, then cached. The y range is auto-fitted from the 5th–95th
//! percentile of finite samples so asymptotes don't squash the view.

use std::collections::HashMap;

use crate::engine::{self, Token};
use crate::Calc;

/// Number of sample points per plot.
const SAMPLES: usize = 600;

/// Fixed x range of the plot.
pub const X_RANGE: (f64, f64) = (-10.0, 10.0);

/// Plot palette.
const BG: egui::Color32 = egui::Color32::from_rgb(16, 18, 24);
const GRID: egui::Color32 = egui::Color32::from_rgb(42, 46, 58);
const AXIS: egui::Color32 = egui::Color32::from_rgb(96, 102, 124);
const LABEL: egui::Color32 = egui::Color32::from_rgb(140, 146, 166);
const CURVE: egui::Color32 = egui::Color32::from_rgb(122, 162, 255);
const HOVER: egui::Color32 = egui::Color32::from_rgb(120, 220, 120);

/// A sampled function, ready to draw.
pub struct Graph {
    expr: String,
    deg: bool,
    vars: HashMap<String, f64>,
    /// Tokenized expression (None = tokenize error).
    tokens: Option<Vec<Token>>,
    /// Curve segments, split at domain errors and asymptotes.
    segments: Vec<Vec<(f64, f64)>>,
    /// Auto-fitted y range.
    range: Option<(f64, f64)>,
    /// Error message when nothing could be sampled.
    error: Option<String>,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            expr: String::new(),
            deg: false,
            vars: HashMap::new(),
            tokens: None,
            segments: Vec::new(),
            range: None,
            error: None,
        }
    }
}

impl Graph {
    /// Re-sample if the expression, angle mode, or variables changed.
    pub fn update(&mut self, calc: &Calc, expr: &str) {
        if expr == self.expr && calc.deg_mode == self.deg && calc.vars == self.vars {
            return;
        }
        self.expr = expr.to_string();
        self.deg = calc.deg_mode;
        self.vars = calc.vars.clone();
        self.sample();
    }

    /// Evaluate the sampled expression at `x` (for the hover readout).
    pub fn eval_at(&self, x: f64) -> Option<f64> {
        let tokens = self.tokens.as_ref()?;
        let mut vars = self.vars.clone();
        vars.insert("x".into(), x);
        engine::Parser::parse(tokens.clone(), &vars, self.deg)
            .ok()
            .filter(|y| y.is_finite())
    }

    /// Auto-fitted y range, if any.
    pub fn range(&self) -> Option<(f64, f64)> {
        self.range
    }

    /// Error message, if the expression cannot be sampled at all.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn sample(&mut self) {
        self.segments.clear();
        self.range = None;
        self.error = None;
        self.tokens = match engine::tokenize(&self.expr) {
            Ok(t) => Some(t),
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        let tokens = self.tokens.as_ref().unwrap();
        let mut pts: Vec<(f64, f64)> = Vec::with_capacity(SAMPLES + 1);
        for i in 0..=SAMPLES {
            let x = X_RANGE.0 + (X_RANGE.1 - X_RANGE.0) * i as f64 / SAMPLES as f64;
            let mut vars = self.vars.clone();
            vars.insert("x".into(), x);
            let y = engine::Parser::parse(tokens.clone(), &vars, self.deg)
                .ok()
                .filter(|y| y.is_finite())
                .unwrap_or(f64::NAN);
            pts.push((x, y));
        }
        // Auto-fit y range: 5th–95th percentile of finite samples.
        let mut ys: Vec<f64> = pts.iter().filter(|p| p.1.is_finite()).map(|p| p.1).collect();
        if ys.is_empty() {
            self.error = Some("no values in range".into());
            return;
        }
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let lo = ys[(0.05 * ys.len() as f64) as usize];
        let hi = ys[((0.95 * ys.len() as f64).min(ys.len() as f64 - 1.0)) as usize];
        let (lo, hi) = if hi - lo < 1e-9 { (lo - 1.0, hi + 1.0) } else { (lo, hi) };
        self.range = Some((lo, hi));
        // Split into segments at NaNs or jumps larger than 4x the range (asymptotes).
        let jump = (hi - lo) * 4.0;
        let mut current: Vec<(f64, f64)> = Vec::new();
        let mut prev: Option<f64> = None;
        for &(x, y) in &pts {
            let ok = y.is_finite() && prev.map(|p| (y - p).abs() <= jump).unwrap_or(true);
            if ok {
                current.push((x, y));
                prev = Some(y);
            } else {
                if current.len() > 1 {
                    self.segments.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
                prev = None;
            }
        }
        if current.len() > 1 {
            self.segments.push(current);
        }
    }
}

/// Draw the plot in a rect of the given size. Returns the hovered point, if any.
pub fn draw(ui: &mut egui::Ui, g: &Graph, size: egui::Vec2) -> Option<(f64, f64)> {
    let rect = ui.allocate_rect(size, egui::Sense::hover()).rect();
    if rect.width() < 40.0 || rect.height() < 40.0 {
        return None;
    }
    let (x0, x1) = X_RANGE;
    let (y0, y1) = g.range().unwrap_or((-1.0, 1.0));
    let px = |x: f64| rect.left() + (x - x0) / (x1 - x0) * rect.width();
    let py = |y: f64| rect.bottom() - (y - y0) / (y1 - y0) * rect.height();
    let painter = ui.painter().with_clip_rect(rect);

    // Background.
    painter.rect_filled(rect, 2.0, BG);

    // Grid + tick labels.
    let font = egui::FontId::monospace(11.0);
    let x_step = nice_step(x1 - x0, 10.0);
    let mut x = (x0 / x_step).floor() * x_step;
    while x <= x1 + x_step * 1e-6 {
        let sx = px(x);
        let axis = x.abs() < x_step * 1e-6;
        painter.line_segment(
            [egui::pos2(sx, rect.top()), egui::pos2(sx, rect.bottom())],
            egui::Stroke::new(1.0, if axis { AXIS } else { GRID }),
        );
        if !axis {
            painter.text(
                egui::pos2(sx + 3.0, rect.bottom() - 12.0),
                egui::Align2::LEFT_CENTER,
                fmt_tick(x),
                font,
                LABEL,
            );
        }
        x += x_step;
    }
    let y_step = nice_step(y1 - y0, 8.0);
    let mut y = (y0 / y_step).floor() * y_step;
    while y <= y1 + y_step * 1e-6 {
        let sy = py(y);
        let axis = y.abs() < y_step * 1e-6;
        painter.line_segment(
            [egui::pos2(rect.left(), sy), egui::pos2(rect.right(), sy)],
            egui::Stroke::new(1.0, if axis { AXIS } else { GRID }),
        );
        if !axis {
            painter.text(
                egui::pos2(rect.left() + 4.0, sy - 3.0),
                egui::Align2::LEFT_CENTER,
                fmt_tick(y),
                font,
                LABEL,
            );
        }
        y += y_step;
    }

    // Curve.
    for seg in &g.segments {
        let pts: Vec<egui::Pos2> = seg.iter().map(|(x, y)| egui::pos2(px(*x), py(*y))).collect();
        painter.line(pts, egui::epaint::PathStroke::new(2.0, CURVE));
    }

    // Hover crosshair + readout.
    let mut hovered: Option<(f64, f64)> = None;
    if let Some(p) = ui.ctx().input(|i| i.hover_pos()) {
        if rect.contains(p) {
            let hx = x0 + (p.x - rect.left()) / rect.width() * (x1 - x0);
            if let Some(hy) = g.eval_at(hx) {
                hovered = Some((hx, hy));
                let sx = px(hx);
                painter.line_segment(
                    [egui::pos2(sx, rect.top()), egui::pos2(sx, rect.bottom())],
                    egui::Stroke::new(1.0, HOVER),
                );
                if hy >= y0 && hy <= y1 {
                    let sy = py(hy);
                    painter.circle_filled(egui::pos2(sx, sy), 4.0, HOVER);
                    let right = sx > rect.center().x;
                    let text = format!(
                        "x = {}, y = {}",
                        crate::engine::format_num(hx),
                        crate::engine::format_num(hy)
                    );
                    painter.text(
                        egui::pos2(sx + if right { -10.0 } else { 10.0 }, sy),
                        if right { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER },
                        text,
                        font,
                        HOVER,
                    );
                }
            }
        }
    }
    hovered
}

/// "Nice" tick step (1, 2, 5, or 10 x 10^n) giving about `target` ticks over `span`.
fn nice_step(span: f64, target: f64) -> f64 {
    let raw = span / target;
    let mag = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .find(|m| raw <= *m * mag)
        .unwrap_or(10.0)
        * mag
}

/// Format a tick label without a trailing `.0`.
fn fmt_tick(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{:?}", v)
    }
}
