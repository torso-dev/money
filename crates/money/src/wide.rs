//! Exact arithmetic on decimals, through a fixed-width unsigned integer.
//!
//! `rust_decimal` rounds silently when a result needs more than 28 decimal places or 96 bits of
//! mantissa (`1e-20 * 1e-20` is zero). Money never does: every operation here is exact, or says
//! why it can't be. A decimal is a sign, a magnitude and a scale; a [`Wide`] magnitude has 1024
//! bits, enough for the product of three 96-bit mantissas scaled by 10^84, which is the largest
//! intermediate any operation in this crate forms.

// Limb arithmetic: the truncating casts take the low 64 bits on purpose.
#![allow(clippy::cast_possible_truncation)]

use std::cmp::Ordering;

use rust_decimal::Decimal;

use crate::error::{Error, Result};
use crate::rounding::RoundingMode;

const LIMBS: usize = 16;

/// A 1024-bit unsigned integer, little-endian 64-bit limbs.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wide([u64; LIMBS]);

impl std::fmt::Debug for Wide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Wide({:?})", self.to_u128())
    }
}

impl Wide {
    pub(crate) const ZERO: Self = Self([0; LIMBS]);
    pub(crate) const ONE: Self = Self::from_u128(1);

    pub(crate) const fn from_u128(v: u128) -> Self {
        let mut l = [0; LIMBS];
        l[0] = v as u64;
        l[1] = (v >> 64) as u64;
        Self(l)
    }

    pub(crate) fn to_u128(self) -> Option<u128> {
        if self.0[2..].iter().any(|&l| l != 0) {
            return None;
        }
        Some(u128::from(self.0[0]) | (u128::from(self.0[1]) << 64))
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.iter().all(|&l| l == 0)
    }

    pub(crate) fn is_odd(&self) -> bool {
        self.0[0] & 1 == 1
    }

    pub(crate) fn pow10(n: u32) -> Result<Self> {
        let mut r = Self::ONE;
        for _ in 0..n {
            r = r.mul_small(10)?;
        }
        Ok(r)
    }

    pub(crate) fn mul_small(self, m: u64) -> Result<Self> {
        let mut out = [0u64; LIMBS];
        let mut carry: u128 = 0;
        for (o, &l) in out.iter_mut().zip(self.0.iter()) {
            let v = u128::from(l) * u128::from(m) + carry;
            *o = v as u64;
            carry = v >> 64;
        }
        if carry != 0 {
            return Err(Error::Overflow);
        }
        Ok(Self(out))
    }

    pub(crate) fn mul(self, other: Self) -> Result<Self> {
        let mut out = [0u64; LIMBS * 2];
        for (i, &a) in self.0.iter().enumerate() {
            if a == 0 {
                continue;
            }
            let mut carry: u128 = 0;
            for (j, &b) in other.0.iter().enumerate() {
                let v = u128::from(a) * u128::from(b) + u128::from(out[i + j]) + carry;
                out[i + j] = v as u64;
                carry = v >> 64;
            }
            out[i + LIMBS] = carry as u64;
        }
        if out[LIMBS..].iter().any(|&l| l != 0) {
            return Err(Error::Overflow);
        }
        let mut l = [0; LIMBS];
        l.copy_from_slice(&out[..LIMBS]);
        Ok(Self(l))
    }

    pub(crate) fn add(self, other: Self) -> Result<Self> {
        let mut out = [0u64; LIMBS];
        let mut carry = false;
        for (i, o) in out.iter_mut().enumerate() {
            let (s1, c1) = self.0[i].overflowing_add(other.0[i]);
            let (s2, c2) = s1.overflowing_add(u64::from(carry));
            *o = s2;
            carry = c1 || c2;
        }
        if carry {
            return Err(Error::Overflow);
        }
        Ok(Self(out))
    }

    /// `self - other`; `self` must be at least `other`.
    pub(crate) fn sub(self, other: Self) -> Self {
        debug_assert!(self >= other);
        let mut out = [0u64; LIMBS];
        let mut borrow = false;
        for (i, o) in out.iter_mut().enumerate() {
            let (d1, b1) = self.0[i].overflowing_sub(other.0[i]);
            let (d2, b2) = d1.overflowing_sub(u64::from(borrow));
            *o = d2;
            borrow = b1 || b2;
        }
        Self(out)
    }

    fn bits(&self) -> u32 {
        for i in (0..LIMBS).rev() {
            if self.0[i] != 0 {
                return i as u32 * 64 + (64 - self.0[i].leading_zeros());
            }
        }
        0
    }

    fn bit(&self, i: u32) -> bool {
        (self.0[(i / 64) as usize] >> (i % 64)) & 1 == 1
    }

    fn shl1_or(self, bit: bool) -> Self {
        let mut out = [0u64; LIMBS];
        let mut carry = u64::from(bit);
        for (o, &l) in out.iter_mut().zip(self.0.iter()) {
            *o = (l << 1) | carry;
            carry = l >> 63;
        }
        Self(out)
    }

    /// Quotient and remainder. `d` must not be zero.
    pub(crate) fn div_rem(self, d: Self) -> (Self, Self) {
        debug_assert!(!d.is_zero());
        if self < d {
            return (Self::ZERO, self);
        }
        if let (Some(a), Some(b)) = (self.to_u128(), d.to_u128()) {
            return (Self::from_u128(a / b), Self::from_u128(a % b));
        }
        let mut q = Self::ZERO;
        let mut r = Self::ZERO;
        for i in (0..self.bits()).rev() {
            r = r.shl1_or(self.bit(i));
            let take = r >= d;
            if take {
                r = r.sub(d);
            }
            q = q.shl1_or(take);
        }
        (q, r)
    }

    pub(crate) fn div_rem_small(self, d: u64) -> (Self, u64) {
        let mut out = [0u64; LIMBS];
        let mut rem: u128 = 0;
        for i in (0..LIMBS).rev() {
            let cur = (rem << 64) | u128::from(self.0[i]);
            out[i] = (cur / u128::from(d)) as u64;
            rem = cur % u128::from(d);
        }
        (Self(out), rem as u64)
    }
}

impl PartialOrd for Wide {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Wide {
    fn cmp(&self, other: &Self) -> Ordering {
        for i in (0..LIMBS).rev() {
            match self.0[i].cmp(&other.0[i]) {
                Ordering::Equal => {}
                o => return o,
            }
        }
        Ordering::Equal
    }
}

/// A signed exact decimal: `(-1)^neg × mag × 10^-scale`, with any scale.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Exact {
    pub neg: bool,
    pub mag: Wide,
    pub scale: u32,
}

impl Exact {
    pub(crate) fn from_decimal(d: Decimal) -> Self {
        Self {
            neg: d.is_sign_negative() && !d.is_zero(),
            mag: Wide::from_u128(d.mantissa().unsigned_abs()),
            scale: d.scale(),
        }
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.mag.is_zero()
    }

    /// Rescales to `scale` (at least the current one).
    fn to_scale(self, scale: u32) -> Result<Wide> {
        debug_assert!(scale >= self.scale);
        self.mag.mul(Wide::pow10(scale - self.scale)?)
    }

    pub(crate) fn add(self, other: Self) -> Result<Self> {
        let scale = self.scale.max(other.scale);
        let a = self.to_scale(scale)?;
        let b = other.to_scale(scale)?;
        Ok(if self.neg == other.neg {
            Self {
                neg: self.neg,
                mag: a.add(b)?,
                scale,
            }
        } else if a >= b {
            let mag = a.sub(b);
            Self {
                neg: self.neg && !mag.is_zero(),
                mag,
                scale,
            }
        } else {
            Self {
                neg: other.neg,
                mag: b.sub(a),
                scale,
            }
        })
    }

    pub(crate) fn neg(self) -> Self {
        Self {
            neg: !self.neg && !self.mag.is_zero(),
            ..self
        }
    }

    pub(crate) fn mul(self, other: Self) -> Result<Self> {
        let mag = self.mag.mul(other.mag)?;
        Ok(Self {
            neg: (self.neg != other.neg) && !mag.is_zero(),
            mag,
            scale: self.scale + other.scale,
        })
    }

    pub(crate) fn cmp(&self, other: &Self) -> Result<Ordering> {
        let d = self.add(other.neg())?;
        Ok(if d.is_zero() {
            Ordering::Equal
        } else if d.neg {
            Ordering::Less
        } else {
            Ordering::Greater
        })
    }

    /// The exact decimal, or an error if it needs more than 28 places or 96 bits.
    pub(crate) fn to_decimal(self) -> Result<Decimal> {
        let mut mag = self.mag;
        let mut scale = self.scale;
        let max = Wide::from_u128((1u128 << 96) - 1);
        while scale > Decimal::MAX_SCALE || mag > max {
            if scale == 0 {
                return Err(Error::Overflow);
            }
            let (q, r) = mag.div_rem_small(10);
            if r != 0 {
                // Dropping a non-zero digit would round: the value isn't representable.
                return Err(if mag_fits_at_scale_zero(mag, scale) {
                    Error::Precision
                } else {
                    Error::Overflow
                });
            }
            mag = q;
            scale -= 1;
        }
        let m =
            i128::try_from(mag.to_u128().ok_or(Error::Overflow)?).map_err(|_| Error::Overflow)?;
        Decimal::try_from_i128_with_scale(if self.neg { -m } else { m }, scale)
            .map_err(|_| Error::Overflow)
    }
}

/// Whether the integer part of `mag × 10^-scale` fits in 96 bits (so a failure to represent it
/// is about precision, not size).
fn mag_fits_at_scale_zero(mag: Wide, scale: u32) -> bool {
    let Ok(p) = Wide::pow10(scale) else {
        return true;
    };
    let (int, _) = mag.div_rem(p);
    int <= Wide::from_u128((1u128 << 96) - 1)
}

/// Exact `a + b`.
pub(crate) fn add(a: Decimal, b: Decimal) -> Result<Decimal> {
    Exact::from_decimal(a)
        .add(Exact::from_decimal(b))?
        .to_decimal()
}

/// Exact `a - b`.
pub(crate) fn sub(a: Decimal, b: Decimal) -> Result<Decimal> {
    Exact::from_decimal(a)
        .add(Exact::from_decimal(b).neg())?
        .to_decimal()
}

/// Exact `a × b`.
pub(crate) fn mul(a: Decimal, b: Decimal) -> Result<Decimal> {
    Exact::from_decimal(a)
        .mul(Exact::from_decimal(b))?
        .to_decimal()
}

/// Exact sum of many.
pub(crate) fn sum(values: impl IntoIterator<Item = Decimal>) -> Result<Decimal> {
    let mut acc = Exact::from_decimal(Decimal::ZERO);
    for v in values {
        acc = acc.add(Exact::from_decimal(v))?;
    }
    acc.to_decimal()
}

/// Whether `q`, the truncated quotient, moves one away from zero under `mode`, given how the
/// remainder compares with half the divisor (`half`: `2r` against `d`), whether there's any
/// remainder, and the sign of the exact result.
pub(crate) fn rounds_away(
    mode: RoundingMode,
    q_odd: bool,
    nonzero_rem: bool,
    half: Ordering,
    negative: bool,
) -> bool {
    use RoundingMode as M;
    if !nonzero_rem {
        return false;
    }
    match mode {
        M::Down => false,
        M::Up => true,
        M::Ceiling => !negative,
        M::Floor => negative,
        M::HalfUp => half != Ordering::Less,
        M::HalfDown => half == Ordering::Greater,
        M::HalfEven => half == Ordering::Greater || (half == Ordering::Equal && q_odd),
        M::HalfCeiling => half == Ordering::Greater || (half == Ordering::Equal && !negative),
        M::HalfFloor => half == Ordering::Greater || (half == Ordering::Equal && negative),
    }
}

/// `n / d` rounded to an integer under `mode`, both exact.
pub(crate) fn div_round_int(n: Exact, d: Exact, mode: RoundingMode) -> Result<Exact> {
    if d.is_zero() {
        return Err(Error::DivisionByZero);
    }
    // Bring both to one scale: then n/d is the ratio of the magnitudes.
    let scale = n.scale.max(d.scale);
    let nm = n.to_scale(scale)?;
    let dm = d.to_scale(scale)?;
    let negative = n.neg != d.neg;
    let (mut q, r) = nm.div_rem(dm);
    let half = r.mul_small(2)?.cmp(&dm);
    if rounds_away(mode, q.is_odd(), !r.is_zero(), half, negative) {
        q = q.add(Wide::ONE)?;
    }
    Ok(Exact {
        neg: negative && !q.is_zero(),
        mag: q,
        scale: 0,
    })
}

fn product(xs: &[Decimal]) -> Result<Exact> {
    let mut n = Exact::from_decimal(Decimal::ONE);
    for &x in xs {
        n = n.mul(Exact::from_decimal(x))?;
    }
    Ok(n)
}

/// `n / d` rounded to `dp` decimal places under `mode`, exactly.
fn round_exact_ratio(n: Exact, d: Exact, dp: u32, mode: RoundingMode) -> Result<Decimal> {
    if dp > Decimal::MAX_SCALE {
        return Err(Error::InvalidArgument(format!(
            "{dp} decimal places: at most 28"
        )));
    }
    // round(n/d, dp) = round(n × 10^dp / d) × 10^-dp.
    let scaled = n.mul(Exact {
        neg: false,
        mag: Wide::pow10(dp)?,
        scale: 0,
    })?;
    let q = div_round_int(scaled, d, mode)?;
    Exact { scale: dp, ..q }.to_decimal()
}

/// `Π num / Π den`, rounded to `dp` decimal places under `mode`, exactly.
pub(crate) fn ratio_round(
    num: &[Decimal],
    den: &[Decimal],
    dp: u32,
    mode: RoundingMode,
) -> Result<Decimal> {
    round_exact_ratio(product(num)?, product(den)?, dp, mode)
}

/// `Σ (Π num_i / Π den_i)`, rounded once to `dp` places: a sum of fractions that may not
/// terminate (tax taken out of gross amounts at different rates), with no intermediate rounding.
pub(crate) fn sum_ratios_round(
    terms: &[(Vec<Decimal>, Vec<Decimal>)],
    dp: u32,
    mode: RoundingMode,
) -> Result<Decimal> {
    // Terms over the same denominator add directly; distinct denominators cross-multiply.
    let mut by_den: Vec<(Vec<Decimal>, Exact)> = Vec::new();
    for (num, den) in terms {
        let mut den = den.clone();
        den.sort();
        let n = product(num)?;
        match by_den.iter_mut().find(|(d, _)| *d == den) {
            Some((_, acc)) => *acc = acc.add(n)?,
            None => by_den.push((den, n)),
        }
    }
    let mut num = Exact::from_decimal(Decimal::ZERO);
    let mut den = Exact::from_decimal(Decimal::ONE);
    for (d, n) in by_den {
        let d = product(&d)?;
        num = num.mul(d)?.add(n.mul(den)?)?;
        den = den.mul(d)?;
    }
    round_exact_ratio(num, den, dp, mode)
}

/// `x` rounded to a multiple of `increment` (positive) under `mode`.
pub(crate) fn round_to_increment(
    x: Decimal,
    increment: Decimal,
    mode: RoundingMode,
) -> Result<Decimal> {
    if increment <= Decimal::ZERO {
        return Err(Error::InvalidArgument(
            "the rounding increment must be positive".into(),
        ));
    }
    let q = div_round_int(Exact::from_decimal(x), Exact::from_decimal(increment), mode)?;
    let r = q.mul(Exact::from_decimal(increment))?;
    // Keep the increment's scale, so 1.2 rounded to 0.05 reads 1.20.
    let mut d = r.to_decimal()?;
    if d.scale() < increment.scale() {
        d.rescale(increment.scale());
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn wide_division() {
        let a = Wide::pow10(60).unwrap().add(Wide::from_u128(7)).unwrap();
        let b = Wide::pow10(30).unwrap();
        let (q, r) = a.div_rem(b);
        assert_eq!(q, Wide::pow10(30).unwrap());
        assert_eq!(r, Wide::from_u128(7));
    }

    #[test]
    fn exact_where_rust_decimal_rounds() {
        // rust_decimal rounds this product to zero.
        let tiny = d("0.000000000000001");
        assert_eq!(tiny * tiny, Decimal::ZERO);
        assert_eq!(mul(tiny, tiny), Err(Error::Precision));
        assert_eq!(mul(d("0.5"), d("0.2")).unwrap(), d("0.10"));
        assert_eq!(add(Decimal::MAX, Decimal::ONE), Err(Error::Overflow));
        assert_eq!(
            add(d("10000000000000000000000000000"), d("0.1")),
            Err(Error::Precision)
        );
        assert_eq!(sub(d("1.10"), d("1.1")).unwrap(), d("0.00"));
    }

    #[test]
    fn increments() {
        let m = RoundingMode::HalfUp;
        assert_eq!(
            round_to_increment(d("1.024"), d("0.05"), m).unwrap(),
            d("1.00")
        );
        assert_eq!(
            round_to_increment(d("1.025"), d("0.05"), m).unwrap(),
            d("1.05")
        );
        assert_eq!(
            round_to_increment(d("1.2"), d("0.05"), m)
                .unwrap()
                .to_string(),
            "1.20"
        );
        assert_eq!(
            round_to_increment(d("-1.025"), d("0.05"), m).unwrap(),
            d("-1.05")
        );
        assert_eq!(round_to_increment(d("7"), d("5"), m).unwrap(), d("5"));
        assert_eq!(
            round_to_increment(d("0.5"), d("0.03"), m).unwrap(),
            d("0.51")
        );
    }

    #[test]
    fn ratios() {
        // 100 × 20 / 120, to 2 places.
        let m = RoundingMode::HalfEven;
        assert_eq!(
            ratio_round(&[d("100"), d("20")], &[d("120")], 2, m).unwrap(),
            d("16.67")
        );
        assert_eq!(
            ratio_round(&[d("1")], &[d("3")], 28, m).unwrap().scale(),
            28
        );
        assert_eq!(
            ratio_round(&[d("1")], &[d("0")], 2, m),
            Err(Error::DivisionByZero)
        );
    }
}
