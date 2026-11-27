//! Expression tokenizer and recursive-descent evaluator.

use super::{CalcError, finite};

/// Evaluates an expression.
pub fn eval(input: &str) -> Result<f64, CalcError> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err(CalcError::Empty);
    }
    let mut p = Parser { tokens, pos: 0 };
    let v = p.expr()?;
    if let Some(t) = p.tokens.get(p.pos) {
        return Err(CalcError::Syntax(t.at));
    }
    finite(v)
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    at: usize,
}

fn tokenize(s: &str) -> Result<Vec<Token>, CalcError> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let at = i;
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            // exponent only when digits follow: `2e` stays 2·e
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                let mut j = i + 1;
                if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                    j += 1;
                }
                if j < b.len() && b[j].is_ascii_digit() {
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let v: f64 = s[at..i].parse().map_err(|_| CalcError::Syntax(at))?;
            out.push(Token {
                tok: Tok::Num(v),
                at,
            });
            continue;
        }
        if c.is_ascii_alphabetic() {
            while i < b.len() && b[i].is_ascii_alphabetic() {
                i += 1;
            }
            out.push(Token {
                tok: Tok::Ident(s[at..i].to_ascii_lowercase()),
                at,
            });
            continue;
        }
        let ch = s[i..].chars().next().ok_or(CalcError::Syntax(at))?;
        i += ch.len_utf8();
        let tok = match ch {
            '+' => Tok::Op('+'),
            '-' | '−' => Tok::Op('-'),
            '*' if b.get(i) == Some(&b'*') => {
                i += 1;
                Tok::Op('^')
            }
            '*' | '×' | '·' => Tok::Op('*'),
            '/' | '÷' => Tok::Op('/'),
            '%' => Tok::Op('%'),
            '^' => Tok::Op('^'),
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            'π' => Tok::Ident("pi".into()),
            _ => return Err(CalcError::Syntax(at)),
        };
        out.push(Token { tok, at });
    }
    Ok(out)
}

// ---- parser ----------------------------------------------------------------

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos).map(|t| &t.tok)
    }

    fn here(&self) -> usize {
        self.tokens
            .get(self.pos)
            .or(self.tokens.last())
            .map_or(0, |t| t.at)
    }

    fn eat_op(&mut self, ops: &[char]) -> Option<char> {
        match self.peek() {
            Some(Tok::Op(c)) if ops.contains(c) => {
                let c = *c;
                self.pos += 1;
                Some(c)
            }
            _ => None,
        }
    }

    fn expr(&mut self) -> Result<f64, CalcError> {
        let mut v = self.term()?;
        while let Some(op) = self.eat_op(&['+', '-']) {
            let r = self.term()?;
            v = if op == '+' { v + r } else { v - r };
        }
        Ok(v)
    }

    fn term(&mut self) -> Result<f64, CalcError> {
        let mut v = self.unary()?;
        loop {
            if let Some(op) = self.eat_op(&['*', '/', '%']) {
                let r = self.unary()?;
                v = match op {
                    '*' => v * r,
                    _ if r == 0.0 => return Err(CalcError::DivisionByZero),
                    '/' => v / r,
                    _ => v % r,
                };
            } else if matches!(self.peek(), Some(Tok::Num(_) | Tok::Ident(_) | Tok::LParen)) {
                // implicit multiplication: 2pi, 3(4+1), (1+2)(3)
                v *= self.power()?;
            } else {
                return Ok(v);
            }
        }
    }

    fn unary(&mut self) -> Result<f64, CalcError> {
        match self.eat_op(&['-', '+']) {
            Some('-') => Ok(-self.unary()?),
            Some(_) => self.unary(),
            None => self.power(),
        }
    }

    fn power(&mut self) -> Result<f64, CalcError> {
        let base = self.primary()?;
        if self.eat_op(&['^']).is_some() {
            let exp = self.unary()?; // right-assoc; allows 2^-1
            return finite(base.powf(exp));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Result<f64, CalcError> {
        let at = self.here();
        let Some(tok) = self.tokens.get(self.pos).map(|t| t.tok.clone()) else {
            return Err(CalcError::Syntax(at));
        };
        self.pos += 1;
        match tok {
            Tok::Num(v) => Ok(v),
            Tok::LParen => {
                let v = self.expr()?;
                if self.peek() == Some(&Tok::RParen) {
                    self.pos += 1;
                    Ok(v)
                } else {
                    Err(CalcError::Syntax(self.here()))
                }
            }
            Tok::Ident(name) => match name.as_str() {
                "pi" => Ok(std::f64::consts::PI),
                "e" => Ok(std::f64::consts::E),
                _ => {
                    let f = function(&name).ok_or(CalcError::UnknownName(name))?;
                    let arg = self.power()?;
                    finite(f(arg))
                }
            },
            Tok::Op(_) | Tok::RParen => Err(CalcError::Syntax(at)),
        }
    }
}

fn snap(v: f64) -> f64 {
    if v.abs() < 1e-15 { 0.0 } else { v }
}

fn function(name: &str) -> Option<fn(f64) -> f64> {
    Some(match name {
        "sqrt" => f64::sqrt,
        "abs" => f64::abs,
        "ln" => f64::ln,
        "log" => f64::log10,
        "sin" => |x: f64| snap(x.sin()),
        "cos" => |x: f64| snap(x.cos()),
        "tan" => |x: f64| snap(x.tan()),
        "round" => f64::round,
        "floor" => f64::floor,
        "ceil" => f64::ceil,
        _ => return None,
    })
}
