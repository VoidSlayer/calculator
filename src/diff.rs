//! Symbolic differentiation of expression ASTs.

use crate::engine::Ast;

/// Differentiate an AST with respect to `var`.
pub fn diff(a: &Ast, var: &str) -> Ast {
    match a {
        Ast::Num(_) => Ast::Num(0.0),
        Ast::Ident(s) => Ast::Num(if s == var { 1.0 } else { 0.0 }),
        Ast::Neg(x) => Ast::Neg(diff(x, var)),
        Ast::Bin('+', l, r) => Ast::Bin('+', diff(l, var), diff(r, var)),
        Ast::Bin('-', l, r) => Ast::Bin('-', diff(l, var), diff(r, var)),
        Ast::Bin('*', l, r) => {
            // product rule
            Ast::Bin(
                '+',
                Ast::Bin('*', l.clone(), diff(r, var)),
                Ast::Bin('*', diff(l, var), r.clone()),
            )
        }
        Ast::Bin('/', l, r) => {
            // quotient rule: (l' r - l r') / r^2
            let num = Ast::Bin(
                '-',
                Ast::Bin('*', diff(l, var), r.clone()),
                Ast::Bin('*', l.clone(), diff(r, var)),
            );
            let den = Ast::Bin('^', r.clone(), Ast::Num(2.0));
            Ast::Bin('/', num, den)
        }
        Ast::Bin('%', l, r) => {
            // f mod g, derivative: (f' - (f/g)' g) ... use d/dx (f - g*floor(f/g))
            let q = Ast::Bin('/', l.clone(), r.clone());
            let inner = Ast::Bin(
                '-',
                l.clone(),
                Ast::Bin('*', r.clone(), Ast::Func("floor", vec![q])),
            );
            diff(&inner, var)
        }
        Ast::Bin('^', l, r) => {
            // u^v: u^v (u'/u ln v + v' ln u)
            let u = l.clone();
            let v = r.clone();
            let term1 = Ast::Bin(
                '*',
                Ast::Bin('/', diff(&u, var), u.clone()),
                Ast::Func("ln", vec![v.clone()]),
            );
            let term2 = Ast::Bin(
                '*',
                diff(&v, var),
                Ast::Func("ln", vec![u.clone()]),
            );
            Ast::Bin(
                '*',
                Ast::Bin('^', u, v.clone()),
                Ast::Bin('+', term1, term2),
            )
        }
        Ast::Fact(x) => {
            // d/dx x! = gamma'(x) = gamma(x) * digamma(x)
            Ast::Bin(
                '*',
                Ast::Func("gamma", vec![x.clone()]),
                Ast::Func("digamma", vec![x.clone()]),
            )
        }
        Ast::Func(name, args) => {
            let a0 = &args[0];
            let d0 = diff(a0, var);
            let f = |n: &str, body: Ast| Ast::Func(n.to_string(), vec![body]);
            let rest = &args[1..];
            // 2-arg functions: only handle pow-like via chain when needed
            let body = match name.as_str() {
                "sin" => Ast::Bin('*', Ast::Num(1.0), f("cos", a0.clone())),
                "cos" => Ast::Neg(f("sin", a0.clone())),
                "tan" => Ast::Bin(
                    '/',
                    Ast::Num(1.0),
                    Ast::Bin('^', f("cos", a0.clone()), Ast::Num(2.0)),
                ),
                "sec" => Ast::Bin(
                    '*',
                    f("sec", a0.clone()),
                    f("tan", a0.clone()),
                ),
                "csc" => Ast::Neg(Ast::Bin(
                    '*',
                    f("csc", a0.clone()),
                    f("tan", a0.clone()),
                )),
                "cot" => Ast::Bin(
                    '-',
                    Ast::Num(1.0),
                    Ast::Bin('^', f("sin", a0.clone()), Ast::Num(2.0)),
                ),
                "asin" => Ast::Bin(
                    '/',
                    Ast::Num(1.0),
                    Ast::Bin(
                        '-',
                        Ast::Num(1.0),
                        Ast::Bin('^', a0.clone(), Ast::Num(2.0)),
                    )
                    .sqrt(),
                ),
                "acos" => Ast::Neg(Ast::Bin(
                    '/',
                    Ast::Num(1.0),
                    Ast::Bin(
                        '-',
                        Ast::Num(1.0),
                        Ast::Bin('^', a0.clone(), Ast::Num(2.0)),
                    )
                    .sqrt(),
                )),
                "atan" => Ast::Bin(
                    '/',
                    Ast::Num(1.0),
                    Ast::Bin(
                        '+',
                        Ast::Num(1.0),
                        Ast::Bin('^', a0.clone(), Ast::Num(2.0)),
                    ),
                ),
                "sinh" => f("cosh", a0.clone()),
                "cosh" => f("sinh", a0.clone()),
                "tanh" => Ast::Bin(
                    '-',
                    Ast::Num(1.0),
                    Ast::Bin('^', f("tanh", a0.clone()), Ast::Num(2.0)),
                ),
                "asinh" => Ast::Bin(
                    '/',
                    Ast::Num(1.0),
                    Ast::Bin(
                        '+',
                        Ast::Num(1.0),
                        Ast::Bin('^', a0.clone(), Ast::Num(2.0)),
                    )
                    .sqrt(),
                ),
                "acosh" => Ast::Bin(
                    '/',
                    Ast::Num(1.0),
                    Ast::Bin(
                        '-',
                        a0.clone(),
                        Ast::Num(1.0),
                    )
                    .sqrt(),
                ),
                "atanh" => Ast::Bin(
                    '/',
                    Ast::Num(1.0),
                    Ast::Bin(
                        '-',
                        Ast::Num(1.0),
                        Ast::Bin('^', a0.clone(), Ast::Num(2.0)),
                    ),
                ),
                "exp" => f("exp", a0.clone()),
                "ln" => Ast::Bin('/', diff(a0, var), a0.clone()),
                "log" => Ast::Bin(
                    '/',
                    diff(a0, var),
                    Ast::Bin(
                        '*',
                        a0.clone(),
                        Ast::Num(2.302585092994046), // ln 10
                    ),
                ),
                "sqrt" => Ast::Bin(
                    '/',
                    diff(a0, var),
                    Ast::Bin(
                        '*',
                        Ast::Num(2.0),
                        f("sqrt", a0.clone()),
                    ),
                ),
                "cbrt" => Ast::Bin(
                    '/',
                    diff(a0, var),
                    Ast::Bin(
                        '*',
                        Ast::Num(3.0),
                        Ast::Bin('^', a0.clone(), Ast::Num(2.0 / 3.0)),
                    ),
                ),
                "abs" => Ast::Bin(
                    '/',
                    Ast::Bin(
                        '*',
                        a0.clone(),
                        diff(a0, var),
                    ),
                    f("abs", a0.clone()),
                ),
                "floor" | "ceil" | "round" | "sign" => Ast::Num(0.0),
                "gamma" => Ast::Bin(
                    '*',
                    f("gamma", a0.clone()),
                    f("digamma", a0.clone()),
                ),
                "digamma" => Ast::Num(0.0), // polygamma(1) — not expanded
                _ => {
                    // unknown/2-arg: fall back to numerical hint
                    Ast::Func(name.clone(), vec![a0.clone()])
                }
            };
            // chain rule: f'(a0) * a0'
            let _ = rest;
            Ast::Bin('*', body, d0)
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
