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
    let mut fvals = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let x = a + i as f64 * h;
        let v = f(x).ok_or_else(|| {
            CalcError::Domain("integrand is undefined in [a, b]".into())
        })?;
        if !v.is_finite() {
            return Err(CalcError::Domain(
                "integrand is singular in [a, b]".into(),
            ));
        }
        fvals.push(v);
    }
    // A spike far above the typical magnitude means a singularity
    // sits between sample points (e.g. 1/x^2 over [-1, 1]).
    let mut abs: Vec<f64> = fvals.iter().map(|v| v.abs()).collect();
    abs.sort_by(f64::total_cmp);
    let max = *abs.last().unwrap();
    let median = abs[abs.len() / 2];
    if max > 1e12 || max > 1e6 * median.max(1e-30) {
        return Err(CalcError::Domain(
            "integrand appears singular in [a, b]".into(),
        ));
    }
    let mut sum = fvals[0] + fvals[n];
    for i in 1..n {
        sum += if i % 2 == 0 { 2.0 * fvals[i] } else { 4.0 * fvals[i] };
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

/// Estimate lim (x -> a) f(x) by sampling from both sides with
/// shrinking steps, requiring the samples to converge.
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

    // Sample one side (a + sign*eps) as eps shrinks from 1e-2 to 1e-31.
    // Returns converged value, divergent infinity, or None if the
    // function is undefined on this side.
    let one_side = |sign: f64| -> Option<Result<f64, f64>> {
        let mut prev: Option<f64> = None;
        for k in 0..30u32 {
            let eps = 10f64.powf(-(k as f64 + 2.0));
            let v = match f(a + sign * eps) {
                Some(v) if v.is_finite() => v,
                _ => return None,
            };
            if v.abs() > 1e15 {
                // diverges: report sign
                return Some(Err(v.signum() * f64::INFINITY));
            }
            if let Some(p) = prev {
                if (v - p).abs() <= 1e-9 * v.abs().max(1.0) {
                    return Some(Ok(v));
                }
            }
            prev = Some(v);
        }
        prev.map(Ok)
    };

    let left = one_side(-1.0);
    let right = one_side(1.0);
    match (left, right) {
        (Some(Ok(l)), Some(Ok(r))) => {
            if (l - r).abs() <= 1e-3 * (l.abs() + r.abs()).max(1.0) {
                Ok((l + r) / 2.0)
            } else {
                Err(CalcError::Domain(
                    "left and right limits differ".into(),
                ))
            }
        }
        (Some(Err(li)), Some(Err(ri))) => {
            if li.signum() == ri.signum() {
                Ok(li)
            } else {
                Err(CalcError::Domain(
                    "left and right limits differ".into(),
                ))
            }
        }
        (Some(Ok(l)), None) => Ok(l),
        (None, Some(Ok(r))) => Ok(r),
        (Some(Err(_)), Some(Ok(_))) | (Some(Ok(_)), Some(Err(_))) => Err(CalcError::Domain(
            "left and right limits differ".into(),
        )),
        _ => Err(CalcError::Domain("could not evaluate near point".into())),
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

#[cfg(test)]
mod limit_tests {
    use super::*;
    use std::collections::HashMap;

    fn lim(expr: &str, a: f64) -> Result<f64, CalcError> {
        limit_expr(expr, a, &HashMap::new(), false)
    }

    #[test]
    fn polynomial_limit_at_zero() {
        // lim x^2 at 0 is 0, not the first sample's value.
        let v = lim("x^2", 0.0).unwrap();
        assert!(v.abs() < 1e-6, "got {v}");
        let v = lim("x^2 + 3*x", 0.0).unwrap();
        assert!(v.abs() < 1e-6, "got {v}");
    }

    #[test]
    fn one_sided_domain_still_works() {
        // lim sqrt(x) at 0: only the right side is defined, limit is 0.
        let v = lim("sqrt(x)", 0.0).unwrap();
        assert!(v.abs() < 1e-3, "got {v}");
    }

    #[test]
    fn divergence_still_reported() {
        // lim 1/x^2 at 0 diverges to +inf.
        let v = lim("1/x^2", 0.0).unwrap();
        assert!(v.is_infinite() && v > 0.0, "got {v}");
        // lim 1/x at 0: left -inf, right +inf -> limits differ.
        assert!(lim("1/x", 0.0).is_err());
    }

    #[test]
    fn convergent_limits() {
        // lim sin(x)/x at 0 = 1.
        let v = lim("sin(x)/x", 0.0).unwrap();
        assert!((v - 1.0).abs() < 1e-3, "got {v}");
        // lim (1 + 1/x)^x at inf is not tested; simple constant limit:
        let v = lim("x^2", 2.0).unwrap();
        assert!((v - 4.0).abs() < 1e-3, "got {v}");
    }
}

#[cfg(test)]
mod integrate_tests {
    use super::*;
    use std::collections::HashMap;

    fn int(expr: &str, a: f64, b: f64) -> Result<f64, CalcError> {
        integrate_expr(expr, a, b, &HashMap::new(), false)
    }

    #[test]
    fn singular_integral_errors() {
        // 1/x^2 over [-1,1] returns about 3836 today; it diverges.
        assert!(int("1/(x*x)", -1.0, 1.0).is_err());
        // 1/x over [-1,1] diverges too.
        assert!(int("1/x", -1.0, 1.0).is_err());
        // singularity strictly inside the interval
        assert!(int("1/((x-0.5)*(x-0.5))", 0.0, 1.0).is_err());
    }

    #[test]
    fn regular_integrals_still_work() {
        // integral of 1/(1+x^2) over [0,1] is pi/4
        let v = int("1/(1+x*x)", 0.0, 1.0).unwrap();
        assert!((v - std::f64::consts::FRAC_PI_4).abs() < 1e-6, "got {v}");
        // x^2 over [0,1] is 1/3
        let v = int("x*x", 0.0, 1.0).unwrap();
        assert!((v - 1.0 / 3.0).abs() < 1e-9, "got {v}");
    }
}
