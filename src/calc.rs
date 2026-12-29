//! Numerical calculus: integration, limits, root finding.

use crate::engine::{self, CalcError};
use std::collections::HashMap;

/// Composite Simpson integration of f on [a, b].
pub fn integrate(
    f: &dyn Fn(f64) -> Option<f64>,
    a: f64,
    b: f64,
) -> Result<f64, CalcError> {
    if a == b {
        return Ok(0.0);
    }
    let n = 2000usize; // must be even
    let h = (b - a) / (n as f64);
    let mut sum = f(a).unwrap_or(0.0) + f(b).unwrap_or(0.0);
    for i in 1..n {
        let x = a + i as f64 * h;
        let v = f(x).unwrap_or(0.0);
        sum += if i % 2 == 0 { 2.0 * v } else { 4.0 * v };
    }
    Ok(sum * h / 3.0)
}

/// Integrate an expression string in x over [a, b].
pub fn integrate_expr(
    expr: &str,
    a: f64,
    b: f64,
    vars: &HashMap<String, f64>,
    deg: bool,
) -> Result<f64, CalcError> {
    let ast = engine::parse(expr)?;
    let f = |x: f64| -> Option<f64> {
        let mut v = vars.clone();
        v.insert("x".into(), x);
        engine::eval_ast(&ast, &v, deg).ok().and_then(|v| v.as_num())
    };
    integrate(&f, a, b)
}

/// Estimate lim (x -> a) f(x) by sampling from both sides.
pub fn limit_expr(
    expr: &str,
    a: f64,
    vars: &HashMap<String, f64>,
    deg: bool,
) -> Result<f64, CalcError> {
    let ast = engine::parse(expr)?;
    let f = |x: f64| -> Option<f64> {
        let mut v = vars.clone();
        v.insert("x".into(), x);
        engine::eval_ast(&ast, &v, deg).ok().and_then(|v| v.as_num())
    };
    let mut left: Option<f64> = None;
    let mut right: Option<f64> = None;
    for k in 0..40u32 {
        let eps = 10f64.powf(-(k as f64));
        if left.is_none() {
            left = f(a - eps).filter(|v| v.is_finite());
        }
        if right.is_none() {
            right = f(a + eps).filter(|v| v.is_finite());
        }
        if left.is_some() && right.is_some() {
            break;
        }
        if k == 39 && (left.is_some() || right.is_some()) {
            break;
        }
    }
    match (left, right) {
        (Some(l), Some(r)) => {
            if (l - r).abs() <= 1e-3 * (l.abs() + r.abs()).max(1.0) {
                Ok((l + r) / 2.0)
            } else if l.abs() > 1e15 || r.abs() > 1e15 {
                // diverges: report sign
                Ok((l.signum() + r.signum()) * f64::INFINITY)
            } else {
                Err(CalcError::Domain(
                    "left and right limits differ".into(),
                ))
            }
        }
        (Some(l), None) => Ok(l),
        (None, Some(r)) => Ok(r),
        (None, None) => Err(CalcError::Domain("could not evaluate near point".into())),
    }
}

/// Find a root of f in [a, b] by scanning for sign changes, then bisection.
pub fn find_root(
    f: &dyn Fn(f64) -> Option<f64>,
    a: f64,
    b: f64,
) -> Result<f64, CalcError> {
    let n = 1000;
    let mut prev_x = a;
    let mut prev_y = match f(a) {
        Some(y) => y,
        None => return Err(CalcError::Domain("f undefined at endpoint".into())),
    };
    for i in 1..=n {
        let x = a + (b - a) * i as f64 / n as f64;
        let y = match f(x) {
            Some(y) => y,
            None => continue,
        };
        if y == 0.0 {
            return Ok(x);
        }
        if prev_y * y < 0.0 {
            // bisection in [prev_x, x]
            let (mut lo, mut hi) = (prev_x, x);
            for _ in 0..80 {
                let mid = (lo + hi) / 2.0;
                let fm = match f(mid) {
                    Some(v) => v,
                    None => break,
                };
                let flo = f(lo).unwrap_or(f64::NAN);
                if flo * fm <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return Ok((lo + hi) / 2.0);
        }
        prev_x = x;
        prev_y = y;
    }
    Err(CalcError::Domain("no sign change found in interval".into()))
}

/// Find all roots of f in [a, b] (scans for sign changes, dedupes).
pub fn find_roots(
    f: &dyn Fn(f64) -> Option<f64>,
    a: f64,
    b: f64,
) -> Vec<f64> {
    let n = 2000;
    let mut prev_x = a;
    let mut prev_y = f(a).unwrap_or(f64::NAN);
    let mut roots = Vec::new();
    for i in 1..=n {
        let x = a + (b - a) * i as f64 / n as f64;
        let y = f(x).unwrap_or(f64::NAN);
        if y == 0.0 {
            roots.push(x);
        } else if prev_y.is_finite() && y.is_finite() && prev_y * y < 0.0 {
            let (mut lo, mut hi) = (prev_x, x);
            for _ in 0..60 {
                let mid = (lo + hi) / 2.0;
                let fm = f(mid).unwrap_or(f64::NAN);
                if !fm.is_finite() {
                    break;
                }
                let flo = f(lo).unwrap_or(f64::NAN);
                if flo * fm <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            roots.push((lo + hi) / 2.0);
        }
        prev_x = x;
        prev_y = y;
    }
    // dedupe close roots
    let mut out: Vec<f64> = Vec::new();
    for r in roots {
        if out.last().map(|p| (p - r).abs() > 1e-6_f64).unwrap_or(true) {
            out.push(r);
        }
    }
    out
}

/// Solve f(x) = 0 in [a, b] for an expression in x.
pub fn solve_expr(
    expr: &str,
    a: f64,
    b: f64,
    vars: &HashMap<String, f64>,
    deg: bool,
) -> Vec<f64> {
    let ast = match engine::parse(expr) {
        Ok(a) => a,
        Err(_) => return Vec::new(),
    };
    let f = |x: f64| -> Option<f64> {
        let mut v = vars.clone();
        v.insert("x".into(), x);
        engine::eval_ast(&ast, &v, deg).ok().and_then(|v| v.as_num())
    };
    find_roots(&f, a, b)
}

/// Exact roots for ax^2 + bx + c = 0. Returns (discriminant, roots).
pub fn quadratic_roots(a: f64, b: f64, c: f64) -> (f64, Vec<f64>) {
    let d = b * b - 4.0 * a * c;
    let roots = if d < 0.0 {
        Vec::new()
    } else if d == 0.0 {
        vec![-b / (2.0 * a)]
    } else {
        let s = d.sqrt();
        vec![(-b + s) / (2.0 * a), (-b - s) / (2.0 * a)]
    };
    (d, roots)
}
