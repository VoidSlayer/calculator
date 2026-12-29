//! Pure expression engine: lexer, parser, AST, evaluator, formatting.
//!
//! Grammar (precedence low → high):
//!
//! ```text
//! expr    := term (('+' | '-') term)*
//! term    := unary (('*' | '/' | '%') unary)*
//! unary   := ('+' | '-') unary | power
//! power   := postfix ('^' unary)?          // right-associative
//! postfix := primary ('!')*
//! primary := NUMBER | '(' expr ')' | IDENT | IDENT '(' expr (',' expr)* ')' | matrix
//! matrix  := '[' expr (',' expr)* ']'
//! ```

use std::collections::HashMap;
use std::fmt;

// ============================ Errors ============================

#[derive(Debug)]
pub enum CalcError {
    UnexpectedChar(char),
    InvalidNumber(String),
    ExpectedToken(&'static str),
    UnexpectedEnd,
    UnknownIdent(String),
    UnknownFunc(String),
    Arity {
        func: String,
        expected: usize,
        got: usize,
    },
    DivisionByZero,
    Domain(String),
    Shape(String),
    Mismatch,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::UnexpectedChar(c) => write!(f, "unexpected character '{c}'"),
            CalcError::InvalidNumber(s) => write!(f, "invalid number '{s}'"),
            CalcError::ExpectedToken(t) => write!(f, "expected {t}"),
            CalcError::UnexpectedEnd => write!(f, "unexpected end of input"),
            CalcError::UnknownIdent(s) => write!(f, "unknown variable '{s}'"),
            CalcError::UnknownFunc(s) => write!(f, "unknown function '{s}'"),
            CalcError::Arity { func, expected, got } => {
                write!(f, "{func}() takes {expected} argument(s), got {got}")
            }
            CalcError::DivisionByZero => write!(f, "division by zero"),
            CalcError::Domain(s) => write!(f, "domain error: {s}"),
            CalcError::Shape(s) => write!(f, "matrix error: {s}"),
            CalcError::Mismatch => write!(f, "type mismatch (number vs matrix)"),
        }
    }
}

// ============================ Tokens ============================

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
    Comma,
    LBracket,
    RBracket,
    Bang,
}

pub fn tokenize(input: &str) -> Result<Vec<Token>, CalcError> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\n' | '\r' => {}
            '0'..='9' | '.' => {
                let mut num = String::new();
                num.push(c);
                while let Some(&n) = chars.peek() {
                    if n.is_ascii_digit() || n == '.' {
                        num.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                let n: f64 = num
                    .parse()
                    .map_err(|_| CalcError::InvalidNumber(num.clone()))?;
                tokens.push(Token::Num(n));
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                let mut ident = String::new();
                ident.push(c);
                while let Some(&n) = chars.peek() {
                    if n.is_ascii_alphanumeric() || n == '_' {
                        ident.push(n);
                        chars.next();
                    } else {
                        break;
                    }
                }
                tokens.push(Token::Ident(ident));
            }
            '+' | '-' | '*' | '/' | '^' | '%' | '\\' => tokens.push(Token::Op(c)),
            '(' => tokens.push(Token::LParen),
            ')' => tokens.push(Token::RParen),
            ',' => tokens.push(Token::Comma),
            '[' => tokens.push(Token::LBracket),
            ']' => tokens.push(Token::RBracket),
            '!' => tokens.push(Token::Bang),
            _ => return Err(CalcError::UnexpectedChar(c)),
        }
    }
    Ok(tokens)
}

// ============================ AST ============================

#[derive(Debug, Clone, PartialEq)]
pub enum Ast {
    Num(f64),
    Ident(String),
    Neg(Box<Ast>),
    Bin(char, Box<Ast>, Box<Ast>),
    Func(String, Vec<Ast>),
    Fact(Box<Ast>),
    Mat(Vec<Vec<Ast>>),
}

impl Ast {
    /// True if the subtree contains `var`.
    pub fn contains_var(&self, var: &str) -> bool {
        match self {
            Ast::Ident(s) => s == var,
            Ast::Neg(x) | Ast::Fact(x) => x.contains_var(var),
            Ast::Bin(_, l, r) => l.contains_var(var) || r.contains_var(var),
            Ast::Func(_, args) => args.iter().any(|a| a.contains_var(var)),
            Ast::Mat(rows) => rows.iter().any(|r| r.iter().any(|a| a.contains_var(var))),
            Ast::Num(_) => false,
        }
    }
}

// ============================ Parser ============================

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    /// Parse a token stream into an AST.
    pub fn parse(tokens: Vec<Token>) -> Result<Ast, CalcError> {
        if tokens.is_empty() {
            return Err(CalcError::UnexpectedEnd);
        }
        let mut p = Parser { tokens, pos: 0 };
        let ast = p.parse_expr()?;
        if p.pos < p.tokens.len() {
            return Err(CalcError::ExpectedToken("end of input"));
        }
        Ok(ast)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    /// Parse a full expression (stops at `,`, `)`, `]`).
    fn parse_expr(&mut self) -> Result<Ast, CalcError> {
        let mut left = self.parse_term()?;
        while matches!(self.peek(), Some(Token::Op('+') | Token::Op('-'))) {
            let op = match self.next() {
                Some(Token::Op(o)) => o,
                _ => unreachable!(),
            };
            let right = self.parse_term()?;
            left = Ast::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Ast, CalcError> {
        let mut left = self.parse_unary()?;
        while matches!(
            self.peek(),
            Some(Token::Op('*') | Token::Op('/') | Token::Op('%') | Token::Op('\\'))
        ) {
            let op = match self.next() {
                Some(Token::Op(o)) => o,
                _ => unreachable!(),
            };
            let right = self.parse_unary()?;
            left = Ast::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Ast, CalcError> {
        if matches!(self.peek(), Some(Token::Op('+') | Token::Op('-'))) {
            let op = match self.next() {
                Some(Token::Op(o)) => o,
                _ => unreachable!(),
            };
            let a = self.parse_unary()?;
            if op == '-' {
                Ok(Ast::Neg(Box::new(a)))
            } else {
                Ok(a)
            }
        } else {
            self.parse_power()
        }
    }

    fn parse_power(&mut self) -> Result<Ast, CalcError> {
        let base = self.parse_postfix()?;
        if matches!(self.peek(), Some(Token::Op('^'))) {
            self.next();
            let exponent = self.parse_unary()?; // right-associative
            Ok(Ast::Bin('^', Box::new(base), Box::new(exponent)))
        } else {
            Ok(base)
        }
    }

    fn parse_postfix(&mut self) -> Result<Ast, CalcError> {
        let mut a = self.parse_primary()?;
        while matches!(self.peek(), Some(Token::Bang)) {
            self.next();
            a = Ast::Fact(Box::new(a));
        }
        Ok(a)
    }

    fn parse_primary(&mut self) -> Result<Ast, CalcError> {
        match self.peek().cloned() {
            Some(Token::Num(n)) => {
                self.next();
                Ok(Ast::Num(n))
            }
            Some(Token::LParen) => {
                self.next();
                let a = self.parse_expr()?;
                match self.next() {
                    Some(Token::RParen) => Ok(a),
                    _ => Err(CalcError::ExpectedToken(")")),
                }
            }
            Some(Token::LBracket) => {
                self.next();
                if matches!(self.peek(), Some(Token::LBracket)) {
                    // Matrix: one [ ... ] group per row.
                    let mut rows: Vec<Vec<Ast>> = Vec::new();
                    loop {
                        match self.next() {
                            Some(Token::LBracket) => {}
                            _ => return Err(CalcError::ExpectedToken("[")),
                        }
                        let mut cells = vec![self.parse_expr()?];
                        while matches!(self.peek(), Some(Token::Comma)) {
                            self.next();
                            cells.push(self.parse_expr()?);
                        }
                        match self.next() {
                            Some(Token::RBracket) => {}
                            _ => return Err(CalcError::ExpectedToken("]")),
                        }
                        rows.push(cells);
                        if matches!(self.peek(), Some(Token::Comma)) {
                            self.next();
                            continue;
                        }
                        break;
                    }
                    match self.next() {
                        Some(Token::RBracket) => {}
                        _ => return Err(CalcError::ExpectedToken("]")),
                    }
                    Ok(Ast::Mat(rows))
                } else {
                    // Vector: each element is its own row (column vector).
                    let mut rows = vec![vec![self.parse_expr()?]];
                    while matches!(self.peek(), Some(Token::Comma)) {
                        self.next();
                        rows.push(vec![self.parse_expr()?]);
                    }
                    match self.next() {
                        Some(Token::RBracket) => {}
                        _ => return Err(CalcError::ExpectedToken("]")),
                    }
                    Ok(Ast::Mat(rows))
                }
            }
            Some(Token::Ident(name)) => {
                self.next();
                // Function call?
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.next();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        args.push(self.parse_expr()?);
                        while matches!(self.peek(), Some(Token::Comma)) {
                            self.next();
                            args.push(self.parse_expr()?);
                        }
                    }
                    match self.next() {
                        Some(Token::RParen) => {}
                        _ => return Err(CalcError::ExpectedToken(")")),
                    }
                    Ok(Ast::Func(name, args))
                } else {
                    Ok(Ast::Ident(name))
                }
            }
            Some(_) => Err(CalcError::ExpectedToken("a number or expression")),
            None => Err(CalcError::UnexpectedEnd),
        }
    }
}

// ============================ Matrix ============================

#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<f64>, // row-major
}

impl Matrix {
    pub fn new(rows: usize, cols: usize) -> Self {
        Matrix { rows, cols, data: vec![0.0; rows * cols] }
    }

    pub fn from_rows(rows: Vec<Vec<f64>>) -> Result<Self, CalcError> {
        let n = rows.len();
        if n == 0 {
            return Err(CalcError::Shape("empty matrix".into()));
        }
        let m = rows[0].len();
        if m == 0 {
            return Err(CalcError::Shape("empty row".into()));
        }
        for r in &rows {
            if r.len() != m {
                return Err(CalcError::Shape("ragged matrix".into()));
            }
        }
        let mut data = Vec::with_capacity(n * m);
        for r in &rows {
            data.extend(r);
        }
        Ok(Matrix { rows: n, cols: m, data })
    }

    pub fn get(&self, i: usize, j: usize) -> f64 {
        self.data[i * self.cols + j]
    }

    pub fn scale(&self, s: f64) -> Matrix {
        Matrix {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().map(|x| x * s).collect(),
        }
    }

    pub fn add(&self, o: &Matrix, s: f64) -> Result<Matrix, CalcError> {
        if self.rows != o.rows || self.cols != o.cols {
            return Err(CalcError::Shape(format!(
                "shapes {}x{} and {}x{} don't match",
                self.rows, self.cols, o.rows, o.cols
            )));
        }
        Ok(Matrix {
            rows: self.rows,
            cols: self.cols,
            data: self.data.iter().zip(&o.data).map(|(a, b)| a + s * b).collect(),
        })
    }

    pub fn mul(&self, o: &Matrix) -> Result<Matrix, CalcError> {
        if self.cols != o.rows {
            return Err(CalcError::Shape(format!(
                "can't multiply {}x{} by {}x{}",
                self.rows, self.cols, o.rows, o.cols
            )));
        }
        let mut out = Matrix::new(self.rows, o.cols);
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a = self.get(i, k);
                if a == 0.0 {
                    continue;
                }
                for j in 0..o.cols {
                    out.data[i * o.cols + j] += a * o.get(k, j);
                }
            }
        }
        Ok(out)
    }

    pub fn transpose(&self) -> Matrix {
        let mut out = Matrix::new(self.cols, self.rows);
        for i in 0..self.rows {
            for j in 0..self.cols {
                out.data[j * self.rows + i] = self.get(i, j);
            }
        }
        out
    }

    pub fn det(&self) -> f64 {
        let n = self.rows;
        if n != self.cols {
            return 0.0;
        }
        let mut m = self.data.clone();
        let mut det = 1.0;
        for i in 0..n {
            let mut p = i;
            for k in i + 1..n {
                if m[k * n + i].abs() > m[p * n + i].abs() {
                    p = k;
                }
            }
            if m[p * n + i].abs() < 1e-300 {
                return 0.0;
            }
            if p != i {
                for j in 0..n {
                    m.swap(i * n + j, p * n + j);
                }
                det = -det;
            }
            det *= m[i * n + i];
            for k in i + 1..n {
                let f = m[k * n + i] / m[i * n + i];
                for j in i..n {
                    m[k * n + j] -= f * m[i * n + j];
                }
            }
        }
        det
    }

    /// Gauss-Jordan reduction of `[self | aug]` (aug: `self.rows x k` columns).
    fn rref_aug(&self, aug: &mut [f64]) -> usize {
        let n = self.rows;
        let c = self.cols;
        let k = aug.len() / n;
        let w = c + k;
        // Build [self | aug] as a contiguous n x w matrix.
        let mut m = Vec::with_capacity(n * w);
        for i in 0..n {
            for j in 0..c {
                m.push(self.data[i * c + j]);
            }
            for j in 0..k {
                m.push(aug[i * k + j]);
            }
        }
        let mut rank = 0usize;
        // Pivot only over the coefficient columns, never the augmented part.
        for col in 0..c {
            if rank == n {
                break;
            }
            let mut p = rank;
            for i in rank..n {
                if m[i * w + col].abs() > m[p * w + col].abs() {
                    p = i;
                }
            }
            if m[p * w + col].abs() < 1e-12 {
                continue;
            }
            if p != rank {
                for j in 0..w {
                    m.swap(rank * w + j, p * w + j);
                }
            }
            let d = m[rank * w + col];
            for j in 0..w {
                m[rank * w + j] /= d;
            }
            for i in 0..n {
                if i != rank {
                    let f = m[i * w + col];
                    if f != 0.0 {
                        for j in 0..w {
                            m[i * w + j] -= f * m[rank * w + j];
                        }
                    }
                }
            }
            rank += 1;
        }
        for i in 0..n {
            for j in 0..k {
                aug[i * k + j] = m[i * w + c + j];
            }
        }
        rank
    }

    pub fn inv(&self) -> Option<Matrix> {
        if self.rows != self.cols {
            return None;
        }
        let n = self.rows;
        let mut aug: Vec<f64> = (0..n * n).map(|i| if i / n == i % n { 1.0 } else { 0.0 }).collect();
        if self.rref_aug(&mut aug) != n {
            return None;
        }
        Some(Matrix { rows: n, cols: n, data: aug })
    }

    pub fn rank(&self) -> usize {
        let _n = self.rows;
        let mut aug = vec![0.0; 0];
        self.rref_aug(&mut aug)
    }

    /// Solve `self * x = b` where `b` is `n x 1`. Returns the solution column.
    pub fn solve(&self, b: &Matrix) -> Result<Matrix, CalcError> {
        if self.rows != self.cols {
            return Err(CalcError::Shape("A must be square".into()));
        }
        let n = self.rows;
        if b.rows != n {
            return Err(CalcError::Shape(format!("b must have {n} rows")));
        }
        let mut aug = b.data.clone();
        if self.rref_aug(&mut aug) != n {
            return Err(CalcError::Shape("matrix is singular".into()));
        }
        Ok(Matrix {
            rows: n,
            cols: b.cols,
            data: aug,
        })
    }

    /// Integer power, `n >= 0`.
    pub fn pow(&self, n: i64) -> Result<Matrix, CalcError> {
        if self.rows != self.cols {
            return Err(CalcError::Shape("matrix power needs a square matrix".into()));
        }
        let mut result = Matrix::new(self.rows, self.cols);
        for i in 0..self.rows {
            result.data[i * self.cols + i] = 1.0;
        }
        let mut base = self.clone();
        let mut e = n;
        while e > 0 {
            if e & 1 == 1 {
                result = result.mul(&base)?;
            }
            e >>= 1;
            if e > 0 {
                base = base.mul(&base)?;
            }
        }
        Ok(result)
    }
}

// ============================ Value ============================

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Num(f64),
    Mat(Matrix),
}

impl Value {
    pub fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Mat(_) => None,
        }
    }
}

fn neg(v: Value) -> Value {
    match v {
        Value::Num(n) => Value::Num(-n),
        Value::Mat(m) => Value::Mat(m.scale(-1.0)),
    }
}

fn bin(op: char, x: Value, y: Value) -> Result<Value, CalcError> {
    match (op, x, y) {
        ('+', Value::Num(a), Value::Num(b)) => Ok(Value::Num(a + b)),
        ('+', Value::Mat(a), Value::Mat(b)) => a.add(&b, 1.0).map(Value::Mat),
        ('-', Value::Num(a), Value::Num(b)) => Ok(Value::Num(a - b)),
        ('-', Value::Mat(a), Value::Mat(b)) => a.add(&b, -1.0).map(Value::Mat),
        ('*', Value::Num(a), Value::Num(b)) => Ok(Value::Num(a * b)),
        ('*', Value::Mat(a), Value::Mat(b)) => a.mul(&b).map(Value::Mat),
        ('*', Value::Num(a), Value::Mat(b)) => Ok(Value::Mat(b.scale(a))),
        ('*', Value::Mat(a), Value::Num(b)) => Ok(Value::Mat(a.scale(b))),
        ('/', Value::Num(a), Value::Num(b)) => {
            if b == 0.0 {
                Err(CalcError::DivisionByZero)
            } else {
                Ok(Value::Num(a / b))
            }
        }
        ('/', Value::Mat(a), Value::Num(b)) => {
            if b == 0.0 {
                Err(CalcError::DivisionByZero)
            } else {
                Ok(Value::Mat(a.scale(1.0 / b)))
            }
        }
        ('%', Value::Num(a), Value::Num(b)) => {
            if b == 0.0 {
                Err(CalcError::DivisionByZero)
            } else {
                Ok(Value::Num(a % b))
            }
        }
        ('^', Value::Num(a), Value::Num(b)) => Ok(Value::Num(a.powf(b))),
        ('\\', Value::Mat(a), Value::Mat(b)) => a.solve(&b).map(Value::Mat),
        ('^', Value::Mat(a), Value::Num(b)) => {
            if b < 0.0 || b.fract() != 0.0 {
                return Err(CalcError::Domain(
                    "matrix power needs a non-negative integer exponent".into(),
                ));
            }
            a.pow(b as i64).map(Value::Mat)
        }
        _ => Err(CalcError::Mismatch),
    }
}

fn factorial(n: f64) -> Result<f64, CalcError> {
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

/// Evaluate an AST to a Value.
pub fn eval_ast(a: &Ast, vars: &HashMap<String, f64>, deg: bool) -> Result<Value, CalcError> {
    match a {
        Ast::Num(n) => Ok(Value::Num(*n)),
        Ast::Ident(s) => {
            // Variable names are case-insensitive (stored lowercase by assign).
            let lower = s.to_lowercase();
            match vars.get(s).or_else(|| vars.get(&lower)) {
                Some(v) => Ok(Value::Num(*v)),
                None => match lower.as_str() {
                    "pi" => Ok(Value::Num(std::f64::consts::PI)),
                    "e" => Ok(Value::Num(std::f64::consts::E)),
                    _ => Err(CalcError::UnknownIdent(s.clone())),
                },
            }
        },
        Ast::Neg(x) => Ok(neg(eval_ast(x, vars, deg)?)),
        Ast::Bin(op, l, r) => {
            let x = eval_ast(l, vars, deg)?;
            let y = eval_ast(r, vars, deg)?;
            bin(*op, x, y)
        }
        Ast::Fact(x) => match eval_ast(x, vars, deg)? {
            Value::Num(n) => factorial(n).map(Value::Num),
            Value::Mat(_) => Err(CalcError::Mismatch),
        },
        Ast::Func(name, args) => {
            let mut vals = Vec::with_capacity(args.len());
            for arg in args {
                vals.push(eval_ast(arg, vars, deg)?);
            }
            eval_func(name, &vals, deg)
        }
        Ast::Mat(rows) => {
            let mut out = Vec::with_capacity(rows.len());
            for row in rows {
                let mut r = Vec::with_capacity(row.len());
                for cell in row {
                    r.push(eval_ast(cell, vars, deg)?.as_num().ok_or(CalcError::Mismatch)?);
                }
                out.push(r);
            }
            Matrix::from_rows(out).map(Value::Mat)
        }
    }
}

// ============================ Special functions ============================

fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 9] = [
        0.999_999_999_999_809_9, 676.5203681218851, -1259.1392167224028, 771.323_428_777_653_6,
        -176.61502916214059, 12.507343278686905, -0.13857109526572515, 9.9843695780195716e-6,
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

// ============================ Formatting ============================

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

// ============================ Public API ============================

/// Tokenize + parse an expression into an AST.
pub fn parse(input: &str) -> Result<Ast, CalcError> {
    Parser::parse(tokenize(input)?)
}

/// Evaluate an expression to a Value (number or matrix).
pub fn evaluate(
    input: &str,
    vars: &HashMap<String, f64>,
    deg: bool,
) -> Result<Value, CalcError> {
    eval_ast(&parse(input)?, vars, deg)
}

/// Evaluate an expression that must be a number.
pub fn evaluate_num(
    input: &str,
    vars: &HashMap<String, f64>,
    deg: bool,
) -> Result<f64, CalcError> {
    evaluate(input, vars, deg)?.as_num().ok_or(CalcError::Mismatch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(input: &str) -> f64 {
        evaluate_num(input, &HashMap::new(), false).unwrap()
    }

    #[test]
    fn basics() {
        assert_eq!(ev("2+3"), 5.0);
        assert_eq!(ev("2*3+4"), 10.0);
        assert_eq!(ev("2^3^2"), 512.0);
        assert_eq!(ev("-(2+3)"), -5.0);
        assert_eq!(ev("10%3"), 1.0);
        assert_eq!(ev("2^-2"), 0.25);
        assert_eq!(ev("3!!"), 720.0);
    }

    #[test]
    fn functions() {
        assert_eq!(ev("sqrt(16)"), 4.0);
        assert_eq!(ev("sin(0)"), 0.0);
        assert_eq!(ev("ln(e)"), 1.0);
        assert_eq!(ev("log(1000)"), 3.0);
        assert_eq!(ev("abs(-5)"), 5.0);
        assert_eq!(ev("pow(2, 10)"), 1024.0);
        assert_eq!(ev("max(1, 2)"), 2.0);
        assert_eq!(ev("gcd(12, 18)"), 6.0);
        assert_eq!(ev("lcm(4, 6)"), 12.0);
        assert_eq!(ev("comb(5, 2)"), 10.0);
        assert_eq!(ev("perm(5, 2)"), 20.0);
        assert_eq!(ev("nthroot(8, 3)"), 2.0);
        assert_eq!(ev("gamma(5)"), 24.0);
        assert_eq!(ev("5!"), 120.0);
        assert_eq!(ev("hypot(3, 4)"), 5.0);
        assert_eq!(ev("sec(0)"), 1.0);
        assert_eq!(ev("tanh(0)"), 0.0);
    }

    #[test]
    fn comb_perm_huge_no_hang() {
        // k = n must be 1 (previously looped 1e15 times and froze the GUI)
        assert_eq!(ev("comb(1000000000000000, 1000000000000000)"), 1.0);
        // huge middle case must finish fast (inf, not a hang)
        assert_eq!(ev("comb(1000000000000000, 500000000000000)"), f64::INFINITY);
        assert_eq!(ev("perm(1000000000000000, 1000000000000000)"), f64::INFINITY);
        assert_eq!(ev("perm(1000000000000000, 500000000000000)"), f64::INFINITY);
        // huge n with small k: fast and correct to relative 1e-9
        let v = ev("comb(1000000000000000, 2)");
        assert!((v / 5.0e29 - 1.0).abs() < 1e-9);
        let v = ev("perm(1000000000000000, 2)");
        assert!((v / 1.0e30 - 1.0).abs() < 1e-9);
        // small cases stay exact
        assert_eq!(ev("comb(100, 2)"), 4950.0);
        assert_eq!(ev("perm(100, 2)"), 9900.0);
    }

    #[test]
    fn variable_lookup_is_case_insensitive() {
        let mut vars = HashMap::new();
        vars.insert("x".to_string(), 3.0);
        assert_eq!(evaluate_num("X", &vars, false).unwrap(), 3.0);
        assert_eq!(evaluate_num("x", &vars, false).unwrap(), 3.0);
        assert_eq!(evaluate_num("X + 1", &vars, false).unwrap(), 4.0);
        // constants are case-insensitive too
        assert_eq!(evaluate_num("PI", &HashMap::new(), false).unwrap(), std::f64::consts::PI);
        assert_eq!(evaluate_num("E", &HashMap::new(), false).unwrap(), std::f64::consts::E);
    }

    #[test]
    fn deg_mode() {
        let d = evaluate_num("sin(30)", &HashMap::new(), true).unwrap();
        assert!((d - 0.5).abs() < 1e-12);
        let r = evaluate_num("sin(pi/2)", &HashMap::new(), false).unwrap();
        assert!((r - 1.0).abs() < 1e-12);
    }

    #[test]
    fn matrices() {
        let v = evaluate("det([[1,2],[3,4]])", &HashMap::new(), false).unwrap();
        assert_eq!(v.as_num(), Some(-2.0));
        let v = evaluate("[[1,2],[3,4]] * [[1,0],[0,1]]", &HashMap::new(), false).unwrap();
        assert_eq!(v.as_num(), None);
        let v = evaluate("inv([[1,2],[3,4]]) * [[1,2],[3,4]]", &HashMap::new(), false).unwrap();
        let m = match v {
            Value::Mat(m) => m,
            _ => panic!(),
        };
        assert!((m.get(0, 0) - 1.0).abs() < 1e-9);
        assert!((m.get(0, 1)).abs() < 1e-9);
        let v = evaluate("solve([[2,0],[0,3]], [4,9])", &HashMap::new(), false).unwrap();
        let m = match v {
            Value::Mat(m) => m,
            _ => panic!(),
        };
        assert_eq!(m.get(0, 0), 2.0);
        assert_eq!(m.get(1, 0), 3.0);
        let v = evaluate("transpose([[1,2],[3,4]])", &HashMap::new(), false).unwrap();
        let m = match v {
            Value::Mat(m) => m,
            _ => panic!(),
        };
        assert_eq!(m.get(0, 1), 3.0);
        let v = evaluate("rank([[1,2],[2,4]])", &HashMap::new(), false).unwrap();
        assert_eq!(v.as_num(), Some(1.0));
        let v = evaluate("[[1,2],[3,4]]^2", &HashMap::new(), false).unwrap();
        let m = match v {
            Value::Mat(m) => m,
            _ => panic!(),
        };
        assert_eq!(m.get(0, 0), 7.0);
    }

    #[test]
    fn formatting() {
        assert_eq!(format_ast(&parse("2*x").unwrap()), "2x");
        assert_eq!(format_ast(&parse("x^2 + 2*x + 1").unwrap()), "x^2 + 2x + 1");
        assert_eq!(format_ast(&parse("(x+1)^2").unwrap()), "(x + 1)^2");
        assert_eq!(format_ast(&parse("1/(x+1)").unwrap()), "1 / (x + 1)");
        assert_eq!(format_ast(&parse("x - -2").unwrap()), "x + 2");
        assert_eq!(format_ast(&parse("sin(x) * cos(x)").unwrap()), "sin(x)cos(x)");
        assert_eq!(format_ast(&parse("det([[1,2],[3,4]])").unwrap()), "det([[1, 2], [3, 4]])");
    }

    #[test]
    fn errors() {
        assert!(evaluate_num("2+", &HashMap::new(), false).is_err());
        assert!(evaluate_num("1/0", &HashMap::new(), false).is_err());
        assert!(evaluate_num("foo", &HashMap::new(), false).is_err());
        assert!(evaluate_num("sqrt(-1)", &HashMap::new(), false).is_err());
        assert!(evaluate_num("[[1,2],[3]]", &HashMap::new(), false).is_err());
        assert!(evaluate_num("2 + [1,2]", &HashMap::new(), false).is_err());
    }
}

#[cfg(test)]
mod trig1_tests {
    use super::*;

    #[test]
    fn deg_inverse_trig_not_double_converted() {
        // asin(0.5) = 30 degrees; input is a ratio, not an angle.
        let d = evaluate_num("asin(0.5)", &HashMap::new(), true).unwrap();
        assert!((d - 30.0).abs() < 1e-9, "got {d}");
        let d = evaluate_num("acos(0.5)", &HashMap::new(), true).unwrap();
        assert!((d - 60.0).abs() < 1e-9, "got {d}");
        let d = evaluate_num("atan(1)", &HashMap::new(), true).unwrap();
        assert!((d - 45.0).abs() < 1e-9, "got {d}");
        // forward trig still converts input to radians
        let d = evaluate_num("sin(30)", &HashMap::new(), true).unwrap();
        assert!((d - 0.5).abs() < 1e-12);
    }
}

#[cfg(test)]
mod arity_tests {
    use super::*;

    fn eval(expr: &str) -> Result<Value, CalcError> {
        evaluate(expr, &HashMap::new(), false)
    }

    #[test]
    fn wrong_arity_returns_error_not_panic() {
        // pow(2) panics today (args[1] out of bounds)
        assert!(matches!(eval("pow(2)"), Err(CalcError::Arity { .. })));
        // 0-arg calls
        assert!(matches!(eval("sqrt()"), Err(CalcError::Arity { .. })));
        assert!(matches!(eval("det()"), Err(CalcError::Arity { .. })));
        assert!(matches!(eval("sin()"), Err(CalcError::Arity { .. })));
        // too many args
        assert!(matches!(eval("pow(1,2,3)"), Err(CalcError::Arity { .. })));
        assert!(matches!(eval("sqrt(1,2)"), Err(CalcError::Arity { .. })));
        assert!(matches!(eval("gcd(1,2,3)"), Err(CalcError::Arity { .. })));
        assert!(matches!(eval("det([[1,2],[3,4]],5)"), Err(CalcError::Arity { .. })));
    }

    #[test]
    fn correct_arity_still_works() {
        assert_eq!(eval("pow(2,10)").unwrap(), Value::Num(1024.0));
        assert_eq!(eval("sqrt(16)").unwrap(), Value::Num(4.0));
        assert_eq!(eval("gcd(12,18)").unwrap(), Value::Num(6.0));
        assert_eq!(eval("det([[1,2],[3,4]])").unwrap(), Value::Num(-2.0));
    }
}


#[cfg(test)]
mod rref_panic_tests {
    use super::*;

    #[test]
    fn rank_wide_row_does_not_panic() {
        // rank([[0,1]]) panics today (extra row swap reads past the buffer)
        let m = Matrix::from_rows(vec![vec![0.0, 1.0]]).unwrap();
        assert_eq!(m.rank(), 1);
        let m = Matrix::from_rows(vec![vec![0.0, 1.0], vec![0.0, 2.0]]).unwrap();
        assert_eq!(m.rank(), 1);
    }

    #[test]
    fn solve_singular_does_not_panic() {
        // solve([[1,1],[1,1]], [1,2]) panics today
        let a = Matrix::from_rows(vec![vec![1.0, 1.0], vec![1.0, 1.0]]).unwrap();
        let b = Matrix::from_rows(vec![vec![1.0], vec![2.0]]).unwrap();
        assert!(a.solve(&b).is_err());
    }

    #[test]
    fn solve_consistent_still_works() {
        let a = Matrix::from_rows(vec![vec![2.0, 0.0], vec![0.0, 3.0]]).unwrap();
        let b = Matrix::from_rows(vec![vec![4.0], vec![9.0]]).unwrap();
        let x = a.solve(&b).unwrap();
        assert_eq!(x.data, vec![2.0, 3.0]);
    }
}

#[cfg(test)]
mod format_num_tests {
    use super::*;

    #[test]
    fn integers_without_dot() {
        assert_eq!(format_num(5.0), "5");
        assert_eq!(format_num(-5.0), "-5");
        assert_eq!(format_num(0.0), "0");
        assert_eq!(format_num(123.0), "123");
        assert_eq!(format_num(1e14), "100000000000000");
    }

    #[test]
    fn small_values_not_zero() {
        let s = format_num(0.0000001);
        assert_ne!(s, "0", "small value must not display as 0");
        assert_eq!(s.parse::<f64>().unwrap(), 0.0000001);
    }

    #[test]
    fn regular_values_unchanged() {
        assert_eq!(format_num(2.5), "2.5");
        assert_eq!(format_num(1.0 / 3.0), "0.333333");
        assert_eq!(format_num(-0.0001), "-0.0001");
    }
}
