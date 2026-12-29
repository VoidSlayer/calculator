//! 2D field rendering: Mandelbrot, Julia sets, custom f(x, y) heatmaps.
//!
//! Rendering is done into an RGBA buffer that the GUI shows as an image.

use crate::engine;
use std::collections::HashMap;

/// RGBA pixel buffer (row-major, top-left origin).
pub struct Field {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
}

impl Field {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            pixels: vec![0; w * h * 4],
        }
    }

    pub fn set(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8) {
        if x < self.w && y < self.h {
            let i = (y * self.w + x) * 4;
            self.pixels[i] = r;
            self.pixels[i + 1] = g;
            self.pixels[i + 2] = b;
            self.pixels[i + 3] = 255;
        }
    }
}

/// Mandelbrot set: c = (x, y) in the complex plane.
pub fn mandelbrot(
    w: usize,
    h: usize,
    x_min: f64,
    y_min: f64,
    x_max: f64,
    y_max: f64,
    max_iter: u32,
) -> Field {
    let mut f = Field::new(w, h);
    let dx = (x_max - x_min) / w as f64;
    let dy = (y_max - y_min) / h as f64;
    for py in 0..h {
        let ci = y_min + py as f64 * dy;
        for px in 0..w {
            let cr = x_min + px as f64 * dx;
            let (r, g, b) = escape_color(cr, ci, max_iter);
            f.set(px, py, r, g, b);
        }
    }
    f
}

/// Julia set for z^2 + c with the given complex c.
pub fn julia(
    w: usize,
    h: usize,
    x_min: f64,
    y_min: f64,
    x_max: f64,
    y_max: f64,
    cr: f64,
    ci: f64,
    max_iter: u32,
) -> Field {
    let mut f = Field::new(w, h);
    let dx = (x_max - x_min) / w as f64;
    let dy = (y_max - y_min) / h as f64;
    for py in 0..h {
        let zi = y_min + py as f64 * dy;
        for px in 0..w {
            let zr = x_min + px as f64 * dx;
            let (mut xr, mut xi) = (zr, zi);
            let mut it = 0;
            while it < max_iter && xr * xr + xi * xi < 4.0 {
                let t = xr * xr - xi * xi + cr;
                xi = 2.0 * xr * xi + ci;
                xr = t;
                it += 1;
            }
            let (r, g, b) = if it == max_iter {
                (10, 8, 30)
            } else {
                escape_color(it as f64, 0.0, max_iter)
            };
            f.set(px, py, r, g, b);
        }
    }
    f
}

fn escape_color(t: f64, _ci: f64, max_iter: u32) -> (u8, u8, u8) {
    // smooth iteration count -> vaporwave-ish gradient
    let n = if max_iter == 0 { 1.0 } else { t / max_iter as f64 };
    let v = n * 6.0;
    let r = (v.sin() * 0.5 + 0.5) * 255.0;
    let g = ((v + 2.0).sin() * 0.5 + 0.5) * 255.0;
    let b = ((v + 4.0).sin() * 0.5 + 0.5) * 255.0;
    (r as u8, g as u8, b as u8)
}

/// Custom heatmap of f(x, y) over a rectangle.
pub fn heatmap(
    w: usize,
    h: usize,
    x_min: f64,
    y_min: f64,
    x_max: f64,
    y_max: f64,
    expr: &str,
    vars: &HashMap<String, f64>,
    deg: bool,
) -> (Field, Option<String>) {
    let mut f = Field::new(w, h);
    let ast = match engine::parse(expr) {
        Ok(a) => a,
        Err(e) => return (f, Some(e.to_string())),
    };
    let dx = (x_max - x_min) / w as f64;
    let dy = (y_max - y_min) / h as f64;
    let mut lo = f64::INFINITY;
    let mut hi = -f64::INFINITY;
    let mut vals = vec![0f64; w * h];
    for py in 0..h {
        let y = y_min + py as f64 * dy;
        for px in 0..w {
            let x = x_min + px as f64 * dx;
            let mut v = vars.clone();
            v.insert("x".into(), x);
            v.insert("y".into(), y);
            let val = match engine::eval_ast(&ast, &v, deg).ok().and_then(|v| v.as_num()) {
                Some(val) if val.is_finite() => val,
                _ => f64::NAN,
            };
            vals[py * w + px] = val;
            if val.is_finite() {
                lo = lo.min(val);
                hi = hi.max(val);
            }
        }
    }
    let span = if hi > lo { hi - lo } else { 1.0 };
    for py in 0..h {
        for px in 0..w {
            let v = vals[py * w + px];
            if v.is_nan() {
                f.set(px, py, 12, 12, 20);
            } else {
                let t = ((v - lo) / span * 255.0) as u8;
                f.set(px, py, 255 - t, t, t / 2);
            }
        }
    }
    (f, None)
}
