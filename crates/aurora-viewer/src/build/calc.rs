// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llmath/llcalc.cpp, llmath/llcalc.h, llmath/llcalcparser.cpp,
//   llmath/llcalcparser.h
//     Copyright 2008 Aimee Walton
//     Copyright (C) 2008, Linden Research, Inc.
//     originally LGPL 2.1 only
//     with changes by Ansariel Hiller (FS:Ansariel, FIRE-14618, radian
//     functions)
//   llmath/llmath.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Expression evaluator of the number fields: a sum typed in one is worked
//! out (LLLineEditor::evaluateFloat).
//!
//! Port of LLCalc / LLCalcParser (indra/llmath/llcalc.cpp, llcalcparser.h,
//! originally LGPL 2.1): the same Boost.Spirit grammar rewritten as a
//! recursive descent parser, evaluated in `f32` like the C++ code. Trig
//! functions take and return degrees (`SIN`, `ASIN`…), their `…R` variants
//! work in radians (FIRE-14618).

use std::f32::consts::PI;

const DEG_TO_RAD: f32 = PI / 180.0;
const RAD_TO_DEG: f32 = 180.0 / PI;

/// Constants of LLCalc::LLCalc (llmath.h values).
fn constant(name: &str) -> Option<f32> {
    Some(match name {
        "PI" => PI,
        "TWO_PI" => 2.0 * PI,
        "PI_BY_TWO" => PI / 2.0,
        "SQRT_TWO_PI" => 2.506_628_3,
        "SQRT2" => std::f32::consts::SQRT_2,
        "SQRT3" => 1.732_050_8,
        "DEG_TO_RAD" => DEG_TO_RAD,
        "RAD_TO_DEG" => RAD_TO_DEG,
        "GRAVITY" => -9.8,
        _ => return None,
    })
}

/// Evaluates `expr` like LLCalc::evalString: case-insensitive, spaces
/// ignored between tokens, an optional leading `=`. `None` on any syntax or
/// domain error (Firestorm then says "Calculation Failed").
pub fn eval(expr: &str) -> Option<f32> {
    let upper = expr.to_uppercase();
    let mut p = Parser {
        s: upper.as_bytes(),
        pos: 0,
    };
    p.eat(b'=');
    let value = p.expression()?;
    p.skip_ws();
    (p.pos == p.s.len()).then_some(value)
}

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn skip_ws(&mut self) {
        while self.s.get(self.pos).is_some_and(u8::is_ascii_whitespace) {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.s.get(self.pos).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// expression = term (('+' | '-') term)*
    fn expression(&mut self) -> Option<f32> {
        let mut v = self.term()?;
        loop {
            if self.eat(b'+') {
                v += self.term()?;
            } else if self.eat(b'-') {
                v -= self.term()?;
            } else {
                return Some(v);
            }
        }
    }

    /// term = power (('*' | '/' | '%') power)*
    fn term(&mut self) -> Option<f32> {
        let mut v = self.power()?;
        loop {
            if self.eat(b'*') {
                v *= self.power()?;
            } else if self.eat(b'/') {
                v /= self.power()?;
            } else if self.eat(b'%') {
                v %= self.power()?;
            } else {
                return Some(v);
            }
        }
    }

    /// power = unary ('^' unary)*, left-associative like the Spirit rule.
    fn power(&mut self) -> Option<f32> {
        let mut v = self.unary()?;
        while self.eat(b'^') {
            v = v.powf(self.unary()?);
        }
        Some(v)
    }

    /// unary = '+'? factor | '-' factor
    fn unary(&mut self) -> Option<f32> {
        if self.eat(b'-') {
            return self.factor().map(|v| -v);
        }
        self.eat(b'+');
        self.factor()
    }

    /// factor = number | group | function | constant, NaN = domain error.
    fn factor(&mut self) -> Option<f32> {
        let v = match self.peek()? {
            b'0'..=b'9' | b'.' => self.number()?,
            b'(' => {
                self.pos += 1;
                let v = self.expression()?;
                self.eat(b')').then_some(v)?
            }
            c if c.is_ascii_alphabetic() || c == b'_' => self.identifier()?,
            _ => return None,
        };
        (!v.is_nan()).then_some(v)
    }

    /// Unsigned real (Spirit `ureal_p`): `1`, `1.`, `.5`, `1.5E-3`.
    fn number(&mut self) -> Option<f32> {
        let start = self.pos;
        let digits = |p: &mut Self| {
            let from = p.pos;
            while p.s.get(p.pos).is_some_and(u8::is_ascii_digit) {
                p.pos += 1;
            }
            p.pos - from
        };
        let int = digits(self);
        let mut frac = 0;
        if self.s.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            frac = digits(self);
        }
        if int + frac == 0 {
            return None;
        }
        // The exponent only counts when digits follow it.
        if self.s.get(self.pos) == Some(&b'E') {
            let save = self.pos;
            self.pos += 1;
            if matches!(self.s.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if digits(self) == 0 {
                self.pos = save;
            }
        }
        std::str::from_utf8(&self.s[start..self.pos]).ok()?.parse().ok()
    }

    /// A function call or a constant (LLCalcParser::lookup).
    fn identifier(&mut self) -> Option<f32> {
        let start = self.pos;
        while self.s.get(self.pos).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
            self.pos += 1;
        }
        let name = std::str::from_utf8(&self.s[start..self.pos]).ok()?;
        if !self.eat(b'(') {
            return constant(name);
        }
        let a = self.expression()?;
        let v = match name {
            "ATAN2" | "MIN" | "MAX" => {
                if !self.eat(b',') {
                    return None;
                }
                let b = self.expression()?;
                match name {
                    "ATAN2" => a.atan2(b),
                    "MIN" => a.min(b),
                    _ => a.max(b),
                }
            }
            "SIN" => (DEG_TO_RAD * a).sin(),
            "COS" => (DEG_TO_RAD * a).cos(),
            "TAN" => (DEG_TO_RAD * a).tan(),
            "ASIN" => a.asin() * RAD_TO_DEG,
            "ACOS" => a.acos() * RAD_TO_DEG,
            "ATAN" => a.atan() * RAD_TO_DEG,
            "SINR" => a.sin(),
            "COSR" => a.cos(),
            "TANR" => a.tan(),
            "ASINR" => a.asin(),
            "ACOSR" => a.acos(),
            "ATANR" => a.atan(),
            "SQRT" => a.sqrt(),
            "LOG" => a.ln(),
            "EXP" => a.exp(),
            "ABS" => a.abs(),
            "FLR" => a.floor(),
            "CEIL" => a.ceil(),
            _ => return None,
        };
        self.eat(b')').then_some(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(s: &str, wanted: f32) -> bool {
        eval(s).is_some_and(|v| (v - wanted).abs() <= wanted.abs() * 1e-5)
    }

    #[test]
    fn arithmetic_and_precedence() {
        assert!(is("2+2", 4.0));
        assert!(is("2 + 3 * 4", 14.0));
        assert!(is("(2+3)*4", 20.0));
        assert!(is("1/3", 1.0 / 3.0));
        assert!(is("7 % 3", 1.0));
        assert!(is("=2^10", 1024.0));
        // Unary minus binds tighter than ^, as in the Spirit grammar.
        assert!(is("-2^2", 4.0));
        assert!(is("2^-1", 0.5));
        assert!(is("1e3 + .5", 1000.5));
    }

    #[test]
    fn functions_and_constants() {
        assert!(is("sin(2+2)", 0.069_756_5));
        assert!(is("SINR(PI/2)", 1.0));
        assert!(is("atan2(1, 1)", std::f32::consts::FRAC_PI_4));
        assert!(is("max(3, min(10, 7))", 7.0));
        assert!(is("sqrt2 * sqrt2", 2.0));
        assert!(is("flr(2.7) + ceil(0.2)", 3.0));
        assert!(is("acos(0)", 90.0));
    }

    #[test]
    fn errors() {
        for bad in ["", "2+", "foo", "sin(1", "2 2", "--2", "sqrt(-1)"] {
            assert_eq!(eval(bad), None, "{bad}");
        }
        assert_eq!(eval("1/0"), Some(f32::INFINITY));
    }
}
