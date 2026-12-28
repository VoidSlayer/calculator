//! Pure expression engine: lexer, parser, evaluator, number formatting.
//!
//! Grammar (precedence low → high):
//!
//! ```text
//! expr    := term (('+' | '-') term)*
//! term    := unary (('*' | '/' | '%') unary)*
//! unary   := ('+' | '-') unary | power
//! power   := primary ('^' unary)?          // right-associative
//! primary := NUMBER | '(' expr ')' | IDENT | IDENT '(' expr (',' expr)* ')'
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
    ArityMismatch { func: String, expected: usize, got: usize },
    DivisionByZero,
    Domain(String),
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::UnexpectedChar(c) => write!(f, "unexpected character '{c}'"),
            CalcError::InvalidNumber(s) => write!(f, "invalid number '{s}'"),
            CalcError::ExpectedToken(what) => write!(f, "expected {what}"),
            CalcError::UnexpectedEnd => write!(f, "unexpected end of input"),
            CalcError::UnknownIdent(s) => write!(f, "unknown name '{s}' (did you mean a function like {s}(...)?"),
            CalcError::UnknownFunc(s) => write!(f, "unknown function '{s}'"),
            CalcError::ArityMismatch { func, expected, got } => {
                write!(f, "{func}() expects {expected} argument(s), got {got}")
            }
            CalcError::DivisionByZero => write!(f, "division by zero"),
            CalcError::Domain(s) => write!(f, "domain error: {s}"),
        }
    }
}

// ============================ Lexer ============================

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Num(f64),
    Ident(String),
    Op(char), // + - * / ^ %
    LParen,
    RParen,
    Comma,
}

pub fn tokenize(input: &str) -> Result<Vec<Token>, CalcError> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut pos = 0;

    while pos < chars.len() {
        let c = chars[pos];
        match c {
            ' ' | '\t' | '\n' => pos += 1,
            '+' | '-' | '*' | '/' | '^' | '%' => {
                tokens.push(Token::Op(c));
                pos += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                pos += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                pos += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                pos += 1;
            }
            '0'..='9' | '.' => {
                let start = pos;
                while pos < chars.len() && (chars[pos].is_ascii_digit() || chars[pos] == '.') {
                    pos += 1;
                }
                let num_str: String = chars[start..pos].iter().collect();
                let num: f64 = num_str
                    .parse()
                    .map_err(|_| CalcError::InvalidNumber(num_str.clone()))?;
                tokens.push(Token::Num(num));
            }
            'a'..='z' | 'A'..='Z' | '_' => {
                let start = pos;
                while pos < chars.len()
                    && (chars[pos].is_ascii_alphanumeric() || chars[pos] == '_')
                {
                    pos += 1;
                }
                let ident: String = chars[start..pos].iter().collect::<String>().to_lowercase();
                tokens.push(Token::Ident(ident));
            }
            _ => return Err(CalcError::UnexpectedChar(c)),
        }
    }
    Ok(tokens)
}

// ============================ Parser / Evaluator ============================

pub struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    vars: &'a HashMap<String, f64>,
    deg_mode: bool,
}

impl<'a> Parser<'a> {
    fn new(tokens: Vec<Token>, vars: &'a HashMap<String, f64>, deg_mode: bool) -> Self {
        Parser { tokens, pos: 0, vars, deg_mode }
    }

    pub fn parse(tokens: Vec<Token>, vars: &'a HashMap<String, f64>, deg_mode: bool) -> Result<f64, CalcError> {
        let mut p = Parser::new(tokens, vars, deg_mode);
        if p.tokens.is_empty() {
            return Err(CalcError::UnexpectedEnd);
        }
        let value = p.parse_expr()?;
        if p.pos < p.tokens.len() {
            return Err(CalcError::ExpectedToken("end of input"));
        }
        Ok(value)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn parse_expr(&mut self) -> Result<f64, CalcError> {
        let mut left = self.parse_term()?;
        loop {
            match self.peek() {
                Some(Token::Op('+')) => {
                    self.pos += 1;
                    left += self.parse_term()?;
                }
                Some(Token::Op('-')) => {
                    self.pos += 1;
                    left -= self.parse_term()?;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<f64, CalcError> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Token::Op('*')) => {
                    self.pos += 1;
                    left *= self.parse_unary()?;
                }
                Some(Token::Op('/')) => {
                    self.pos += 1;
                    let r = self.parse_unary()?;
                    if r == 0.0 {
                        return Err(CalcError::DivisionByZero);
                    }
                    left /= r;
                }
                Some(Token::Op('%')) => {
                    self.pos += 1;
                    let r = self.parse_unary()?;
                    if r == 0.0 {
                        return Err(CalcError::DivisionByZero);
                    }
                    left %= r;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<f64, CalcError> {
        match self.peek() {
            Some(Token::Op('-')) => {
                self.pos += 1;
                Ok(-self.parse_unary()?)
            }
            Some(Token::Op('+')) => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_power(),
        }
    }

    fn parse_power(&mut self) -> Result<f64, CalcError> {
        let base = self.parse_primary()?;
        if matches!(self.peek(), Some(Token::Op('^'))) {
            self.pos += 1;
            let exp = self.parse_unary()?; // right-associative, allows 2^-3
            Ok(base.powf(exp))
        } else {
            Ok(base)
        }
    }

    fn parse_primary(&mut self) -> Result<f64, CalcError> {
        match self.peek().cloned() {
            Some(Token::Num(n)) => {
                self.pos += 1;
                Ok(n)
            }
            Some(Token::LParen) => {
                self.pos += 1;
                let v = self.parse_expr()?;
                match self.peek() {
                    Some(Token::RParen) => {
                        self.pos += 1;
                        Ok(v)
                    }
                    _ => Err(CalcError::ExpectedToken("')'")),
                }
            }
            Some(Token::Ident(name)) => {
                self.pos += 1;
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.pos += 1;
                    let mut args = vec![self.parse_expr()?];
                    while matches!(self.peek(), Some(Token::Comma)) {
                        self.pos += 1;
                        args.push(self.parse_expr()?);
                    }
                    match self.peek() {
                        Some(Token::RParen) => self.pos += 1,
                        _ => return Err(CalcError::ExpectedToken("')'")),
                    }
                    self.eval_func(&name, &args)
                } else {
                    self.lookup(&name)
                }
            }
            Some(Token::RParen) => Err(CalcError::ExpectedToken("an expression")),
            _ => Err(CalcError::ExpectedToken("a number or expression")),
        }
    }

    fn lookup(&self, name: &str) -> Result<f64, CalcError> {
        match name {
            "pi" => Ok(std::f64::consts::PI),
            "e" => Ok(std::f64::consts::E),
            "ans" => self.vars.get("ans").copied().ok_or(CalcError::UnknownIdent(name.to_string())),
            _ => self
                .vars
                .get(name)
                .copied()
                .ok_or(CalcError::UnknownIdent(name.to_string())),
        }
    }

    fn eval_func(&self, name: &str, args: &[f64]) -> Result<f64, CalcError> {
        let d = |f: f64| if self.deg_mode { f.to_degrees() } else { f };
        let to_radians = |f: f64| if self.deg_mode { f.to_radians() } else { f };
        let arity = |expected: usize| {
            if args.len() != expected {
                Err(CalcError::ArityMismatch {
                    func: name.to_string(),
                    expected,
                    got: args.len(),
                })
            } else {
                Ok(())
            }
        };

        if args.len() == 1 {
            arity(1)?;
            let a = args[0];
            return match name {
                "sqrt" => {
                    if a < 0.0 {
                        Err(CalcError::Domain("sqrt of a negative number".into()))
                    } else {
                        Ok(a.sqrt())
                    }
                }
                "sin" => Ok(to_radians(a).sin()),
                "cos" => Ok(to_radians(a).cos()),
                "tan" => Ok(to_radians(a).tan()),
                "asin" => {
                    if a.abs() > 1.0 {
                        Err(CalcError::Domain("asin requires |x| <= 1".into()))
                    } else {
                        Ok(d(a.asin()))
                    }
                }
                "acos" => {
                    if a.abs() > 1.0 {
                        Err(CalcError::Domain("acos requires |x| <= 1".into()))
                    } else {
                        Ok(d(a.acos()))
                    }
                }
                "atan" => Ok(d(a.atan())),
                "log" => {
                    if a <= 0.0 {
                        Err(CalcError::Domain("log requires x > 0".into()))
                    } else {
                        Ok(a.log10())
                    }
                }
                "ln" => {
                    if a <= 0.0 {
                        Err(CalcError::Domain("ln requires x > 0".into()))
                    } else {
                        Ok(a.ln())
                    }
                }
                "exp" => Ok(a.exp()),
                "abs" => Ok(a.abs()),
                "floor" => Ok(a.floor()),
                "ceil" => Ok(a.ceil()),
                "round" => Ok(a.round()),
                "sign" => Ok(a.signum()),
                _ => Err(CalcError::UnknownFunc(name.to_string())),
            };
        }

        if args.len() == 2 {
            arity(2)?;
            return match name {
                "pow" => Ok(args[0].powf(args[1])),
                "min" => Ok(args[0].min(args[1])),
                "max" => Ok(args[0].max(args[1])),
                _ => Err(CalcError::UnknownFunc(name.to_string())),
            };
        }

        Err(CalcError::UnknownFunc(name.to_string()))
    }
}

// ============================ Formatting ============================

pub fn format_num(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "∞".into() } else { "-∞".into() };
    }
    if x == x.trunc() && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{:?}", x)
    }
}

/// Evaluate an expression against a variable store.
pub fn evaluate(input: &str, vars: &HashMap<String, f64>, deg_mode: bool) -> Result<f64, CalcError> {
    let tokens = tokenize(input)?;
    Parser::parse(tokens, vars, deg_mode)
}

// ============================ Tests ============================

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> Result<f64, CalcError> {
        evaluate(s, &HashMap::new(), false)
    }

    #[test]
    fn basic_arithmetic() {
        assert_eq!(ev("2 + 3").unwrap(), 5.0);
        assert_eq!(ev("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(ev("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(ev("10 / 4").unwrap(), 2.5);
        assert_eq!(ev("10 % 3").unwrap(), 1.0);
        assert_eq!(ev("2 ^ 10").unwrap(), 1024.0);
        assert!((ev("2 ^ 3 ^ 2").unwrap() - 512.0).abs() < 1e-9); // right-assoc
        assert!((ev("2 ^ -1").unwrap() - 0.5).abs() < 1e-9);
        assert!((ev("-2 ^ 2").unwrap() + 4.0).abs() < 1e-9); // unary binds looser than ^
        assert_eq!(ev("-5").unwrap(), -5.0);
        assert_eq!(ev("+5").unwrap(), 5.0);
    }

    #[test]
    fn functions_and_constants() {
        assert!((ev("sqrt(2)").unwrap() - 2.0_f64.sqrt()).abs() < 1e-9);
        assert!((ev("pi").unwrap() - std::f64::consts::PI).abs() < 1e-9);
        assert!((ev("sin(0)").unwrap()).abs() < 1e-12);
        assert!((ev("pow(2, 8)").unwrap() - 256.0).abs() < 1e-9);
        assert_eq!(ev("max(3, 7)").unwrap(), 7.0);
        assert_eq!(ev("min(3, 7)").unwrap(), 3.0);
        assert_eq!(ev("abs(-4)").unwrap(), 4.0);
    }

    #[test]
    fn degree_mode() {
        let vars = HashMap::new();
        assert!((evaluate("sin(45)", &vars, true).unwrap() - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-9);
        assert!((evaluate("sin(45)", &vars, false).unwrap() - 45.0_f64.sin()).abs() < 1e-9);
    }

    #[test]
    fn variables() {
        let mut vars: HashMap<String, f64> = HashMap::new();
        let v = evaluate("5", &vars, false).unwrap();
        vars.insert("x".to_string(), v);
        assert_eq!(evaluate("x * 2", &vars, false).unwrap(), 10.0);
    }

    #[test]
    fn errors() {
        assert!(ev("2 +").is_err());
        assert!(ev("(2 + 3").is_err());
        assert!(ev("1 / 0").is_err());
        assert!(ev("foo").is_err());
        assert!(ev("sqrt(-1)").is_err());
        assert!(ev("2 + 3 *").is_err());
    }

    #[test]
    fn formatting() {
        assert_eq!(format_num(4.0), "4");
        assert_eq!(format_num(-4.0), "-4");
        assert_eq!(format_num(0.5), "0.5");
        assert_eq!(format_num(f64::NAN), "NaN");
        assert_eq!(format_num(f64::INFINITY), "∞");
    }
}
