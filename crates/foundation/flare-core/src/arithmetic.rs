//! Arithmetic typed into a number field: `1280 / 2` for half the stage, `45 * 3`, `(100 - 20) / 4`.
//!
//! Numbers with a decimal point and an optional exponent, `+ - * /`, `^` for a power, brackets
//! and signs, with the usual precedence (power before times and divide before plus and minus;
//! power binds right). Spaces are ignored, and `×`, `÷` and the minus sign `−` are read as the
//! operators they look like. One unit a field shows after its number (`°`, `%`, `px`) may be
//! typed at the end and is ignored. Everything that grows has a bound: the text's length and
//! how deeply brackets nest. A result that is not a finite number is an error, never a value.

use thiserror::Error;

#[cfg(test)]
#[path = "arithmetic_tests.rs"]
mod tests;

/// The longest text read, in characters.
pub const MAX_EXPRESSION_CHARS: usize = 256;
/// How deeply brackets (and signs, which nest the same way) may nest.
pub const MAX_DEPTH: usize = 32;

/// Why typed text is not a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ArithmeticError {
    #[error("there is nothing to work out")]
    Empty,
    #[error("the sum is longer than {MAX_EXPRESSION_CHARS} characters")]
    TooLong,
    #[error("brackets nest more than {MAX_DEPTH} deep")]
    TooDeep,
    #[error("{0:?} is not part of a sum")]
    Unexpected(char),
    #[error("the sum ends too soon")]
    Unfinished,
    #[error("a bracket is not closed")]
    Unclosed,
    #[error("the result is not a finite number (a division by zero, or too large)")]
    NotFinite,
}

/// The value of `text`, worked out. See the module for what is understood.
///
/// # Errors
/// See [`ArithmeticError`].
pub fn evaluate(text: &str) -> Result<f64, ArithmeticError> {
    if text.chars().count() > MAX_EXPRESSION_CHARS {
        return Err(ArithmeticError::TooLong);
    }
    let mut chars: Vec<char> = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '−' => '-',
            '×' => '*',
            '÷' => '/',
            other => other,
        })
        .collect();
    strip_unit(&mut chars);
    if chars.is_empty() {
        return Err(ArithmeticError::Empty);
    }
    let mut reader = Reader { chars, at: 0 };
    let value = reader.sum(0)?;
    if let Some(&c) = reader.chars.get(reader.at) {
        return Err(ArithmeticError::Unexpected(c));
    }
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ArithmeticError::NotFinite)
    }
}

/// Takes off one unit a field shows after its number, typed at the end.
fn strip_unit(chars: &mut Vec<char>) {
    match chars.as_slice() {
        [.., '°' | '%'] => {
            chars.pop();
        }
        [.., 'p' | 'P', 'x' | 'X'] => {
            chars.truncate(chars.len() - 2);
        }
        _ => {}
    }
}

/// Reads the characters left to right, by precedence climbing.
struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    /// Terms joined by `+` and `-`.
    fn sum(&mut self, depth: usize) -> Result<f64, ArithmeticError> {
        let mut value = self.product(depth)?;
        while let Some(op @ ('+' | '-')) = self.peek() {
            self.at += 1;
            let next = self.product(depth)?;
            value = if op == '+' {
                value + next
            } else {
                value - next
            };
        }
        Ok(value)
    }

    /// Powers joined by `*` and `/`.
    fn product(&mut self, depth: usize) -> Result<f64, ArithmeticError> {
        let mut value = self.power(depth)?;
        while let Some(op @ ('*' | '/')) = self.peek() {
            self.at += 1;
            let next = self.power(depth)?;
            value = if op == '*' {
                value * next
            } else {
                value / next
            };
        }
        Ok(value)
    }

    /// A signed value, raised to a power that binds to the right.
    fn power(&mut self, depth: usize) -> Result<f64, ArithmeticError> {
        let base = self.signed(depth)?;
        if self.peek() == Some('^') {
            self.at += 1;
            let exponent = self.power(deeper(depth)?)?;
            return Ok(base.powf(exponent));
        }
        Ok(base)
    }

    /// A number or a bracketed sum, with any signs before it.
    fn signed(&mut self, depth: usize) -> Result<f64, ArithmeticError> {
        match self.peek() {
            Some('-') => {
                self.at += 1;
                Ok(-self.signed(deeper(depth)?)?)
            }
            Some('+') => {
                self.at += 1;
                self.signed(deeper(depth)?)
            }
            Some('(') => {
                self.at += 1;
                let value = self.sum(deeper(depth)?)?;
                if self.peek() != Some(')') {
                    return Err(ArithmeticError::Unclosed);
                }
                self.at += 1;
                Ok(value)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.number(),
            Some(c) => Err(ArithmeticError::Unexpected(c)),
            None => Err(ArithmeticError::Unfinished),
        }
    }

    /// Digits with at most one decimal point, and an optional exponent (`1.5e3`).
    fn number(&mut self) -> Result<f64, ArithmeticError> {
        let start = self.at;
        let mut point = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || (c == '.' && !point) {
                point |= c == '.';
                self.at += 1;
            } else {
                break;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            let mark = self.at;
            self.at += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.at += 1;
            }
            if !self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.at = mark;
                return Err(ArithmeticError::Unexpected(self.chars[mark]));
            }
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.at += 1;
            }
        }
        let text: String = self.chars[start..self.at].iter().collect();
        text.parse()
            .map_err(|_| ArithmeticError::Unexpected(self.chars[start]))
    }
}

fn deeper(depth: usize) -> Result<usize, ArithmeticError> {
    (depth < MAX_DEPTH)
        .then_some(depth + 1)
        .ok_or(ArithmeticError::TooDeep)
}
