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
                // u^v: u^v * (u'/u * ln v + v' * ln u)
                '^' => {
                    let u = l.clone();
                    let v = r.clone();
                    let term1 = b('*', b('/', diff(&u, var), u.clone()), Ast::Func("ln".into(), vec![v.clone()]));
                    let term2 = b('*', diff(&v, var), Ast::Func("ln".into(), vec![u.clone()]));
                    b('*', b('^', u, v.clone()), b('+', term1, term2))
                }
                _ => Ast::Num(0.0),
            }
        }
        Ast::Fact(x) => {
            // d/dx x! = gamma'(x) = gamma(x) * digamma(x)
            let x = &**x;
            b(
                '*',
                Ast::Func("gamma".into(), vec![x.clone()]),
                Ast::Func("digamma".into(), vec![x.clone()]),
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
                "csc" => neg(b('*', f("csc", a0.clone()), f("tan", a0.clone()))),
                "cot" => b('-', Ast::Num(1.0), b('^', f("sin", a0.clone()), Ast::Num(2.0))),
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
                "acosh" => b('/', Ast::Num(1.0), b('-', a0.clone(), Ast::Num(1.0)).sqrt()),
                "atanh" => b(
                    '/',
                    Ast::Num(1.0),
                    b('-', Ast::Num(1.0), b('^', a0.clone(), Ast::Num(2.0))),
                ),
                "exp" => f("exp", a0.clone()),
                "ln" => b('/', d0.clone(), a0.clone()),
                "log" => b('/', d0.clone(), b('*', a0.clone(), Ast::Num(2.302585092994046))), // ln 10
                "sqrt" => b('/', d0.clone(), b('*', Ast::Num(2.0), f("sqrt", a0.clone()))),
                "cbrt" => b(
                    '/',
                    d0.clone(),
                    b('*', Ast::Num(3.0), b('^', a0.clone(), Ast::Num(2.0 / 3.0))),
                ),
                "abs" => b('/', b('*', a0.clone(), d0.clone()), f("abs", a0.clone())),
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
