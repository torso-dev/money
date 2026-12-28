//! Tax maths: inclusive and exclusive prices, multiple and compound rates, and where rounding
//! happens. Which rates apply where is the caller's business (jurisdiction rules are out of
//! scope); this computes amounts that always add up.
//!
//! # Rounding level
//!
//! Where tax is rounded changes the total by a cent or more, and invoices must say what they did,
//! so it's a [`TaxPolicy`] field:
//!
//! - [`RoundingLevel::Line`]: each line's tax is rounded, and totals are sums of rounded lines.
//!   Receipts and many POS systems.
//! - [`RoundingLevel::Group`]: tax is computed and rounded once per rate, on every line that
//!   carries it: the EU's "VAT amount per rate" (VAT Directive 2006/112/EC art. 226(8) and (10),
//!   EN 16931 BG-23). A line with several rates counts towards each. Each rate's tax is then
//!   allocated back over its lines by largest remainder, so lines still add up.
//! - [`RoundingLevel::Total`]: tax is rounded once, on the whole document, and allocated over
//!   rates and then lines.
//!
//! # Rates
//!
//! A line lists the ids of the rates that apply to it, in order. A simple rate is a percentage
//! of the net amount; a [`compound`](TaxRate::compound) rate is a percentage of the net amount
//! plus every tax listed before it (Quebec's QST before 2013, some excise and VAT stacks).
//!
//! # Invariants
//!
//! For every line and for the totals, `net + tax = gross` exactly; line nets, taxes and grosses
//! add up to the totals; per-rate taxes add up to the tax total.

use std::collections::BTreeMap;

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::allocate;
use crate::currency::Currency;
use crate::error::{Error, Result};
use crate::money::Money;
use crate::rounding::RoundingMode;
use crate::wide;

/// A tax rate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxRate {
    /// The id lines refer to it by: `"vat-std"`, `"gst"`.
    pub id: String,
    /// The rate as a percentage: `20` for 20 %, `5.5`, `0`.
    #[serde(with = "rust_decimal::serde::str")]
    pub percent: Decimal,
    /// Whether it's charged on the net amount plus the taxes listed before it on a line.
    #[serde(default)]
    pub compound: bool,
}

impl TaxRate {
    /// A simple rate.
    pub fn new(id: impl Into<String>, percent: Decimal) -> Self {
        Self {
            id: id.into(),
            percent,
            compound: false,
        }
    }

    /// A compound rate.
    pub fn compound(id: impl Into<String>, percent: Decimal) -> Self {
        Self {
            compound: true,
            ..Self::new(id, percent)
        }
    }
}

/// Whether line amounts include tax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Prices {
    /// Amounts are net; tax is added.
    #[default]
    Exclusive,
    /// Amounts are gross (shelf prices in the EU, the UK and Australia); tax is taken out.
    Inclusive,
}

/// Where tax is rounded. See the [module docs](self).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RoundingLevel {
    /// Per line.
    #[default]
    Line,
    /// Once per rate, over the lines that carry it (the EU's VAT amount per rate).
    Group,
    /// Once, on the total.
    Total,
}

/// How to calculate tax. The default is exclusive prices, rounded per line, half-up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxPolicy {
    /// Whether line amounts include tax.
    #[serde(default)]
    pub prices: Prices,
    /// Where tax is rounded.
    #[serde(default)]
    pub level: RoundingLevel,
    /// How tax amounts round to the minor unit. Defaults to half-up ([`RoundingMode::HalfUp`]),
    /// which most VAT administrations and EN 16931 implementations use.
    #[serde(default = "TaxPolicy::default_mode")]
    pub mode: RoundingMode,
}

impl TaxPolicy {
    /// [`TaxPolicy::mode`]'s default: half-up.
    pub const DEFAULT_MODE: RoundingMode = RoundingMode::HalfUp;

    const fn default_mode() -> RoundingMode {
        Self::DEFAULT_MODE
    }
}

impl Default for TaxPolicy {
    fn default() -> Self {
        Self {
            prices: Prices::default(),
            level: RoundingLevel::default(),
            mode: Self::DEFAULT_MODE,
        }
    }
}

/// A line to tax: its amount (after any line discount) and the ids of its rates, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxLine {
    /// Net with [`Prices::Exclusive`], gross with [`Prices::Inclusive`].
    pub amount: Money,
    /// The rates that apply, by id, in the order they're charged.
    #[serde(default)]
    pub rates: Vec<String>,
}

/// One tax on one line.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineTax {
    /// The rate id.
    pub rate: String,
    /// The tax, rounded to the minor unit.
    pub amount: Money,
}

/// A taxed line.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineResult {
    /// Without tax.
    pub net: Money,
    /// Each tax.
    pub taxes: Vec<LineTax>,
    /// All its taxes.
    pub tax: Money,
    /// With tax.
    pub gross: Money,
}

/// The total for one rate: the VAT summary row on an invoice.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateTotal {
    /// The rate id.
    pub rate: String,
    /// The percentage.
    #[serde(with = "rust_decimal::serde::str")]
    pub percent: Decimal,
    /// What it was charged on: the lines' net amounts, plus their earlier taxes for a compound
    /// rate.
    pub base: Money,
    /// The tax.
    pub tax: Money,
}

/// The result of [`calculate`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxResult {
    /// One per input line, in order.
    pub lines: Vec<LineResult>,
    /// One per rate used, in the order rates were given.
    pub rates: Vec<RateTotal>,
    /// Total without tax.
    pub net: Money,
    /// Total tax.
    pub tax: Money,
    /// Total with tax.
    pub gross: Money,
}

/// The most lines one calculation takes.
pub const MAX_LINES: usize = 100_000;

/// Each rate's coefficient on a line (`tax_i = net × c_i`), and `F = 1 + Σ c`, gross ÷ net.
fn coefficients(
    ids: &[String],
    rates: &BTreeMap<&str, &TaxRate>,
) -> Result<(Vec<Decimal>, Decimal)> {
    let mut cs = Vec::with_capacity(ids.len());
    let mut f = Decimal::ONE;
    for (i, id) in ids.iter().enumerate() {
        if ids[..i].contains(id) {
            return Err(Error::InvalidArgument(format!(
                "rate {id:?} is listed twice on a line"
            )));
        }
        let r = rates
            .get(id.as_str())
            .ok_or_else(|| Error::InvalidArgument(format!("unknown tax rate {id:?}")))?;
        let fraction = percent_to_fraction(r.percent)?;
        let c = if r.compound {
            wide::mul(fraction, f)?
        } else {
            fraction
        };
        f = wide::add(f, c)?;
        cs.push(c);
    }
    if f <= Decimal::ZERO {
        return Err(Error::InvalidArgument(
            "the rates on a line total -100 % or less".into(),
        ));
    }
    Ok((cs, f))
}

/// `20` → `0.20`, exactly (a shift of the decimal point).
fn percent_to_fraction(p: Decimal) -> Result<Decimal> {
    let mut f = p;
    f.set_scale(p.scale() + 2).map_err(|_| Error::Precision)?;
    Ok(f)
}

/// The unrounded tax for `amount` under coefficient `c`, as a numerator/denominator pair to
/// round later in one step.
fn tax_terms(
    amount: Decimal,
    c: Decimal,
    f: Decimal,
    prices: Prices,
) -> (Vec<Decimal>, Vec<Decimal>) {
    match prices {
        Prices::Exclusive => (vec![amount, c], vec![]),
        Prices::Inclusive => (vec![amount, c], vec![f]),
    }
}

#[allow(clippy::too_many_lines)] // One pass per stage; splitting it scatters the invariants.
/// Calculates tax on `lines`. All lines must be in one currency, with a minor unit.
pub fn calculate(lines: &[TaxLine], rates: &[TaxRate], policy: &TaxPolicy) -> Result<TaxResult> {
    let Some(first) = lines.first() else {
        return Err(Error::InvalidArgument("no lines".into()));
    };
    if lines.len() > MAX_LINES {
        return Err(Error::InvalidArgument(format!("at most {MAX_LINES} lines")));
    }
    let currency = first.amount.currency();
    let places = currency.minor_units_or_err()?;
    let mut by_id = BTreeMap::new();
    for r in rates {
        if by_id.insert(r.id.as_str(), r).is_some() {
            return Err(Error::InvalidArgument(format!(
                "rate {:?} is defined twice",
                r.id
            )));
        }
    }
    for l in lines {
        if l.amount.currency() != currency {
            return Err(Error::CurrencyMismatch {
                left: currency.code().to_owned(),
                right: l.amount.currency().code().to_owned(),
            });
        }
    }
    let coeffs: Vec<(Vec<Decimal>, Decimal)> = lines
        .iter()
        .map(|l| coefficients(&l.rates, &by_id))
        .collect::<Result<_>>()?;
    let round = |num: &[Decimal], den: &[Decimal]| wide::ratio_round(num, den, places, policy.mode);
    let money = |d: Decimal| Money::new(d, currency);

    // taxes[line][k]: the rounded tax for the line's k-th rate.
    let mut taxes: Vec<Vec<Decimal>> = lines
        .iter()
        .map(|l| vec![Decimal::ZERO; l.rates.len()])
        .collect();
    match policy.level {
        RoundingLevel::Line => {
            for (li, l) in lines.iter().enumerate() {
                let (cs, f) = &coeffs[li];
                for (k, c) in cs.iter().enumerate() {
                    let (n, d) = tax_terms(l.amount.amount(), *c, *f, policy.prices);
                    taxes[li][k] = round(&n, &d)?;
                }
            }
        }
        RoundingLevel::Group | RoundingLevel::Total => {
            // Groups: lines with the same ordered rates, so the same coefficients.
            let mut groups: BTreeMap<&[String], Vec<usize>> = BTreeMap::new();
            for (li, l) in lines.iter().enumerate() {
                groups.entry(l.rates.as_slice()).or_default().push(li);
            }
            let groups: Vec<Vec<usize>> = groups.into_values().collect();
            // Per group and rate, the exact tax as numerator and denominator factors.
            let mut cells: Vec<Vec<(Vec<Decimal>, Vec<Decimal>)>> =
                Vec::with_capacity(groups.len());
            for members in &groups {
                let sum = wide::sum(members.iter().map(|&i| lines[i].amount.amount()))?;
                let (cs, f) = &coeffs[members[0]];
                cells.push(
                    cs.iter()
                        .map(|c| tax_terms(sum, *c, *f, policy.prices))
                        .collect(),
                );
            }
            let group_tax: Vec<Vec<Decimal>> = if policy.level == RoundingLevel::Group {
                per_rate_tax(&groups, &cells, lines, &coeffs, places, policy.mode)?
            } else {
                // Round the grand total once, exactly, then share it over the (group, rate)
                // cells by their (closely approximated) exact amounts.
                let all: Vec<(Vec<Decimal>, Vec<Decimal>)> =
                    cells.iter().flatten().cloned().collect();
                let total = wide::sum_ratios_round(&all, places, policy.mode)?;
                let weights = all
                    .iter()
                    .map(|(n, d)| {
                        wide::ratio_round(n, d, 6, RoundingMode::HalfEven)
                            .or_else(|_| wide::ratio_round(n, d, 0, RoundingMode::HalfEven))
                    })
                    .collect::<Result<Vec<_>>>()?;
                let shares = share(money(total), &weights, None)?;
                let mut it = shares.into_iter();
                cells
                    .iter()
                    .map(|g| {
                        g.iter()
                            .map(|_| it.next().unwrap_or(Decimal::ZERO))
                            .collect()
                    })
                    .collect()
            };
            // Share each group's tax over its lines: within a group every line has the same
            // coefficients, so its exact tax is proportional to its amount.
            for (members, per_rate) in groups.iter().zip(&group_tax) {
                let weights: Vec<Decimal> =
                    members.iter().map(|&i| lines[i].amount.amount()).collect();
                for (k, &t) in per_rate.iter().enumerate() {
                    let parts = share(
                        money(t),
                        &weights,
                        Some("cannot share a tax over lines that net to zero"),
                    )?;
                    for (&li, p) in members.iter().zip(parts) {
                        taxes[li][k] = p;
                    }
                }
            }
        }
    }

    // Assemble lines.
    let mut out_lines = Vec::with_capacity(lines.len());
    for (li, l) in lines.iter().enumerate() {
        let tax = wide::sum(taxes[li].iter().copied())?;
        let (net, gross) = match policy.prices {
            Prices::Exclusive => (l.amount.amount(), wide::add(l.amount.amount(), tax)?),
            Prices::Inclusive => (wide::sub(l.amount.amount(), tax)?, l.amount.amount()),
        };
        out_lines.push(LineResult {
            net: pad(money(net), places),
            taxes: l
                .rates
                .iter()
                .zip(&taxes[li])
                .map(|(id, t)| LineTax {
                    rate: id.clone(),
                    amount: pad(money(*t), places),
                })
                .collect(),
            tax: pad(money(tax), places),
            gross: pad(money(gross), places),
        });
    }

    // Per-rate totals, in the order rates were given.
    let mut out_rates = Vec::new();
    for r in rates {
        let mut base = Vec::new();
        let mut tax = Vec::new();
        let mut used = false;
        for (li, l) in lines.iter().enumerate() {
            if let Some(k) = l.rates.iter().position(|id| *id == r.id) {
                used = true;
                let mut b = out_lines[li].net.amount();
                if r.compound {
                    b = wide::add(b, wide::sum(taxes[li][..k].iter().copied())?)?;
                }
                base.push(b);
                tax.push(taxes[li][k]);
            }
        }
        if used {
            out_rates.push(RateTotal {
                rate: r.id.clone(),
                percent: r.percent,
                base: pad(money(wide::sum(base)?), places),
                tax: pad(money(wide::sum(tax)?), places),
            });
        }
    }
    let sum = |f: fn(&LineResult) -> Decimal| wide::sum(out_lines.iter().map(f));
    let net = pad(money(sum(|l| l.net.amount())?), places);
    let tax = pad(money(sum(|l| l.tax.amount())?), places);
    let gross = pad(money(sum(|l| l.gross.amount())?), places);
    Ok(TaxResult {
        lines: out_lines,
        rates: out_rates,
        net,
        tax,
        gross,
    })
}

/// [`RoundingLevel::Group`]: each rate's tax rounded once over every (group, rate) cell that
/// carries it, then shared back over those cells. Groups with the same coefficients for the rate
/// (the usual case) share by amount, exactly; otherwise by their closely approximated exact taxes.
fn per_rate_tax(
    groups: &[Vec<usize>],
    cells: &[Vec<(Vec<Decimal>, Vec<Decimal>)>],
    lines: &[TaxLine],
    coeffs: &[(Vec<Decimal>, Decimal)],
    places: u32,
    mode: RoundingMode,
) -> Result<Vec<Vec<Decimal>>> {
    let currency = lines[0].amount.currency();
    // Each rate's cells, as (group, position of the rate on the group's lines).
    let mut by_rate: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    for (g, members) in groups.iter().enumerate() {
        for (k, id) in lines[members[0]].rates.iter().enumerate() {
            by_rate.entry(id.as_str()).or_default().push((g, k));
        }
    }
    let mut out: Vec<Vec<Decimal>> = cells.iter().map(|g| vec![Decimal::ZERO; g.len()]).collect();
    for at in by_rate.values() {
        let terms: Vec<(Vec<Decimal>, Vec<Decimal>)> =
            at.iter().map(|&(g, k)| cells[g][k].clone()).collect();
        let total = wide::sum_ratios_round(&terms, places, mode)?;
        let coefficient = |&(g, k): &(usize, usize)| {
            let (cs, f) = &coeffs[groups[g][0]];
            (cs[k], *f)
        };
        let same = at.iter().all(|c| coefficient(c) == coefficient(&at[0]));
        let weights = if same {
            at.iter()
                .map(|&(g, _)| wide::sum(groups[g].iter().map(|&i| lines[i].amount.amount())))
                .collect::<Result<Vec<_>>>()?
        } else {
            terms
                .iter()
                .map(|(n, d)| {
                    wide::ratio_round(n, d, 6, RoundingMode::HalfEven)
                        .or_else(|_| wide::ratio_round(n, d, 0, RoundingMode::HalfEven))
                })
                .collect::<Result<Vec<_>>>()?
        };
        let parts = share(
            Money::new(total, currency),
            &weights,
            Some("cannot share a tax over lines that net to zero"),
        )?;
        for (&(g, k), p) in at.iter().zip(parts) {
            out[g][k] = p;
        }
    }
    Ok(out)
}

/// Shares `total` over `weights` by largest remainder; all zeros when `total` is zero.
fn share(total: Money, weights: &[Decimal], cancel: Option<&str>) -> Result<Vec<Decimal>> {
    if total.is_zero() {
        return Ok(vec![total.amount(); weights.len()]);
    }
    match allocate::by_weights(&total, weights, None) {
        Ok(p) => Ok(p.into_iter().map(|m| m.amount()).collect()),
        Err(Error::InvalidArgument(_)) if cancel.is_some() => {
            Err(Error::InvalidArgument(cancel.unwrap_or_default().into()))
        }
        Err(e) => Err(e),
    }
}

/// Pads to the minor-unit scale for display (`5` → `5.00`) without changing the value.
fn pad(m: Money, places: u32) -> Money {
    let mut a = m.amount();
    if a.scale() < places {
        let mut p = a;
        p.rescale(places);
        if p == a {
            a = p;
        }
    }
    Money::new(a, m.currency())
}

/// Tax on one amount: a shorthand for a one-line [`calculate`].
pub fn single(amount: &Money, rates: &[TaxRate], policy: &TaxPolicy) -> Result<TaxResult> {
    calculate(
        &[TaxLine {
            amount: *amount,
            rates: rates.iter().map(|r| r.id.clone()).collect(),
        }],
        rates,
        policy,
    )
}

/// The net price, in whole minor units, whose tax-exclusive gross under `rates` (rounded per
/// line with `mode`) is exactly `gross`, or `None` when no net price lands on it (with 20 %,
/// no net in cents gives a gross of 0.01 more than 1.19).
///
/// Taking tax out of a gross price ([`Prices::Inclusive`]) always works; this answers the other
/// question, "what do I charge net so the customer pays exactly 9.99?".
pub fn net_for_gross(
    gross: &Money,
    rates: &[TaxRate],
    mode: RoundingMode,
) -> Result<Option<Money>> {
    let currency: Currency = gross.currency();
    let unit = currency.minor_unit()?;
    let places = currency.minor_units_or_err()?;
    let by_id = rates.iter().map(|r| (r.id.as_str(), r)).collect();
    let ids: Vec<String> = rates.iter().map(|r| r.id.clone()).collect();
    let (_, f) = coefficients(&ids, &by_id)?;
    let guess = wide::ratio_round(&[gross.amount()], &[f], places, RoundingMode::HalfEven)?;
    let policy = TaxPolicy {
        prices: Prices::Exclusive,
        level: RoundingLevel::Line,
        mode,
    };
    // Rounding moves a gross by at most half a unit per rate, so the answer, if any, is within a
    // few units of the exact quotient.
    let reach = i64::try_from(rates.len())
        .unwrap_or(i64::MAX)
        .saturating_add(2);
    for step in 0..=reach {
        for sign in [Decimal::ZERO, Decimal::ONE, Decimal::NEGATIVE_ONE] {
            if step == 0 && !sign.is_zero() || step != 0 && sign.is_zero() {
                continue;
            }
            let delta = wide::mul(wide::mul(Decimal::from(step), sign)?, unit)?;
            let net = Money::new(wide::add(guess, delta)?, currency);
            let r = single(&net, rates, &policy)?;
            if r.gross.amount() == gross.amount() {
                return Ok(Some(pad(net, places)));
            }
        }
    }
    Ok(None)
}
