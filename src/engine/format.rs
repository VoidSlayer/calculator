//! Formatting: numbers, ASTs, matrices, and Values.

use super::matrix::Matrix;
use super::parser::Ast;
use super::Value;

pub fn format_num(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    // Integers print without a decimal point.
    if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{n:.0}");
    }
    // Small or large magnitudes use scientific notation so no
    // significant digits are lost.
    if n.abs() < 1e-4 || n.abs() >= 1e15 {
        return format!("{n:e}");
    }
    let s = format!("{n:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

// Binding levels: add=1, mul=2, pow/neg=3, atom=4.
// A node printed in context `ctx` gets parens if it binds looser than ctx.
fn level_of(a: &Ast) -> usize {
    match a {
        Ast::Bin(op, _, _) => match op {
            '+' | '-' => 1,
            '^' => 3,
            _ => 2,
        },
        Ast::Neg(_) => 3,
        _ => 4,
    }
}

fn show(a: &Ast, ctx: usize) -> String {
    let s = fmt_node(a, ctx);
    if level_of(a) < ctx {
        format!("({s})")
    } else {
        s
    }
}

fn fmt_node(a: &Ast, _ctx: usize) -> String {
    match a {
        Ast::Num(n) => {
            if *n == n.trunc() && n.abs() < 1e15 {
                format!("{}", *n as i64)
            } else {
                format_num(*n)
            }
        }
        Ast::Ident(s) => s.clone(),
        Ast::Neg(x) => format!("-{}", show(x, 4)),
        Ast::Bin(op, l, r) => {
            let (lctx, rctx) = match op {
                '+' => (1usize, 1usize),
                '-' => (1usize, 2usize),
                '*' => (2usize, 2usize),
                '/' | '%' => (2usize, 3usize),
                '^' => (3usize, 3usize),
                _ => (1usize, 1usize),
            };
            let ls = show(l, lctx);
            let rs = show(r, rctx);
            // collapse double negatives: a + (-b) -> a - b, a - (-b) -> a + b
            if let Ast::Neg(x) = &**r {
                let xs = show(x, rctx);
                return match op {
                    '+' => format!("{ls} - {xs}"),
                    '-' => format!("{ls} + {xs}"),
                    _ => format!("{ls} {op} -{xs}"),
                };
            }
            match op {
                '*' => {
                    // pretty: 2x, 2sin(x), xy
                    let l_atom = matches!(&**l, Ast::Num(_) | Ast::Ident(_) | Ast::Fact(_) | Ast::Func(_, _) | Ast::Mat(_));
                    let r_atom = matches!(&**r, Ast::Ident(_) | Ast::Fact(_) | Ast::Func(_, _) | Ast::Mat(_) | Ast::Neg(_));
                    if l_atom && r_atom && !matches!(&**l, Ast::Mat(_)) && !matches!(&**r, Ast::Mat(_)) {
                        let ls = if let Ast::Num(n) = &**l {
                            if *n == n.trunc() && n.abs() < 1e15 {
                                format!("{}", *n as i64)
                            } else {
                                format_num(*n)
                            }
                        } else {
                            ls
                        };
                        return format!("{ls}{rs}");
                    }
                    format!("{ls} * {rs}")
                }
                _ => {
                    if *op == '^' {
                        format!("{ls}{op}{rs}")
                    } else {
                        format!("{ls} {op} {rs}")
                    }
                }
            }
        }
        Ast::Func(name, args) => {
            let inner: Vec<String> = args.iter().map(|a| show(a, 0)).collect();
            format!("{}({})", name, inner.join(", "))
        }
        Ast::Fact(x) => format!("{}!", show(x, 4)),
        Ast::Mat(rows) => {
            let r: Vec<String> = rows
                .iter()
                .map(|row| format!("[{}]", row.iter().map(|a| show(a, 0)).collect::<Vec<_>>().join(", ")))
                .collect();
            format!("[{}]", r.join(", "))
        }
    }
}

/// Format an AST with minimal parentheses.
pub fn format_ast(a: &Ast) -> String {
    show(a, 0)
}

pub fn format_matrix(m: &Matrix) -> String {
    let rows: Vec<String> = (0..m.rows)
        .map(|i| {
            let cells: Vec<String> = (0..m.cols).map(|j| format_num(m.get(i, j))).collect();
            format!("[{}]", cells.join(", "))
        })
        .collect();
    format!("[{}]", rows.join(",\n          "))
}

pub fn format_value(v: &Value) -> String {
    match v {
        Value::Num(n) => format_num(*n),
        Value::Mat(m) => format_matrix(m),
    }
}
