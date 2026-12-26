//! Rounding: every mode, to decimal places or to any increment, exactly.

use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::wide;

/// How to round a value that lies between two representable results.
///
/// "Up" and "down" are by magnitude (away from and towards zero), as in Java's `RoundingMode`
/// and Python's `decimal`; "ceiling" and "floor" are by sign. The `half*` modes round to the
/// nearer result and differ only on an exact tie.
///
/// | Mode | 2.5 | -2.5 | 2.4 | 2.6 | 2.1 | -2.1 |
/// |---|---|---|---|---|---|---|
/// | `HalfEven` | 2 | -2 | 2 | 3 | 2 | -2 |
/// | `HalfUp` | 3 | -3 | 2 | 3 | 2 | -2 |
/// | `HalfDown` | 2 | -2 | 2 | 3 | 2 | -2 |
/// | `HalfCeiling` | 3 | -2 | 2 | 3 | 2 | -2 |
/// | `HalfFloor` | 2 | -3 | 2 | 3 | 2 | -2 |
/// | `Up` | 3 | -3 | 3 | 3 | 3 | -3 |
/// | `Down` | 2 | -2 | 2 | 2 | 2 | -2 |
/// | `Ceiling` | 3 | -2 | 3 | 3 | 3 | -2 |
/// | `Floor` | 2 | -3 | 2 | 2 | 2 | -3 |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RoundingMode {
    /// Nearest; ties to the even neighbour (banker's rounding). Python's `ROUND_HALF_EVEN`.
    #[default]
    HalfEven,
    /// Nearest; ties away from zero (commercial rounding). Python's `ROUND_HALF_UP`.
    HalfUp,
    /// Nearest; ties towards zero. Python's `ROUND_HALF_DOWN`.
    HalfDown,
    /// Nearest; ties towards positive infinity. ECMA-402's `halfCeil`.
    HalfCeiling,
    /// Nearest; ties towards negative infinity. ECMA-402's `halfFloor`.
    HalfFloor,
    /// Away from zero. Python's `ROUND_UP`.
    Up,
    /// Towards zero (truncation). Python's `ROUND_DOWN`.
    Down,
    /// Towards positive infinity. Python's `ROUND_CEILING`.
    Ceiling,
    /// Towards negative infinity. Python's `ROUND_FLOOR`.
    Floor,
}

impl RoundingMode {
    /// Every mode.
    pub const ALL: [Self; 9] = [
        Self::HalfEven,
        Self::HalfUp,
        Self::HalfDown,
        Self::HalfCeiling,
        Self::HalfFloor,
        Self::Up,
        Self::Down,
        Self::Ceiling,
        Self::Floor,
    ];

    /// The camelCase name (`halfEven`), as in JSON and the JavaScript API.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::HalfEven => "halfEven",
            Self::HalfUp => "halfUp",
            Self::HalfDown => "halfDown",
            Self::HalfCeiling => "halfCeiling",
            Self::HalfFloor => "halfFloor",
            Self::Up => "up",
            Self::Down => "down",
            Self::Ceiling => "ceiling",
            Self::Floor => "floor",
        }
    }

    /// Whether the mode rounds to the nearest result (a `half*` mode).
    #[must_use]
    pub const fn is_nearest(self) -> bool {
        matches!(
            self,
            Self::HalfEven | Self::HalfUp | Self::HalfDown | Self::HalfCeiling | Self::HalfFloor
        )
    }
}

impl fmt::Display for RoundingMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for RoundingMode {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|m| m.name() == s)
            .ok_or_else(|| Error::InvalidArgument(format!("unknown rounding mode {s:?}")))
    }
}

/// Where to round to: a number of decimal places or a multiple of an increment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// To this many decimal places (at most 28).
    Places(u32),
    /// To a multiple of this (positive) increment: `0.05`, `0.5`, `5`, `0.25`.
    Increment(Decimal),
}

/// A complete rounding rule: where to, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rounding {
    /// Where to round to.
    pub step: Step,
    /// How ties and in-between values go.
    pub mode: RoundingMode,
}

impl Rounding {
    /// To `places` decimal places.
    #[must_use]
    pub const fn places(places: u32, mode: RoundingMode) -> Self {
        Self {
            step: Step::Places(places),
            mode,
        }
    }

    /// To a multiple of `increment`.
    #[must_use]
    pub const fn increment(increment: Decimal, mode: RoundingMode) -> Self {
        Self {
            step: Step::Increment(increment),
            mode,
        }
    }

    /// The step as an increment: places become `10^-places`.
    pub fn as_increment(&self) -> Result<Decimal> {
        match self.step {
            Step::Places(p) => {
                Decimal::try_from_i128_with_scale(1, p).map_err(|_| too_many_places(p))
            }
            Step::Increment(i) => Ok(i),
        }
    }

    /// Rounds `x`.
    pub fn apply(&self, x: Decimal) -> Result<Decimal> {
        match self.step {
            Step::Places(p) => round_places(x, p, self.mode),
            Step::Increment(i) => round_increment(x, i, self.mode),
        }
    }
}

fn too_many_places(p: u32) -> Error {
    Error::InvalidArgument(format!("{p} decimal places: at most 28"))
}

/// `x` rounded to `places` decimal places. The result has exactly that scale (`1.5` to 2
/// places is `1.50`) unless `x` has fewer places and padding would overflow.
pub fn round_places(x: Decimal, places: u32, mode: RoundingMode) -> Result<Decimal> {
    if places > Decimal::MAX_SCALE {
        return Err(too_many_places(places));
    }
    let mut r = if x.scale() <= places {
        x
    } else {
        wide::ratio_round(&[x], &[], places, mode)?
    };
    if r.scale() < places {
        // Padding only fails when the mantissa can't take the zeros; then the value stands.
        let mut padded = r;
        padded.rescale(places);
        if padded == r {
            r = padded;
        }
    }
    Ok(r)
}

/// `x` rounded to a multiple of `increment`, which must be positive. The result keeps the
/// increment's scale (`1.2` to `0.05` is `1.20`).
pub fn round_increment(x: Decimal, increment: Decimal, mode: RoundingMode) -> Result<Decimal> {
    wide::round_to_increment(x, increment, mode)
}

/// The number of significant digits of `x`: its digits without leading zeros or trailing
/// fractional zeros (`0.00120` has 2, `1200` has 4, zero has 0).
pub fn significant_digits(x: Decimal) -> u32 {
    let n = x.normalize();
    let m = n.mantissa().unsigned_abs();
    if m == 0 {
        return 0;
    }
    m.ilog10() + 1
}

/// `x` rounded to `digits` significant digits (at least 1).
pub fn round_significant(x: Decimal, digits: u32, mode: RoundingMode) -> Result<Decimal> {
    if digits == 0 {
        return Err(Error::InvalidArgument(
            "significant digits must be at least 1".into(),
        ));
    }
    if x.is_zero() {
        return Ok(x);
    }
    let n = x.normalize();
    let have = significant_digits(n);
    if have <= digits {
        return Ok(n);
    }
    // Digits to drop from the right, then where that puts the rounding point.
    let drop = have - digits;
    let scale = i64::from(n.scale()) - i64::from(drop);
    if scale >= 0 {
        round_places(n, u32::try_from(scale).unwrap_or(0), mode).map(|d| d.normalize())
    } else {
        let inc = Decimal::try_from_i128_with_scale(
            10i128.pow(u32::try_from(-scale).unwrap_or(28).min(28)),
            0,
        )
        .map_err(|_| Error::Overflow)?;
        round_increment(n, inc, mode).map(|d| d.normalize())
    }
}
