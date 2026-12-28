//! calculator — a small scientific calculator written in pure Rust.
//!
//! - [`engine`]: expression lexer/parser/evaluator (no dependencies)
//! - [`repl`]: interactive terminal REPL
//! - [`gui`]: GUI front-end (egui/eframe)

pub mod engine;
pub mod gui;
pub mod repl;

use std::collections::HashMap;

/// Calculator state: variable store and angle mode.
#[derive(Default)]
pub struct Calc {
    /// User variables plus the reserved `ans` (last result).
    pub vars: HashMap<String, f64>,
    /// If true, trig functions take/return degrees.
    pub deg_mode: bool,
}

impl Calc {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluate an expression in the current variable/angle-mode context.
    pub fn eval(&self, input: &str) -> Result<f64, engine::CalcError> {
        let tokens = engine::tokenize(input)?;
        engine::Parser::parse(tokens, &self.vars, self.deg_mode)
    }

    /// Store a variable (lowercased name).
    pub fn assign(&mut self, name: &str, value: f64) {
        self.vars.insert(name.to_lowercase(), value);
    }

    /// Remove a variable, returning its value if present.
    pub fn remove_var(&mut self, name: &str) -> Option<f64> {
        self.vars.remove(&name.to_lowercase())
    }

    /// Set angle mode (true = degrees).
    pub fn set_deg(&mut self, deg: bool) {
        self.deg_mode = deg;
    }

    /// Clear all user variables (keeps `ans`).
    pub fn clear_vars(&mut self) {
        let ans = self.vars.remove("ans");
        self.vars.clear();
        if let Some(a) = ans {
            self.vars.insert("ans".into(), a);
        }
    }
}
