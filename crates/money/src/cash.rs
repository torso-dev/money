//! Cash rounding: where the smallest coin is bigger than the minor unit, a cash total is rounded
//! to what can be paid in coins (CHF to 0.05, SEK to 1, NZD to 0.10). The rules are data, in
//! `data/cash-rounding.json`, each with its source.
//!
//! It applies to the total of a cash payment, not to lines, tax or card payments. [`cash_round`]
//! returns the rounded total and the adjustment to print on a receipt.

use rust_decimal::Decimal;
use serde::Serialize;

use crate::currency::Currency;
use crate::data::CASH_RULES;
use crate::error::Result;
use crate::money::Money;
use crate::rounding::{RoundingMode, round_increment};

/// How a rule's facts were checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Verified {
    /// Checked against CLDR's supplemental currencyData by the data generator.
    Cldr,
    /// From the cited authority; not in CLDR.
    Cited,
}

/// One cash rounding rule.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashRule {
    /// The currency code.
    pub currency: &'static str,
    /// The ISO 3166 region it applies in, or `None` for everywhere the currency is used.
    pub region: Option<&'static str>,
    /// The cash increment, in major units.
    #[serde(with = "rust_decimal::serde::str")]
    pub increment: Decimal,
    /// When it took effect, where known.
    pub since: Option<&'static str>,
    /// Whether the law sets it, even if buyer and seller can agree otherwise. If not, it's what shops
    /// do.
    pub mandatory: bool,
    /// How an exact midpoint rounds.
    pub tie: RoundingMode,
    /// How the rule was checked.
    pub verified: Verified,
    /// Totals smaller than this aren't rounded: Finland leaves 1 and 2 cents as they are.
    #[serde(with = "rust_decimal::serde::str_option")]
    pub exact_below: Option<Decimal>,
    /// Whether a total that would round to nothing rounds up to one increment instead: in Slovakia,
    /// 1 and 2 cents become 5.
    pub never_zero: bool,
    /// Where it comes from.
    pub source: &'static str,
}

impl CashRule {
    /// Every rule.
    #[must_use]
    pub fn all() -> &'static [Self] {
        &CASH_RULES
    }

    /// The rule for `currency` in `region` (ISO 3166 alpha-2), if cash there is rounded. A
    /// regional rule wins over the currency-wide one; with no region, only a currency-wide rule
    /// matches (EUR has none: rounding is per country).
    #[must_use]
    pub fn find(currency: Currency, region: Option<&str>) -> Option<&'static Self> {
        let code = currency.code();
        region
            .and_then(|r| {
                CASH_RULES
                    .iter()
                    .find(|c| c.currency == code && c.region == Some(r))
            })
            .or_else(|| {
                CASH_RULES
                    .iter()
                    .find(|c| c.currency == code && c.region.is_none())
            })
    }
}

/// A cash-rounded total.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashRounded {
    /// The amount to pay in cash.
    pub total: Money,
    /// `total − original`: the "rounding" line on a receipt.
    pub adjustment: Money,
    /// The rule for the region, or `None` when cash isn't rounded there. Then `total` is the original
    /// rounded to the minor unit, as it is for a total under the rule's `exact_below`.
    pub rule: Option<&'static CashRule>,
}

/// Rounds `total` for payment in cash in `region`. `mode` overrides the rule's tie rule (the
/// rule's is used when `None`). With no rule, the total is only rounded to the minor unit.
pub fn cash_round(
    total: &Money,
    region: Option<&str>,
    mode: Option<RoundingMode>,
) -> Result<CashRounded> {
    let rule = CashRule::find(total.currency(), region);
    let exact = |r: &CashRule| r.exact_below.is_some_and(|b| total.amount().abs() < b);
    let rounded = match rule {
        Some(r) if !exact(r) => {
            let minor = total.currency().minor_unit()?;
            // The increment at the currency's scale, so the result reads 1.05, not 1.05000.
            let inc = if r.increment.scale() < minor.scale() {
                let mut i = r.increment;
                i.rescale(minor.scale());
                i
            } else {
                r.increment
            };
            let mut amount = round_increment(total.amount(), inc, mode.unwrap_or(r.tie))?;
            // Less than half a cent is nothing, not a coin.
            if r.never_zero && amount.is_zero() && !total.round(RoundingMode::HalfUp)?.is_zero() {
                amount = if total.is_negative() { -inc } else { inc };
            }
            Money::new(amount, total.currency())
        }
        _ => total.round(mode.unwrap_or(RoundingMode::HalfUp))?,
    };
    Ok(CashRounded {
        total: rounded,
        adjustment: rounded.sub(total)?,
        rule,
    })
}
