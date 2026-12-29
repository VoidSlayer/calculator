//! Symbolic differentiation of expression ASTs.

use crate::engine::Ast;

/// Wrap two operands in a binary node.
fn b(op: char, l: Ast, r: Ast) -> Ast {
    Ast::Bin(op, Box::new(l), Box::new(r))
}

/// Wrap in a Neg node.
fn neg(a: Ast) -> Ast {
    Ast::Neg(Box::new(a))
}

/// Differentiate an AST with respect to `var`.
pub fn diff(a: &Ast, var: &str) -> Ast {
    match a {
        Ast::Num(_) => Ast::Num(0.0),
        Ast::Ident(s) => Ast::Num(if s == var { 1.0 } else { 0.0 }),
        Ast::Neg(x) => neg(diff(x, var)),
        Ast::Bin(op, l, r) => {
            let l = &**l;
            let r = &**r;
            match op {
                '+' | '-' => b(*op, diff(l, var), diff(r, var)),
                // product rule
                '*' => b('+', b('*', l.clone(), diff(r, var)), b('*', diff(l, var), r.clone())),
                // quotient rule: (l' r - l r') / r^2
                '/' => {
                    let num = b('-', b('*', diff(l, var), r.clone()), b('*', l.clone(), diff(r, var)));
                    let den = b('^', r.clone(), Ast::Num(2.0));
                    b('/', num, den)
                }
                // d/dx (f mod g) = d/dx (f - g * floor(f / g))
                '%' => {
                    let q = b('/', l.clone(), r.clone());
                    let inner = b('-', l.clone(), b('*', r.clone(), Ast::Func("floor".into(), vec![q])));
                    diff(&inner, var)
                }
                '^' => {
                    let u = l.clone();
                    let v = r.clone();
                    if !v.contains_var(var) {
                        // power rule: d/dx u^v = v * u^(v-1) * u'
                        let base = b('^', u.clone(), b('-', v.clone(), Ast::Num(1.0)));
                        b('*', b('*', v, base), diff(&u, var))
                    } else {
                        // general: d/dx u^v = u^v * (v' ln u + v u'/u)
                        let term1 = b('*', v.clone(), b('/', diff(&u, var), u.clone()));
                        let term2 = b('*', diff(&v, var), Ast::Func("ln".into(), vec![u.clone()]));
                        b('*', b('^', u, v.clone()), b('+', term1, term2))
                    }
                }
                _ => Ast::Num(0.0),
            }
        }
        Ast::Fact(x) => {
            // d/dx x! = d/dx gamma(x+1) = gamma(x+1) * digamma(x+1)
            let x = &**x;
            let xp = b('+', x.clone(), Ast::Num(1.0));
            b(
                '*',
                Ast::Func("gamma".into(), vec![xp.clone()]),
                Ast::Func("digamma".into(), vec![xp]),
            )
        }
        Ast::Func(name, args) => {
            let a0 = &args[0];
            let d0 = diff(a0, var);
            let f = |n: &str, body: Ast| Ast::Func(n.to_string(), vec![body]);
            let body = match name.as_str() {
                "sin" => b('*', Ast::Num(1.0), f("cos", a0.clone())),
                "cos" => neg(f("sin", a0.clone())),
                "tan" => b('/', Ast::Num(1.0), b('^', f("cos", a0.clone()), Ast::Num(2.0))),
                "sec" => b('*', f("sec", a0.clone()), f("tan", a0.clone())),
                "csc" => neg(b('*', f("csc", a0.clone()), f("cot", a0.clone()))),
                "cot" => neg(b('/', Ast::Num(1.0), b('^', f("sin", a0.clone()), Ast::Num(2.0)))),
                "asin" => b(
                    '/',
                    Ast::Num(1.0),
                    b('-', Ast::Num(1.0), b('^', a0.clone(), Ast::Num(2.0))).sqrt(),
                ),
                "acos" => neg(b(
                    '/',
                    Ast::Num(1.0),
                    b('-', Ast::Num(1.0), b('^', a0.clone(), Ast::Num(2.0))).sqrt(),
                )),
                "atan" => b(
                    '/',
                    Ast::Num(1.0),
                    b('+', Ast::Num(1.0), b('^', a0.clone(), Ast::Num(2.0))),
                ),
                "sinh" => f("cosh", a0.clone()),
                "cosh" => f("sinh", a0.clone()),
                "tanh" => b('-', Ast::Num(1.0), b('^', f("tanh", a0.clone()), Ast::Num(2.0))),
                "asinh" => b(
                    '/',
                    Ast::Num(1.0),
                    b('+', Ast::Num(1.0), b('^', a0.clone(), Ast::Num(2.0))).sqrt(),
                ),
                "acosh" => b(
                    '/',
                    Ast::Num(1.0),
                    b('-', b('^', a0.clone(), Ast::Num(2.0)), Ast::Num(1.0)).sqrt(),
                ),
                "atanh" => b(
                    '/',
                    Ast::Num(1.0),
                    b('-', Ast::Num(1.0), b('^', a0.clone(), Ast::Num(2.0))),
                ),
                "exp" => f("exp", a0.clone()),
                // bodies below are f'(a0); the chain rule multiplies by d0 once
                // at the end of this match arm.
                "ln" => b('/', Ast::Num(1.0), a0.clone()),
                "log" => b('/', Ast::Num(1.0), b('*', a0.clone(), Ast::Num(2.302585092994046))), // ln 10
                "sqrt" => b('/', Ast::Num(1.0), b('*', Ast::Num(2.0), f("sqrt", a0.clone()))),
                "cbrt" => b(
                    '/',
                    Ast::Num(1.0),
                    b('*', Ast::Num(3.0), b('^', a0.clone(), Ast::Num(2.0 / 3.0))),
                ),
                "abs" => b('/', a0.clone(), f("abs", a0.clone())),
                "floor" | "ceil" | "round" | "sign" => Ast::Num(0.0),
                "gamma" => b('*', f("gamma", a0.clone()), f("digamma", a0.clone())),
                "digamma" => Ast::Num(0.0), // polygamma(1) — not expanded
                _ => {
                    // unknown/2-arg: fall back to numerical hint
                    Ast::Func(name.clone(), vec![a0.clone()])
                }
            };
            // chain rule: f'(a0) * a0'
            b('*', body, d0)
        }
        Ast::Mat(_) => Ast::Num(0.0),
    }
}

impl Ast {
    /// Convenience: `x.sqrt()` sugar used above.
    pub fn sqrt(self) -> Ast {
        Ast::Func("sqrt".into(), vec![self])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{self, Ast};
    use std::collections::HashMap;

    fn eval_at(ast: &Ast, x: f64) -> f64 {
        let mut vars = HashMap::new();
        vars.insert("x".into(), x);
        engine::eval_ast(ast, &vars, false).unwrap().as_num().unwrap()
    }

    /// Central-difference derivative of f at x.
    fn num_deriv(f: &dyn Fn(f64) -> f64, x: f64) -> f64 {
        let h = 1e-6;
        (f(x + h) - f(x - h)) / (2.0 * h)
    }

    /// Assert the symbolic derivative of `expr` matches the numerical one at `x`.
    fn check(expr: &str, x: f64) {
        let ast = engine::parse(expr).unwrap();
        let d = diff(&ast, "x");
        let sym = eval_at(&d, x);
        let num = num_deriv(
            &|t| {
                let mut vars = HashMap::new();
                vars.insert("x".into(), t);
                engine::eval_ast(&ast, &vars, false).unwrap().as_num().unwrap()
            },
            x,
        );
        let tol = 1e-4 * (sym.abs() + num.abs()).max(1.0);
        assert!((sym - num).abs() <= tol, "{expr} at {x}: sym {sym} vs num {num}");
    }

    #[test]
    fn power_rule_constant_exponent() {
        check("x^2", 2.0);
        check("x^3", -1.5);
        check("x^(1/2)", 2.0);
        check("2^x", 3.0);
    }

    #[test]
    fn variable_exponent_general_rule() {
        check("x^x", 2.0);
        check("x^(x^2)", 1.5);
    }

    #[test]
    fn chain_rule_applied_once() {
        check("ln(2*x)", 1.0);
        check("log(2*x)", 1.0);
        check("sqrt(2*x)", 2.0);
        check("cbrt(2*x)", 2.0);
        check("abs(2*x)", 2.0);
    }

    #[test]
    fn trig_and_inverse_derivatives() {
        check("sin(x)", 0.5);
        check("cos(x)", 0.5);
        check("tan(x)", 0.5);
        check("sec(x)", 0.5);
        check("csc(x)", 0.5);
        check("cot(x)", 0.5);
        check("asin(x)", 0.5);
        check("acos(x)", 0.5);
        check("atan(x)", 0.5);
        check("sinh(x)", 0.5);
        check("cosh(x)", 0.5);
        check("tanh(x)", 0.5);
        check("asinh(x)", 0.5);
        check("acosh(x)", 2.0);
        check("atanh(x)", 0.5);
    }

    #[test]
    fn factorial_derivative() {
        check("x!", 3.0);
    }
}
