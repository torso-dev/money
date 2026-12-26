//! Allocation: splitting an amount into parts that add up to it exactly.
//!
//! The method is largest remainder (Hamilton's): every part gets the whole units its share
//! floors to, and the units left over go one each to the parts with the largest fractional
//! remainders, ties going to the earlier part. Deterministic, exact, and no part ever differs
//! from its exact share by a whole unit or more.

use std::cmp::Ordering;

use rust_decimal::Decimal;

use crate::error::{Error, Result};
use crate::money::Money;
use crate::rounding::RoundingMode;
use crate::wide::{Exact, Wide, div_round_int};

/// Splits `amount` by `ratios` (any non-negative decimals with a positive sum: `[1, 1, 2]`,
/// `[0.25, 0.75]`, or line totals). Parts are whole multiples of `unit`, by default the
/// currency's minor unit; `amount` must be one too. A negative amount splits as the negation of
/// its absolute value, so a refund mirrors the sale.
///
/// ```
/// # use torso_money::{Money, allocate};
/// # use rust_decimal::Decimal;
/// let bill = Money::parse("100.00", "EUR")?;
/// let parts = allocate::by_ratios(&bill, &[Decimal::ONE; 3], None)?;
/// let amounts: Vec<String> = parts.iter().map(|m| m.amount_string()).collect();
/// assert_eq!(amounts, ["33.34", "33.33", "33.33"]);
/// # Ok::<(), torso_money::Error>(())
/// ```
pub fn by_ratios(amount: &Money, ratios: &[Decimal], unit: Option<Decimal>) -> Result<Vec<Money>> {
    if ratios.is_empty() {
        return Err(Error::InvalidArgument("no ratios to allocate by".into()));
    }
    if ratios.iter().any(|r| r.is_sign_negative() && !r.is_zero()) {
        return Err(Error::InvalidArgument("ratios must not be negative".into()));
    }
    let shares = allocate_units(amount, ratios, unit)?;
    Ok(shares)
}

/// Splits `amount` into `parts` equal parts, the first ones a unit larger where it doesn't
/// divide evenly: `100.00` in 3 is `33.34, 33.33, 33.33`.
pub fn split(amount: &Money, parts: usize, unit: Option<Decimal>) -> Result<Vec<Money>> {
    if parts == 0 {
        return Err(Error::InvalidArgument("cannot split into 0 parts".into()));
    }
    if parts > MAX_PARTS {
        return Err(Error::InvalidArgument(format!("at most {MAX_PARTS} parts")));
    }
    allocate_units(amount, &vec![Decimal::ONE; parts], unit)
}

/// Splits `amount` in proportion to `weights`, which may be of any sign as long as they don't
/// sum to zero: spreading an invoice discount over its lines (including credit lines) by their
/// totals, or a rounded tax over the lines that made it.
pub fn by_weights(
    amount: &Money,
    weights: &[Decimal],
    unit: Option<Decimal>,
) -> Result<Vec<Money>> {
    if weights.is_empty() {
        return Err(Error::InvalidArgument("no weights to allocate by".into()));
    }
    allocate_units(amount, weights, unit)
}

/// `amount × part ÷ whole`, rounded to the minor unit: pro-rating a subscription for 12 of 31
/// days, or a deposit by share. For several parts that must add up to `amount`, use
/// [`by_ratios`] instead: rounding parts separately can lose or add a unit.
pub fn prorate(amount: &Money, part: Decimal, whole: Decimal, mode: RoundingMode) -> Result<Money> {
    if whole.is_zero() {
        return Err(Error::DivisionByZero);
    }
    let places = amount.currency().minor_units_or_err()?;
    amount.mul_div(part, whole, crate::rounding::Rounding::places(places, mode))
}

/// The most parts one allocation makes: bounds the work and the memory.
pub const MAX_PARTS: usize = 100_000;

fn allocate_units(
    amount: &Money,
    weights: &[Decimal],
    unit: Option<Decimal>,
) -> Result<Vec<Money>> {
    if weights.len() > MAX_PARTS {
        return Err(Error::InvalidArgument(format!("at most {MAX_PARTS} parts")));
    }
    let currency = amount.currency();
    let unit = match unit {
        Some(u) if u > Decimal::ZERO => u,
        Some(_) => return Err(Error::InvalidArgument("the unit must be positive".into())),
        None => currency.minor_unit()?,
    };
    // How many units the amount is.
    let total = Exact::from_decimal(amount.amount());
    let u = Exact::from_decimal(unit);
    let units = div_round_int(total, u, RoundingMode::Down)?;
    if units.mul(u)?.cmp(&total)? != Ordering::Equal {
        return Err(Error::InvalidArgument(format!(
            "{} is not a whole number of {unit} units: round it first",
            amount.amount_string()
        )));
    }
    let negative = units.neg;
    let t = units.mag;

    // Weights as integers at one scale; a negative sum flips every sign, which changes nothing.
    let scale = weights.iter().map(Decimal::scale).max().unwrap_or(0);
    let mut ints: Vec<(bool, Wide)> = Vec::with_capacity(weights.len());
    for w in weights {
        let e = Exact::from_decimal(*w);
        ints.push((e.neg, e.mag.mul(Wide::pow10(scale - w.scale())?)?));
    }
    let (mut pos, mut neg) = (Wide::ZERO, Wide::ZERO);
    for (n, m) in &ints {
        if *n {
            neg = neg.add(*m)?;
        } else {
            pos = pos.add(*m)?;
        }
    }
    if pos == neg {
        if t.is_zero() {
            return Ok(vec![zero_at(amount, unit); weights.len()]);
        }
        return Err(Error::InvalidArgument("the weights sum to zero".into()));
    }
    let flip = neg > pos;
    let den = if flip { neg.sub(pos) } else { pos.sub(neg) };

    // Each share is t × w / den; floor it (towards −∞) and keep the remainder in [0, den).
    let mut floors: Vec<(bool, Wide)> = Vec::with_capacity(ints.len());
    let mut rems: Vec<Wide> = Vec::with_capacity(ints.len());
    let mut assigned_pos = Wide::ZERO;
    let mut assigned_neg = Wide::ZERO;
    for (n, m) in ints {
        let sign = n != flip;
        let (q, r) = t.mul(m)?.div_rem(den);
        let (fneg, fmag, rem) = if sign && !r.is_zero() {
            // floor(−x) = −(trunc(x) + 1), remainder den − r.
            (true, q.add(Wide::ONE)?, den.sub(r))
        } else {
            (sign && !q.is_zero(), q, r)
        };
        if fneg {
            assigned_neg = assigned_neg.add(fmag)?;
        } else {
            assigned_pos = assigned_pos.add(fmag)?;
        }
        floors.push((fneg, fmag));
        rems.push(rem);
    }
    // Units left: t − Σ floors, in [0, parts).
    let left = t
        .add(assigned_neg)?
        .sub(assigned_pos)
        .to_u128()
        .and_then(|l| usize::try_from(l).ok())
        .ok_or(Error::Overflow)?;
    let mut order: Vec<usize> = (0..rems.len()).collect();
    order.sort_by(|&a, &b| rems[b].cmp(&rems[a]).then(a.cmp(&b)));
    for &i in order.iter().take(left) {
        let (n, m) = floors[i];
        floors[i] = if n {
            let m = m.sub(Wide::ONE);
            (!m.is_zero(), m)
        } else {
            (false, m.add(Wide::ONE)?)
        };
    }
    floors
        .into_iter()
        .map(|(n, m)| {
            let e = Exact {
                neg: (n != negative) && !m.is_zero(),
                mag: m,
                scale: 0,
            }
            .mul(u)?;
            let mut d = e.to_decimal()?;
            if d.scale() < unit.scale() {
                d.rescale(unit.scale());
            }
            Ok(Money::new(d, currency))
        })
        .collect()
}

fn zero_at(amount: &Money, unit: Decimal) -> Money {
    let mut z = Decimal::ZERO;
    z.rescale(unit.scale());
    Money::new(z, amount.currency())
}
