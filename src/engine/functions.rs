//! Special functions: gamma family, trig, and the function dispatcher.

use super::error::CalcError;
use super::matrix::Matrix;
use super::Value;

pub(crate) fn factorial(n: f64) -> Result<f64, CalcError> {
    if n < 0.0 && n.fract() == 0.0 {
        return Err(CalcError::Domain("negative integer factorial".into()));
    }
    if n.fract() == 0.0 && n <= 170.0 {
        let mut r = 1.0;
        for i in 1..=n as i64 {
            r *= i as f64;
        }
        Ok(r)
    } else {
        Ok(gamma(n + 1.0))
    }
}

// ============================ Special functions ============================

fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 9] = [
        0.999_999_999_999_809_9, 676.5203681218851, -1259.1392167224028, 771.323_428_777_653_6,
        -176.615_029_162_140_6, 12.507343278686905, -0.13857109526572515, 9.984_369_578_019_572e-6,
        1.5056328901399629e-7,
    ];
    if x < 0.5 {
        return std::f64::consts::PI.ln()
            - (x * std::f64::consts::PI).sin().abs().ln()
            - ln_gamma(1.0 - x);
    }
    let z = x - 1.0;
    let mut s = C[0];
    for (i, &c) in C.iter().enumerate().skip(1) {
        s += c / (z + i as f64);
    }
    let t = z + 7.5;
    0.5 * (2.0 * std::f64::consts::PI).ln() + (z + 0.5) * t.ln() - t + s.ln()
}

pub fn gamma(x: f64) -> f64 {
    if x >= 1.0 && x.fract() == 0.0 && x <= 170.0 {
        let mut r = 1.0;
        for i in 2..x as i64 {
            r *= i as f64;
        }
        return r;
    }
    ln_gamma(x).exp()
}

pub fn digamma(x: f64) -> f64 {
    let h = 1e-7 * x.abs().max(1.0);
    (ln_gamma(x + h) - ln_gamma(x - h)) / (2.0 * h)
}

fn dom<T: std::fmt::Display>(name: &str, x: T) -> CalcError {
    CalcError::Domain(format!("{name}({x})"))
}

fn trig1(name: &str, a: f64, deg: bool) -> Result<f64, CalcError> {
    // Only the forward trig functions take angle inputs; inverse trig
    // inputs are ratios, so they are never converted to radians.
    let angle_in = matches!(name, "sin" | "cos" | "tan" | "sec" | "csc" | "cot");
    let x = if deg && angle_in { a.to_radians() } else { a };
    let r = match name {
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "sec" => 1.0 / x.cos(),
        "csc" => 1.0 / x.sin(),
        "cot" => x.cos() / x.sin(),
        "asin" => {
            if a.abs() > 1.0 {
                return Err(dom("asin", a));
            }
            x.asin()
        }
        "acos" => {
            if a.abs() > 1.0 {
                return Err(dom("acos", a));
            }
            x.acos()
        }
        "atan" => x.atan(),
        "sinh" => x.sinh(),
        "cosh" => x.cosh(),
        "tanh" => x.tanh(),
        "asinh" => x.asinh(),
        "acosh" => {
            if a < 1.0 {
                return Err(dom("acosh", a));
            }
            x.acosh()
        }
        "atanh" => {
            if a.abs() >= 1.0 {
                return Err(dom("atanh", a));
            }
            x.atanh()
        }
        _ => unreachable!(),
    };
    if r.is_nan() {
        return Err(dom(name, a));
    }
    // Only inverse trig functions return angles, so only they need a
    // degrees conversion of the result.
    let inverse = matches!(name, "asin" | "acos" | "atan");
    Ok(if deg && inverse { r.to_degrees() } else { r })
}

/// Element-wise apply of a 1-arg function to a Value (Num or Mat).
fn elem(f: &dyn Fn(f64) -> Result<f64, CalcError>, v: &Value) -> Result<Value, CalcError> {
    match v {
        Value::Num(x) => f(*x).map(Value::Num),
        Value::Mat(m) => {
            let mut data = m.data.clone();
            for d in data.iter_mut() {
                *d = f(*d)?;
            }
            Ok(Value::Mat(Matrix { rows: m.rows, cols: m.cols, data }))
        }
    }
}

fn as_num(v: &Value, name: &str) -> Result<f64, CalcError> {
    v.as_num().ok_or_else(|| {
        CalcError::Domain(format!("{name}() takes a number, not a matrix"))
    })
}

pub fn eval_func(name: &str, args: &[Value], deg: bool) -> Result<Value, CalcError> {
    // Check arity up front so wrong argument counts return Arity
    // instead of panicking on args[i].
    let expected = match name {
        "pow" | "min" | "max" | "hypot" | "gcd" | "lcm" | "comb" | "perm" | "nthroot" | "solve" => 2,
        _ => 1,
    };
    if args.len() != expected {
        return Err(CalcError::Arity {
            func: name.to_string(),
            expected,
            got: args.len(),
        });
    }
    match name {
        // ---- matrix functions (1 arg) ----
        "det" => {
            let Value::Mat(m) = &args[0] else {
                return Err(CalcError::Domain("det() needs a matrix".into()));
            };
            Ok(Value::Num(m.det()))
        }
        "inv" => {
            let Value::Mat(m) = &args[0] else {
                return Err(CalcError::Domain("inv() needs a matrix".into()));
            };
            m.inv().map(Value::Mat).ok_or_else(|| {
                CalcError::Domain("matrix is singular".into())
            })
        }
        "transpose" => {
            let Value::Mat(m) = &args[0] else {
                return Err(CalcError::Domain("transpose() needs a matrix".into()));
            };
            Ok(Value::Mat(m.transpose()))
        }
        "rank" => {
            let Value::Mat(m) = &args[0] else {
                return Err(CalcError::Domain("rank() needs a matrix".into()));
            };
            Ok(Value::Num(m.rank() as f64))
        }
        // ---- 1-arg, element-wise ----
        "sqrt" => elem(&|a| {
            if a < 0.0 {
                Err(dom("sqrt", a))
            } else {
                Ok(a.sqrt())
            }
        }, &args[0]),
        "cbrt" => elem(&|a| Ok(a.cbrt()), &args[0]),
        "abs" => elem(&|a| Ok(a.abs()), &args[0]),
        "floor" => elem(&|a| Ok(a.floor()), &args[0]),
        "ceil" => elem(&|a| Ok(a.ceil()), &args[0]),
        "round" => elem(&|a| Ok(a.round()), &args[0]),
        "sign" => elem(&|a| Ok(a.signum()), &args[0]),
        "exp" => elem(&|a| Ok(a.exp()), &args[0]),
        "ln" => elem(&|a| {
            if a <= 0.0 {
                Err(dom("ln", a))
            } else {
                Ok(a.ln())
            }
        }, &args[0]),
        "log" => elem(&|a| {
            if a <= 0.0 {
                Err(dom("log", a))
            } else {
                Ok(a.log10())
            }
        }, &args[0]),
        "gamma" => elem(&|a| Ok(gamma(a)), &args[0]),
        "digamma" => elem(&|a| Ok(digamma(a)), &args[0]),
        "fact" => elem(&factorial, &args[0]),
        _ if name.starts_with(|c: char| c.is_ascii_alphabetic())
            && matches!(
                name,
                "sin" | "cos" | "tan" | "sec" | "csc" | "cot"
                    | "asin" | "acos" | "atan"
                    | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh"
            ) =>
        {
            let nm = name.to_string();
            elem(&|a| trig1(&nm, a, deg), &args[0])
        }
        // ---- 2-arg ----
        "pow" => match (&args[0], &args[1]) {
            (Value::Num(a), Value::Num(b)) => Ok(Value::Num(a.powf(*b))),
            (Value::Mat(a), Value::Num(b)) => a.pow(*b as i64).map(Value::Mat),
            _ => Err(CalcError::Mismatch),
        },
        "min" => Ok(Value::Num(as_num(&args[0], "min")?.min(as_num(&args[1], "min")?))),
        "max" => Ok(Value::Num(as_num(&args[0], "max")?.max(as_num(&args[1], "max")?))),
        "hypot" => Ok(Value::Num(as_num(&args[0], "hypot")?.hypot(as_num(&args[1], "hypot")?))),
        "gcd" => {
            let a = as_num(&args[0], "gcd")?;
            let b = as_num(&args[1], "gcd")?;
            let (mut m, mut n) = (a.abs().round() as i64, b.abs().round() as i64);
            while m != 0 {
                let r = n % m;
                n = m;
                m = r;
            }
            Ok(Value::Num(n as f64))
        }
        "lcm" => {
            let a = as_num(&args[0], "lcm")?;
            let b = as_num(&args[1], "lcm")?;
            if a == 0.0 || b == 0.0 {
                return Ok(Value::Num(0.0));
            }
            let g = {
                let (mut m, mut n) = (a.abs().round() as i64, b.abs().round() as i64);
                while m != 0 {
                    let r = n % m;
                    n = m;
                    m = r;
                }
                n
            };
            Ok(Value::Num((a.abs().round() / g as f64) * b.abs().round()))
        }
        "comb" => {
            let n = as_num(&args[0], "comb")?;
            let k0 = as_num(&args[1], "comb")?;
            if n < 0.0 || k0 < 0.0 || k0 > n || n.fract() != 0.0 || k0.fract() != 0.0 {
                return Err(CalcError::Domain("comb(n, k) needs 0 <= k <= n, integers".into()));
            }
            // Symmetry: C(n, k) = C(n, n-k) keeps the loop short.
            let k = k0.min(n - k0);
            if k <= 1024.0 {
                let mut r = 1.0;
                for i in 1..=k as i64 {
                    r = r * (n - k + i as f64) / i as f64;
                }
                Ok(Value::Num(r))
            } else {
                // Huge k: compute via log-gamma so it finishes instantly.
                let log_r = ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0);
                Ok(Value::Num(log_r.exp()))
            }
        }
        "perm" => {
            let n = as_num(&args[0], "perm")?;
            let k = as_num(&args[1], "perm")?;
            if n < 0.0 || k < 0.0 || k > n || n.fract() != 0.0 || k.fract() != 0.0 {
                return Err(CalcError::Domain("perm(n, k) needs 0 <= k <= n, integers".into()));
            }
            if k <= 1024.0 {
                let mut r = 1.0;
                for i in 0..k as i64 {
                    r *= n - i as f64;
                }
                Ok(Value::Num(r))
            } else {
                // Huge k: P(n, k) = n! / (n-k)!, via log-gamma.
                let log_r = ln_gamma(n + 1.0) - ln_gamma(n - k + 1.0);
                Ok(Value::Num(log_r.exp()))
            }
        }
        "nthroot" => {
            let a = as_num(&args[0], "nthroot")?;
            let n = as_num(&args[1], "nthroot")?;
            if n == 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            Ok(Value::Num(a.signum() * a.abs().powf(1.0 / n)))
        }
        "solve" => {
            let Value::Mat(a) = &args[0] else {
                return Err(CalcError::Domain("solve(A, b) needs a matrix A".into()));
            };
            let Value::Mat(b) = &args[1] else {
                return Err(CalcError::Domain("solve(A, b) needs a column vector b".into()));
            };
            a.solve(b).map(Value::Mat)
        }
        _ => Err(CalcError::UnknownFunc(name.to_string())),
    }
}
