//! Error type for the expression engine.

use std::fmt;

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

