//! Currency conversion with caller-supplied rates. Nothing here fetches a rate.
//!
//! A [`Rate`] says how much of `quote` one unit of `base` buys (`EUR/USD 1.0832`: 1 EUR =
//! 1.0832 USD). Rates are exact decimals as quoted; converting rounds once, to the target's
//! minor unit, with the mode you give.
//!
//! # Precision
//!
//! A rate is quoted to some number of significant digits (the ECB's reference rates have 5;
//! the euro changeover rates were fixed at 6), and inverting or crossing rates produces digits
//! that weren't quoted. So [`Rate::inverse`] and [`cross`] take the significant digits to keep,
//! and [`triangulate`] converts through the base currency without ever forming an unquoted
//! cross rate: the method the EU prescribes for conversions between two national currencies
//! through the euro (Council Regulation (EC) No 1103/97, art. 4: the intermediate euro amount
//! rounded to no fewer than three decimals; inverse rates not to be used).

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::currency::Currency;
use crate::error::{Error, Result};
use crate::money::Money;
use crate::rounding::{
    Rounding, RoundingMode, round_places, round_significant, significant_digits,
};
use crate::wide;

/// An exchange rate: 1 `base` = `rate` `quote`. Deserializing checks it as [`Rate::new`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "UncheckedRate")]
pub struct Rate {
    /// The currency being priced.
    pub base: Currency,
    /// The currency it's priced in.
    pub quote: Currency,
    /// How much `quote` one `base` buys. Positive.
    #[serde(with = "rust_decimal::serde::str")]
    pub rate: Decimal,
}

/// [`Rate`]'s serialized form, before [`Rate::new`]'s checks.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UncheckedRate {
    base: Currency,
    quote: Currency,
    #[serde(with = "rust_decimal::serde::str")]
    rate: Decimal,
}

impl TryFrom<UncheckedRate> for Rate {
    type Error = Error;
    fn try_from(r: UncheckedRate) -> Result<Self> {
        Self::new(r.base, r.quote, r.rate)
    }
}

impl Rate {
    /// A rate; fails unless it's positive and the currencies differ.
    pub fn new(base: Currency, quote: Currency, rate: Decimal) -> Result<Self> {
        if rate <= Decimal::ZERO {
            return Err(Error::InvalidArgument(
                "an exchange rate must be positive".into(),
            ));
        }
        if base == quote {
            return Err(Error::InvalidArgument(format!(
                "a rate needs two currencies, not {base} twice"
            )));
        }
        Ok(Self { base, quote, rate })
    }

    /// The significant digits the rate is quoted to (`1.0832` has 5).
    #[must_use]
    pub fn significant_digits(&self) -> u32 {
        significant_digits(self.rate)
    }

    /// The rate rounded to `digits` significant digits.
    pub fn round_significant(&self, digits: u32, mode: RoundingMode) -> Result<Self> {
        Self::new(
            self.base,
            self.quote,
            round_significant(self.rate, digits, mode)?,
        )
    }

    /// The rate rounded to `places` decimal places.
    pub fn round_places(&self, places: u32, mode: RoundingMode) -> Result<Self> {
        let r = round_places(self.rate, places, mode)?;
        if r.is_zero() {
            return Err(Error::InvalidArgument(format!(
                "{} rounds to zero at {places} places",
                self.rate
            )));
        }
        Self::new(self.base, self.quote, r)
    }

    /// `quote`/`base`: `1 ÷ rate`, to `digits` significant digits (an inverse is rarely exact).
    pub fn inverse(&self, digits: u32, mode: RoundingMode) -> Result<Self> {
        Self::new(
            self.quote,
            self.base,
            divide_significant(&[Decimal::ONE], &[self.rate], digits, mode)?,
        )
    }

    /// Converts `money` (in `base` or `quote`; the rate is applied the right way round),
    /// rounded to the target's minor unit with `mode`.
    pub fn convert(&self, money: &Money, mode: RoundingMode) -> Result<Money> {
        let target = self.other(money.currency())?;
        let places = target.minor_units_or_err()?;
        self.convert_with(money, Rounding::places(places, mode))
    }

    /// Converts `money` with an explicit rounding rule (an increment, or more places).
    pub fn convert_with(&self, money: &Money, rounding: Rounding) -> Result<Money> {
        let target = self.other(money.currency())?;
        let m = if money.currency() == self.base {
            money.mul_div(self.rate, Decimal::ONE, rounding)?
        } else {
            money.mul_div(Decimal::ONE, self.rate, rounding)?
        };
        Ok(m.with_currency(target))
    }

    /// Converts without rounding. Only possible from `base` (division rarely terminates).
    pub fn convert_exact(&self, money: &Money) -> Result<Money> {
        if money.currency() != self.base {
            return Err(Error::InvalidArgument(format!(
                "an exact conversion multiplies: give an amount in {}",
                self.base
            )));
        }
        Ok(money.mul(self.rate)?.with_currency(self.quote))
    }

    fn other(&self, c: Currency) -> Result<Currency> {
        if c == self.base {
            Ok(self.quote)
        } else if c == self.quote {
            Ok(self.base)
        } else {
            Err(Error::CurrencyMismatch {
                left: format!("{}/{}", self.base, self.quote),
                right: c.code().to_owned(),
            })
        }
    }
}

/// `Π num ÷ Π den` (positive) to `digits` significant digits, exactly rounded.
fn divide_significant(
    num: &[Decimal],
    den: &[Decimal],
    digits: u32,
    mode: RoundingMode,
) -> Result<Decimal> {
    if digits == 0 || digits > 28 {
        return Err(Error::InvalidArgument(
            "significant digits must be 1 to 28".into(),
        ));
    }
    let int = wide::ratio_round(num, den, 0, RoundingMode::Down)?;
    let places: i64 = if int.is_zero() {
        // Below 1: count the zeros after the point.
        let fine = wide::ratio_round(num, den, 28, RoundingMode::Down)?.normalize();
        if fine.is_zero() {
            28
        } else {
            i64::from(fine.scale() - significant_digits(fine)) + i64::from(digits)
        }
    } else {
        // `int` has scale 0, so its mantissa's digits are the integer digits.
        i64::from(digits) - i64::from(significant_digits(int))
    };
    let r = if places >= 0 {
        wide::ratio_round(num, den, u32::try_from(places.min(28)).unwrap_or(28), mode)?
    } else {
        // Round to a multiple of 10^k: one exact division by the increment, then scale back.
        let inc = Decimal::try_from_i128_with_scale(
            10i128.pow(u32::try_from(-places).map_err(|_| Error::Overflow)?.min(28)),
            0,
        )
        .map_err(|_| Error::Overflow)?;
        let mut d = den.to_vec();
        d.push(inc);
        wide::mul(wide::ratio_round(num, &d, 0, mode)?, inc)?
    };
    Ok(r.normalize())
}

/// The cross rate between the two currencies the rates don't share, to `digits` significant
/// digits: from `EUR/USD` and `EUR/GBP`, `USD/GBP` (1 USD = ? GBP), oriented from the first
/// rate's other currency to the second's.
pub fn cross(first: &Rate, second: &Rate, digits: u32, mode: RoundingMode) -> Result<Rate> {
    let shared = if first.base == second.base || first.base == second.quote {
        first.base
    } else if first.quote == second.base || first.quote == second.quote {
        first.quote
    } else {
        return Err(Error::InvalidArgument("the rates share no currency".into()));
    };
    let from = first.other(shared)?;
    let to = second.other(shared)?;
    if from == to {
        return Err(Error::InvalidArgument(
            "the rates are for the same pair".into(),
        ));
    }
    // 1 from = ? shared, then 1 shared = ? to.
    let (mut num, mut den) = (Vec::new(), Vec::new());
    if first.base == from {
        num.push(first.rate);
    } else {
        den.push(first.rate);
    }
    if second.base == shared {
        num.push(second.rate);
    } else {
        den.push(second.rate);
    }
    Rate::new(from, to, divide_significant(&num, &den, digits, mode)?)
}

/// Converts `money` from `from_rate`'s non-base side through the shared base currency to
/// `to_rate`'s other side, without forming a cross rate.
///
/// `intermediate` rounds the amount in the base currency (the EU rule: at least 3 places,
/// `Some(Rounding::places(3, HalfUp))`); `None` keeps it exact. The result is rounded to the
/// target's minor unit with `mode`.
pub fn triangulate(
    money: &Money,
    from_rate: &Rate,
    to_rate: &Rate,
    intermediate: Option<Rounding>,
    mode: RoundingMode,
) -> Result<Money> {
    // Which currency is the shared base?
    let via = if from_rate.base == to_rate.base || from_rate.base == to_rate.quote {
        from_rate.base
    } else if from_rate.quote == to_rate.base || from_rate.quote == to_rate.quote {
        from_rate.quote
    } else {
        return Err(Error::InvalidArgument("the rates share no currency".into()));
    };
    if money.currency() == via {
        return Err(Error::InvalidArgument(format!(
            "{via} is the currency the rates share: convert directly"
        )));
    }
    if from_rate.other(via)? != money.currency() {
        return Err(Error::CurrencyMismatch {
            left: format!("{}/{}", from_rate.base, from_rate.quote),
            right: money.currency().code().to_owned(),
        });
    }
    let target = to_rate.other(via)?;
    let places = target.minor_units_or_err()?;
    if let Some(r) = intermediate {
        // Two conversions, the base-currency amount rounded in between.
        let mid = from_rate.convert_with(money, r)?;
        return to_rate.convert_with(&mid, Rounding::places(places, mode));
    }
    // One exact product and quotient, rounded once.
    let (mut num, mut den) = (vec![money.amount()], Vec::new());
    if from_rate.base == money.currency() {
        num.push(from_rate.rate);
    } else {
        den.push(from_rate.rate);
    }
    if to_rate.base == via {
        num.push(to_rate.rate);
    } else {
        den.push(to_rate.rate);
    }
    Ok(Money::new(
        wide::ratio_round(&num, &den, places, mode)?,
        target,
    ))
}
