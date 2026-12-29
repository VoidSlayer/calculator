//! Lexer (tokenize), AST, and recursive-descent parser.

use super::error::CalcError;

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
