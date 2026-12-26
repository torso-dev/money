//! [`Money`]: an exact decimal amount in one currency.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::currency::Currency;
use crate::error::{Error, Result};
use crate::parse::{format_decimal, parse_decimal};
use crate::rounding::{Rounding, RoundingMode, round_increment, round_places};
use crate::wide;

/// An amount of one currency. Immutable; every operation returns a new value, is exact, and fails
/// rather than round or overflow silently.
///
/// An amount may hold more places than the currency's minor unit (a unit price of `0.0125`, an
/// unrounded tax); [`round`](Self::round) brings it to the minor unit when it's time to.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    amount: Decimal,
    currency: Currency,
}

impl Money {
    /// `amount` of `currency`.
    #[must_use]
    pub const fn new(amount: Decimal, currency: Currency) -> Self {
        Self { amount, currency }
    }

    /// Parses `amount` (see [`parse_decimal`]) in the currency with code `currency`.
    pub fn parse(amount: &str, currency: &str) -> Result<Self> {
        Ok(Self::new(
            parse_decimal(amount)?,
            Currency::from_code(currency)?,
        ))
    }

    /// Zero, with the currency's minor-unit scale where it has one (`0.00 EUR`).
    #[must_use]
    pub fn zero(currency: Currency) -> Self {
        let mut z = Decimal::ZERO;
        if let Some(m) = currency.minor_units() {
            z.rescale(u32::from(m));
        }
        Self::new(z, currency)
    }

    /// From an integer count of minor units: `1234` cents is `12.34 EUR`.
    pub fn from_minor(units: i128, currency: Currency) -> Result<Self> {
        let scale = currency.minor_units_or_err()?;
        let amount =
            Decimal::try_from_i128_with_scale(units, scale).map_err(|_| Error::Overflow)?;
        Ok(Self::new(amount, currency))
    }

    /// The amount as an integer count of minor units. Fails with [`Error::Precision`] if the
    /// amount isn't a whole number of them: round first.
    pub fn to_minor(&self) -> Result<i128> {
        let scale = self.currency.minor_units_or_err()?;
        let r = round_places(self.amount, scale, RoundingMode::Down)?;
        if r != self.amount {
            return Err(Error::Precision);
        }
        let mut r = r;
        r.rescale(scale);
        if r.scale() != scale {
            return Err(Error::Overflow);
        }
        Ok(r.mantissa())
    }

    /// The amount.
    #[must_use]
    pub const fn amount(&self) -> Decimal {
        self.amount
    }

    /// The currency.
    #[must_use]
    pub const fn currency(&self) -> Currency {
        self.currency
    }

    /// The amount as plain text, with at least the currency's minor-unit places: `12.30`.
    #[must_use]
    pub fn amount_string(&self) -> String {
        let mut a = self.amount;
        if let Some(m) = self.currency.minor_units()
            && a.scale() < u32::from(m)
        {
            let mut p = a;
            p.rescale(u32::from(m));
            if p == a {
                a = p;
            }
        }
        format_decimal(a)
    }

    fn same(&self, other: &Self) -> Result<()> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(Error::CurrencyMismatch {
                left: self.currency.code().to_owned(),
                right: other.currency.code().to_owned(),
            })
        }
    }

    fn with(&self, amount: Decimal) -> Self {
        Self::new(amount, self.currency)
    }

    /// `self + other`, same currency.
    pub fn add(&self, other: &Self) -> Result<Self> {
        self.same(other)?;
        Ok(self.with(wide::add(self.amount, other.amount)?))
    }

    /// `self - other`, same currency.
    pub fn sub(&self, other: &Self) -> Result<Self> {
        self.same(other)?;
        Ok(self.with(wide::sub(self.amount, other.amount)?))
    }

    /// The sum of `items`, all in `currency` (zero for none).
    pub fn sum<'a>(currency: Currency, items: impl IntoIterator<Item = &'a Self>) -> Result<Self> {
        let zero = Self::zero(currency);
        let mut amounts = vec![zero.amount];
        for m in items {
            zero.same(m)?;
            amounts.push(m.amount);
        }
        Ok(zero.with(wide::sum(amounts)?))
    }

    /// `-self`.
    #[must_use]
    pub fn neg(&self) -> Self {
        self.with(-self.amount)
    }

    /// `|self|`.
    #[must_use]
    pub fn abs(&self) -> Self {
        self.with(self.amount.abs())
    }

    /// `self × factor`, exactly (`2.50 × 3` is `7.50`; `0.10 × 0.333` is `0.03330`).
    pub fn mul(&self, factor: Decimal) -> Result<Self> {
        Ok(self.with(wide::mul(self.amount, factor)?))
    }

    /// `self × numerator ÷ denominator`, rounded by `rounding`. Exact before the one rounding, so
    /// `10 × 1 ÷ 3` to cents is `3.33` and never off by the double rounding a float or a
    /// 28-digit intermediate can cause.
    pub fn mul_div(
        &self,
        numerator: Decimal,
        denominator: Decimal,
        rounding: Rounding,
    ) -> Result<Self> {
        let places = match rounding.step {
            crate::rounding::Step::Places(p) => p,
            crate::rounding::Step::Increment(i) => {
                // round(a × n ÷ d ÷ i) × i: one exact division, one rounding.
                let q = wide::ratio_round(
                    &[self.amount, numerator],
                    &[denominator, i],
                    0,
                    rounding.mode,
                )?;
                let mut r = wide::mul(q, i)?;
                if r.scale() < i.scale() {
                    r.rescale(i.scale());
                }
                return Ok(self.with(r));
            }
        };
        Ok(self.with(wide::ratio_round(
            &[self.amount, numerator],
            &[denominator],
            places,
            rounding.mode,
        )?))
    }

    /// `self ÷ divisor`, rounded by `rounding`. There's no unrounded division: most quotients
    /// don't terminate.
    pub fn div(&self, divisor: Decimal, rounding: Rounding) -> Result<Self> {
        self.mul_div(Decimal::ONE, divisor, rounding)
    }

    /// `self ÷ other` as a plain ratio, same currency, to `places` decimal places.
    pub fn ratio(&self, other: &Self, places: u32, mode: RoundingMode) -> Result<Decimal> {
        self.same(other)?;
        wide::ratio_round(&[self.amount], &[other.amount], places, mode)
    }

    /// Rounded to the currency's minor unit.
    pub fn round(&self, mode: RoundingMode) -> Result<Self> {
        Ok(self.with(round_places(
            self.amount,
            self.currency.minor_units_or_err()?,
            mode,
        )?))
    }

    /// Rounded by an explicit rule (places or increment).
    pub fn round_with(&self, rounding: Rounding) -> Result<Self> {
        Ok(self.with(rounding.apply(self.amount)?))
    }

    /// Rounded to a multiple of `increment`.
    pub fn round_to(&self, increment: Decimal, mode: RoundingMode) -> Result<Self> {
        Ok(self.with(round_increment(self.amount, increment, mode)?))
    }

    /// Whether the amount is a whole number of minor units.
    pub fn is_rounded(&self) -> Result<bool> {
        Ok(round_places(
            self.amount,
            self.currency.minor_units_or_err()?,
            RoundingMode::Down,
        )? == self.amount)
    }

    /// Compares two amounts of one currency.
    pub fn compare(&self, other: &Self) -> Result<Ordering> {
        self.same(other)?;
        Ok(self.amount.cmp(&other.amount))
    }

    /// Whether the amount is zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.amount.is_zero()
    }

    /// Whether the amount is below zero.
    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.amount.is_sign_negative() && !self.amount.is_zero()
    }

    /// The same number in another currency, unconverted. For FX use [`crate::fx`].
    #[must_use]
    pub const fn with_currency(&self, currency: Currency) -> Self {
        Self::new(self.amount, currency)
    }
}

impl fmt::Debug for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Money({} {})", self.amount_string(), self.currency)
    }
}

/// `12.30 EUR`, for logs and the command line. It isn't localised.
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.amount_string(), self.currency)
    }
}

/// Parses `12.30 EUR` (amount, one space, code).
impl FromStr for Money {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        let (a, c) = s.split_once(' ').ok_or_else(|| Error::Parse {
            reason: "expected an amount, a space and a currency code".into(),
        })?;
        Self::parse(a, c)
    }
}

#[derive(Serialize, Deserialize)]
struct Wire<'a> {
    amount: std::borrow::Cow<'a, str>,
    currency: Currency,
}

/// `{"amount": "12.30", "currency": "EUR"}`: the amount is always a string.
impl Serialize for Money {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        Wire {
            amount: format_decimal(self.amount).into(),
            currency: self.currency,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Money {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let w = Wire::deserialize(d)?;
        let amount = parse_decimal(&w.amount).map_err(serde::de::Error::custom)?;
        Ok(Self::new(amount, w.currency))
    }
}
