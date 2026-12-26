//! Strict decimal parsing. Money crosses every boundary as text (or as integer minor units), so
//! this is the one place a value enters: no floats, no locale separators, nothing rounded.
//!
//! Grammar: `[+-]? (digits [. digits?] | . digits) ([eE] [+-]? digits)?`, ASCII only, no spaces,
//! at most 28 decimal places and ±(2^96 − 1) once the exponent is applied. `1e3`, `-0.50` and
//! `.5` parse; `1,000`, `1_000`, ` 1`, `NaN`, `Infinity` and `0x10` don't.

use rust_decimal::Decimal;

use crate::error::{Error, Result};
use crate::wide::{Exact, Wide};

/// The longest input accepted: generous for any real amount, and bounds the work.
pub const MAX_LEN: usize = 256;

fn fail(reason: impl Into<String>) -> Error {
    Error::Parse {
        reason: reason.into(),
    }
}

#[allow(clippy::too_many_lines)] // A hand-written scanner reads best in one piece.
/// Parses a decimal exactly. Trailing zeros are kept (`1.50` has scale 2).
pub fn parse_decimal(s: &str) -> Result<Decimal> {
    if s.is_empty() {
        return Err(fail("empty"));
    }
    if s.len() > MAX_LEN {
        return Err(fail(format!("longer than {MAX_LEN} characters")));
    }
    let b = s.as_bytes();
    let mut i = 0;
    let neg = match b[0] {
        b'-' => {
            i = 1;
            true
        }
        b'+' => {
            i = 1;
            false
        }
        _ => false,
    };
    let mut mag = Wide::ZERO;
    let mut digits = 0usize;
    let mut frac = 0i64;
    let mut seen_point = false;
    let mut seen_digit = false;
    while i < b.len() {
        match b[i] {
            c @ b'0'..=b'9' => {
                seen_digit = true;
                // Leading zeros carry no information: don't let them count against the limit.
                if !(mag.is_zero() && c == b'0') {
                    digits += 1;
                }
                if digits > 60 {
                    return Err(fail("too many digits"));
                }
                mag = mag
                    .mul_small(10)
                    .and_then(|m| m.add(Wide::from_u128(u128::from(c - b'0'))))
                    .map_err(|_| fail("too many digits"))?;
                if seen_point {
                    frac += 1;
                }
            }
            b'.' if !seen_point => seen_point = true,
            b'e' | b'E' => break,
            c => {
                return Err(fail(format!(
                    "unexpected {:?} at {i}",
                    char::from(c).escape_default().to_string()
                )));
            }
        }
        i += 1;
    }
    if !seen_digit {
        return Err(fail("no digits"));
    }
    let mut exp = 0i64;
    if i < b.len() {
        // The exponent.
        i += 1;
        let eneg = match b.get(i) {
            Some(b'-') => {
                i += 1;
                true
            }
            Some(b'+') => {
                i += 1;
                false
            }
            _ => false,
        };
        if i >= b.len() {
            return Err(fail("exponent has no digits"));
        }
        for &c in &b[i..] {
            if !c.is_ascii_digit() {
                return Err(fail("exponent must be digits"));
            }
            exp = exp * 10 + i64::from(c - b'0');
            if exp > 100 {
                return Err(fail("exponent out of range"));
            }
        }
        if eneg {
            exp = -exp;
        }
    }
    let scale = frac - exp;
    let (mag, scale) = if scale < 0 {
        let p =
            Wide::pow10(u32::try_from(-scale).unwrap_or(u32::MAX)).map_err(|_| Error::Overflow)?;
        (mag.mul(p).map_err(|_| Error::Overflow)?, 0)
    } else {
        (mag, u32::try_from(scale).map_err(|_| Error::Precision)?)
    };
    let exact = Exact {
        neg: neg && !mag.is_zero(),
        mag,
        scale,
    };
    // Keep the written scale: a value needing more than 28 places is an error, not a rounding.
    exact.to_decimal().map_err(|e| match e {
        Error::Precision => fail("more than 28 decimal places"),
        Error::Overflow => fail("out of range (about ±7.9e28)"),
        e => e,
    })
}

/// A decimal as plain text: no exponent, trailing zeros kept, `-0` written `0`.
pub fn format_decimal(d: Decimal) -> String {
    if d.is_zero() && d.is_sign_negative() {
        let mut z = d;
        z.set_sign_positive(true);
        return z.to_string();
    }
    d.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts() {
        for (s, want) in [
            ("0", "0"),
            ("1.50", "1.50"),
            ("-0.5", "-0.5"),
            ("+3", "3"),
            (".5", "0.5"),
            ("5.", "5"),
            ("1e3", "1000"),
            ("1.5E-2", "0.015"),
            ("12.30e1", "123.0"),
            ("-0", "0"),
            (
                "0.0000000000000000000000000001",
                "0.0000000000000000000000000001",
            ),
            (
                "79228162514264337593543950335",
                "79228162514264337593543950335",
            ),
            (
                "000000000000000000000000000000000000000000000000000000000000000001.5",
                "1.5",
            ),
        ] {
            assert_eq!(format_decimal(parse_decimal(s).unwrap()), want, "{s}");
        }
    }

    #[test]
    fn rejects() {
        for s in [
            "",
            "-",
            "+",
            ".",
            "e3",
            "1e",
            "1e+",
            "1.2.3",
            "1,000",
            "1_000",
            " 1",
            "1 ",
            "NaN",
            "Infinity",
            "0x10",
            "١",
            "1e101",
            "--1",
            "1-",
            "0.00000000000000000000000000001",
            "79228162514264337593543950336",
            "1e29",
        ] {
            assert!(parse_decimal(s).is_err(), "{s:?} parsed");
        }
    }
}
