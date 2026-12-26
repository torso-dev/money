//! UniFFI bindings for [`torso_money`]. `@torso/money` uses them through
//! uniffi-bindgen-react-native: WebAssembly in browsers and Node.js, JSI on React Native.
//!
//! Amounts, rates and percentages cross as decimal strings, and minor units as `i64` (a `bigint` in
//! JavaScript). None is ever a float.

// UniFFI passes every argument by value (it's lifted from a foreign buffer into an owned Rust
// value). Borrowing isn't an option.
#![allow(clippy::needless_pass_by_value)]

uniffi::setup_scaffolding!("torso_money");

// The wasm2 player needs this crate's allocator and panic hook exported from the module, and the
// linker drops a crate nothing references.
#[cfg(target_arch = "wasm32")]
extern crate uniffi_runtime_wasm as _;

use std::cmp::Ordering;

use torso_money as core;
use torso_money::{Currency, Decimal, Money, Rounding};

// ---------- Errors ----------

/// Everything that can go wrong; the variant is the stable code. In TypeScript each is a class
/// with a `message`; `@torso/money` turns them into one `MoneyError` with a `code`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum MoneyError {
    /// Text that should be a decimal isn't one.
    #[error("{message}")]
    Parse { message: String },
    /// No ISO 4217 currency has this code.
    #[error("{message}")]
    UnknownCurrency { message: String },
    /// Two currencies where one was needed.
    #[error("{message}")]
    CurrencyMismatch { message: String },
    /// Too large to hold.
    #[error("{message}")]
    Overflow { message: String },
    /// Needs more than 28 decimal places: round explicitly.
    #[error("{message}")]
    Precision { message: String },
    /// Division by zero.
    #[error("{message}")]
    DivisionByZero { message: String },
    /// The currency has no minor unit.
    #[error("{message}")]
    NoMinorUnit { message: String },
    /// An argument is out of range or malformed.
    #[error("{message}")]
    InvalidArgument { message: String },
}

impl From<core::Error> for MoneyError {
    fn from(e: core::Error) -> Self {
        let message = e.to_string();
        match e {
            core::Error::Parse { .. } => Self::Parse { message },
            core::Error::UnknownCurrency(_) => Self::UnknownCurrency { message },
            core::Error::CurrencyMismatch { .. } => Self::CurrencyMismatch { message },
            core::Error::Overflow => Self::Overflow { message },
            core::Error::Precision => Self::Precision { message },
            core::Error::DivisionByZero => Self::DivisionByZero { message },
            core::Error::NoMinorUnit(_) => Self::NoMinorUnit { message },
            _ => Self::InvalidArgument { message },
        }
    }
}

type Result<T> = std::result::Result<T, MoneyError>;

/// The stable error codes, each with what to do about it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ErrorCode {
    /// `parse`, `overflow`, ...
    pub code: String,
    /// One sentence on how to fix it.
    pub fix: String,
}

/// Every error code and its fix.
#[uniffi::export]
pub fn error_codes() -> Vec<ErrorCode> {
    core::Error::CODES
        .iter()
        .map(|c| ErrorCode {
            code: (*c).to_owned(),
            fix: core::Error::fix_for(c).to_owned(),
        })
        .collect()
}

// ---------- Values ----------

/// An amount: a decimal string and an ISO 4217 code.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MoneyValue {
    /// Plain decimal text, at least the currency's minor-unit places: `"12.30"`.
    pub amount: String,
    /// `"EUR"`.
    pub currency: String,
}

impl MoneyValue {
    fn core(&self) -> Result<Money> {
        Ok(Money::parse(&self.amount, &self.currency)?)
    }
}

impl From<Money> for MoneyValue {
    fn from(m: Money) -> Self {
        Self {
            amount: m.amount_string(),
            currency: m.currency().code().to_owned(),
        }
    }
}

fn dec(s: &str) -> Result<Decimal> {
    Ok(core::parse_decimal(s)?)
}

fn decs(v: &[String]) -> Result<Vec<Decimal>> {
    v.iter().map(|s| dec(s)).collect()
}

fn currency(code: &str) -> Result<Currency> {
    Ok(Currency::from_code(code)?)
}

/// How to round. See `torso_money::RoundingMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RoundingMode {
    HalfEven,
    HalfUp,
    HalfDown,
    HalfCeiling,
    HalfFloor,
    Up,
    Down,
    Ceiling,
    Floor,
}

impl From<RoundingMode> for core::RoundingMode {
    fn from(m: RoundingMode) -> Self {
        match m {
            RoundingMode::HalfEven => Self::HalfEven,
            RoundingMode::HalfUp => Self::HalfUp,
            RoundingMode::HalfDown => Self::HalfDown,
            RoundingMode::HalfCeiling => Self::HalfCeiling,
            RoundingMode::HalfFloor => Self::HalfFloor,
            RoundingMode::Up => Self::Up,
            RoundingMode::Down => Self::Down,
            RoundingMode::Ceiling => Self::Ceiling,
            RoundingMode::Floor => Self::Floor,
        }
    }
}

impl From<core::RoundingMode> for RoundingMode {
    fn from(m: core::RoundingMode) -> Self {
        match m {
            core::RoundingMode::HalfUp => Self::HalfUp,
            core::RoundingMode::HalfDown => Self::HalfDown,
            core::RoundingMode::HalfCeiling => Self::HalfCeiling,
            core::RoundingMode::HalfFloor => Self::HalfFloor,
            core::RoundingMode::Up => Self::Up,
            core::RoundingMode::Down => Self::Down,
            core::RoundingMode::Ceiling => Self::Ceiling,
            core::RoundingMode::Floor => Self::Floor,
            core::RoundingMode::HalfEven => Self::HalfEven,
        }
    }
}

/// Where to round: `places` decimal places, or a multiple of `increment`. Exactly one is set.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RoundingRule {
    /// Decimal places.
    pub places: Option<u32>,
    /// A positive increment, as a decimal string: `"0.05"`.
    pub increment: Option<String>,
    /// How.
    pub mode: RoundingMode,
}

impl RoundingRule {
    fn core(&self) -> Result<Rounding> {
        match (self.places, &self.increment) {
            (Some(p), None) => Ok(Rounding::places(p, self.mode.into())),
            (None, Some(i)) => Ok(Rounding::increment(dec(i)?, self.mode.into())),
            _ => Err(MoneyError::InvalidArgument {
                message: "a rounding rule needs exactly one of places and increment".into(),
            }),
        }
    }
}

// ---------- About and data ----------

/// The library version.
#[uniffi::export]
pub fn version() -> String {
    core::VERSION.to_owned()
}

/// Which pinned data this build carries.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DataInfo {
    /// Where the ISO 4217 table came from (a pinned commit).
    pub iso_source: String,
    /// The month of the latest change it includes.
    pub iso_as_of: String,
    /// The CLDR release for historic minor units and cash rules.
    pub cldr: String,
}

/// The pinned data versions.
#[uniffi::export]
pub fn data_info() -> DataInfo {
    DataInfo {
        iso_source: core::data::ISO_4217_SOURCE.to_owned(),
        iso_as_of: core::data::ISO_4217_AS_OF.to_owned(),
        cldr: core::data::CLDR_VERSION.to_owned(),
    }
}

/// An ISO 4217 currency.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CurrencyInfo {
    pub code: String,
    pub numeric: Option<u16>,
    pub name: String,
    /// `None` where ISO says "N.A." (XAU, XDR).
    pub minor_units: Option<u8>,
    pub historic: bool,
    /// `YYYY-MM` or `YYYY`.
    pub withdrawn: Option<String>,
    /// Where it's legal tender today.
    pub regions: Vec<String>,
}

impl From<Currency> for CurrencyInfo {
    fn from(c: Currency) -> Self {
        Self {
            code: c.code().to_owned(),
            numeric: c.numeric(),
            name: c.name().to_owned(),
            minor_units: c.minor_units(),
            historic: c.is_historic(),
            withdrawn: c.withdrawn().map(str::to_owned),
            regions: c.regions().iter().map(|r| (*r).to_owned()).collect(),
        }
    }
}

/// The currency with this alphabetic code.
#[uniffi::export]
pub fn currency_info(code: String) -> Result<CurrencyInfo> {
    Ok(currency(&code)?.into())
}

/// The currency with this numeric code (a reused number finds today's currency).
#[uniffi::export]
pub fn currency_by_numeric(numeric: u16) -> Result<CurrencyInfo> {
    Ok(Currency::from_numeric(numeric)?.into())
}

/// Every currency, by code; historic ones only if asked for.
#[uniffi::export]
pub fn currencies(include_historic: bool) -> Vec<CurrencyInfo> {
    Currency::all()
        .filter(|c| include_historic || !c.is_historic())
        .map(Into::into)
        .collect()
}

/// The currencies legal tender in a region (ISO 3166 alpha-2) today.
#[uniffi::export]
pub fn currencies_for_region(region: String) -> Vec<CurrencyInfo> {
    Currency::for_region(&region).map(Into::into).collect()
}

// ---------- Decimals ----------

/// Validates and normalises a decimal string (`"1e3"` → `"1000"`, `"-0"` → `"0"`).
#[uniffi::export]
pub fn parse_decimal(text: String) -> Result<String> {
    Ok(core::format_decimal(dec(&text)?))
}

/// A decimal rounded by a rule.
#[uniffi::export]
pub fn round_decimal(value: String, rule: RoundingRule) -> Result<String> {
    Ok(core::format_decimal(rule.core()?.apply(dec(&value)?)?))
}

/// A decimal rounded to significant digits.
#[uniffi::export]
pub fn round_significant(value: String, digits: u32, mode: RoundingMode) -> Result<String> {
    Ok(core::format_decimal(core::rounding::round_significant(
        dec(&value)?,
        digits,
        mode.into(),
    )?))
}

// ---------- Money ----------

/// Parses and normalises an amount.
#[uniffi::export]
pub fn money_parse(amount: String, currency: String) -> Result<MoneyValue> {
    Ok(Money::parse(&amount, &currency)?.into())
}

/// Zero in a currency, at its minor-unit scale.
#[uniffi::export]
pub fn money_zero(currency_code: String) -> Result<MoneyValue> {
    Ok(Money::zero(currency(&currency_code)?).into())
}

/// From integer minor units.
#[uniffi::export]
pub fn money_from_minor(units: i64, currency_code: String) -> Result<MoneyValue> {
    Ok(Money::from_minor(i128::from(units), currency(&currency_code)?)?.into())
}

/// To integer minor units (must be whole and fit in 64 bits).
#[uniffi::export]
pub fn money_to_minor(value: MoneyValue) -> Result<i64> {
    i64::try_from(value.core()?.to_minor()?).map_err(|_| MoneyError::Overflow {
        message: "more minor units than a 64-bit integer holds".into(),
    })
}

/// `a + b`.
#[uniffi::export]
pub fn money_add(a: MoneyValue, b: MoneyValue) -> Result<MoneyValue> {
    Ok(a.core()?.add(&b.core()?)?.into())
}

/// `a - b`.
#[uniffi::export]
pub fn money_sub(a: MoneyValue, b: MoneyValue) -> Result<MoneyValue> {
    Ok(a.core()?.sub(&b.core()?)?.into())
}

/// The sum of amounts in one currency.
#[uniffi::export]
pub fn money_sum(currency_code: String, items: Vec<MoneyValue>) -> Result<MoneyValue> {
    let items = items
        .iter()
        .map(MoneyValue::core)
        .collect::<Result<Vec<_>>>()?;
    Ok(Money::sum(currency(&currency_code)?, &items)?.into())
}

/// `value × factor`, exactly.
#[uniffi::export]
pub fn money_mul(value: MoneyValue, factor: String) -> Result<MoneyValue> {
    Ok(value.core()?.mul(dec(&factor)?)?.into())
}

/// `value × numerator ÷ denominator`, rounded once by `rule`.
#[uniffi::export]
pub fn money_mul_div(
    value: MoneyValue,
    numerator: String,
    denominator: String,
    rule: RoundingRule,
) -> Result<MoneyValue> {
    Ok(value
        .core()?
        .mul_div(dec(&numerator)?, dec(&denominator)?, rule.core()?)?
        .into())
}

/// `a ÷ b` as a ratio, same currency.
#[uniffi::export]
pub fn money_ratio(
    a: MoneyValue,
    b: MoneyValue,
    places: u32,
    mode: RoundingMode,
) -> Result<String> {
    Ok(core::format_decimal(a.core()?.ratio(
        &b.core()?,
        places,
        mode.into(),
    )?))
}

/// Rounded to the currency's minor unit.
#[uniffi::export]
pub fn money_round(value: MoneyValue, mode: RoundingMode) -> Result<MoneyValue> {
    Ok(value.core()?.round(mode.into())?.into())
}

/// Rounded by a rule.
#[uniffi::export]
pub fn money_round_with(value: MoneyValue, rule: RoundingRule) -> Result<MoneyValue> {
    Ok(value.core()?.round_with(rule.core()?)?.into())
}

/// -1, 0 or 1.
#[uniffi::export]
pub fn money_compare(a: MoneyValue, b: MoneyValue) -> Result<i8> {
    Ok(match a.core()?.compare(&b.core()?)? {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    })
}

/// Whether the amount is a whole number of minor units.
#[uniffi::export]
pub fn money_is_rounded(value: MoneyValue) -> Result<bool> {
    Ok(value.core()?.is_rounded()?)
}

// ---------- Allocation ----------

fn unit(u: Option<String>) -> Result<Option<Decimal>> {
    u.map(|u| dec(&u)).transpose()
}

fn values(v: Vec<Money>) -> Vec<MoneyValue> {
    v.into_iter().map(Into::into).collect()
}

/// Splits by non-negative ratios, largest remainder.
#[uniffi::export]
pub fn allocate_by_ratios(
    amount: MoneyValue,
    ratios: Vec<String>,
    unit_size: Option<String>,
) -> Result<Vec<MoneyValue>> {
    Ok(values(core::allocate::by_ratios(
        &amount.core()?,
        &decs(&ratios)?,
        unit(unit_size)?,
    )?))
}

/// Splits into equal parts.
#[uniffi::export]
pub fn allocate_split(
    amount: MoneyValue,
    parts: u32,
    unit_size: Option<String>,
) -> Result<Vec<MoneyValue>> {
    let parts = usize::try_from(parts).map_err(|_| MoneyError::InvalidArgument {
        message: "too many parts".into(),
    })?;
    Ok(values(core::allocate::split(
        &amount.core()?,
        parts,
        unit(unit_size)?,
    )?))
}

/// Splits by signed weights.
#[uniffi::export]
pub fn allocate_by_weights(
    amount: MoneyValue,
    weights: Vec<String>,
    unit_size: Option<String>,
) -> Result<Vec<MoneyValue>> {
    Ok(values(core::allocate::by_weights(
        &amount.core()?,
        &decs(&weights)?,
        unit(unit_size)?,
    )?))
}

/// `amount × part ÷ whole`, rounded to the minor unit.
#[uniffi::export]
pub fn prorate(
    amount: MoneyValue,
    part: String,
    whole: String,
    mode: RoundingMode,
) -> Result<MoneyValue> {
    Ok(core::allocate::prorate(&amount.core()?, dec(&part)?, dec(&whole)?, mode.into())?.into())
}

// ---------- Cash ----------

/// A cash rounding rule.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CashRuleInfo {
    pub currency: String,
    pub region: Option<String>,
    pub increment: String,
    pub since: Option<String>,
    pub mandatory: bool,
    pub tie: RoundingMode,
    /// `"cldr"` (checked against CLDR) or `"cited"`.
    pub verified: String,
    /// Totals smaller than this aren't rounded.
    pub exact_below: Option<String>,
    /// Whether a total that would round to nothing rounds up to one increment instead.
    pub never_zero: bool,
    pub source: String,
}

impl From<&core::cash::CashRule> for CashRuleInfo {
    fn from(r: &core::cash::CashRule) -> Self {
        Self {
            currency: r.currency.to_owned(),
            region: r.region.map(str::to_owned),
            increment: core::format_decimal(r.increment),
            since: r.since.map(str::to_owned),
            mandatory: r.mandatory,
            tie: r.tie.into(),
            verified: match r.verified {
                core::cash::Verified::Cldr => "cldr".into(),
                core::cash::Verified::Cited => "cited".into(),
            },
            exact_below: r.exact_below.map(core::format_decimal),
            never_zero: r.never_zero,
            source: r.source.to_owned(),
        }
    }
}

/// A cash-rounded total.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CashRounded {
    pub total: MoneyValue,
    pub adjustment: MoneyValue,
    pub rule: Option<CashRuleInfo>,
}

/// Every cash rounding rule.
#[uniffi::export]
pub fn cash_rules() -> Vec<CashRuleInfo> {
    core::cash::CashRule::all().iter().map(Into::into).collect()
}

/// Rounds a total for payment in cash in a region.
#[uniffi::export]
pub fn cash_round(
    total: MoneyValue,
    region: Option<String>,
    mode: Option<RoundingMode>,
) -> Result<CashRounded> {
    let r = core::cash::cash_round(&total.core()?, region.as_deref(), mode.map(Into::into))?;
    Ok(CashRounded {
        total: r.total.into(),
        adjustment: r.adjustment.into(),
        rule: r.rule.map(Into::into),
    })
}

// ---------- Tax ----------

/// A tax rate.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaxRate {
    pub id: String,
    /// A percentage as a decimal string: `"20"`, `"5.5"`.
    pub percent: String,
    pub compound: bool,
}

/// Whether line amounts include tax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Prices {
    Exclusive,
    Inclusive,
}

/// Where tax is rounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RoundingLevel {
    Line,
    Group,
    Total,
}

/// How to calculate tax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct TaxPolicy {
    pub prices: Prices,
    pub level: RoundingLevel,
    pub mode: RoundingMode,
}

/// A line to tax.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaxLine {
    pub amount: MoneyValue,
    pub rates: Vec<String>,
}

/// One tax on one line.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LineTax {
    pub rate: String,
    pub amount: MoneyValue,
}

/// A taxed line.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaxedLine {
    pub net: MoneyValue,
    pub taxes: Vec<LineTax>,
    pub tax: MoneyValue,
    pub gross: MoneyValue,
}

/// A per-rate total.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RateTotal {
    pub rate: String,
    pub percent: String,
    pub base: MoneyValue,
    pub tax: MoneyValue,
}

/// The result of a tax calculation.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TaxResult {
    pub lines: Vec<TaxedLine>,
    pub rates: Vec<RateTotal>,
    pub net: MoneyValue,
    pub tax: MoneyValue,
    pub gross: MoneyValue,
}

fn core_rates(rates: &[TaxRate]) -> Result<Vec<core::tax::TaxRate>> {
    rates
        .iter()
        .map(|r| {
            Ok(core::tax::TaxRate {
                id: r.id.clone(),
                percent: dec(&r.percent)?,
                compound: r.compound,
            })
        })
        .collect()
}

/// Calculates tax.
#[uniffi::export]
pub fn tax_calculate(
    lines: Vec<TaxLine>,
    rates: Vec<TaxRate>,
    policy: TaxPolicy,
) -> Result<TaxResult> {
    let lines = lines
        .iter()
        .map(|l| {
            Ok(core::tax::TaxLine {
                amount: l.amount.core()?,
                rates: l.rates.clone(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let policy = core::tax::TaxPolicy {
        prices: match policy.prices {
            Prices::Exclusive => core::tax::Prices::Exclusive,
            Prices::Inclusive => core::tax::Prices::Inclusive,
        },
        level: match policy.level {
            RoundingLevel::Line => core::tax::RoundingLevel::Line,
            RoundingLevel::Group => core::tax::RoundingLevel::Group,
            RoundingLevel::Total => core::tax::RoundingLevel::Total,
        },
        mode: policy.mode.into(),
    };
    let r = core::tax::calculate(&lines, &core_rates(&rates)?, &policy)?;
    Ok(TaxResult {
        lines: r
            .lines
            .into_iter()
            .map(|l| TaxedLine {
                net: l.net.into(),
                taxes: l
                    .taxes
                    .into_iter()
                    .map(|t| LineTax {
                        rate: t.rate,
                        amount: t.amount.into(),
                    })
                    .collect(),
                tax: l.tax.into(),
                gross: l.gross.into(),
            })
            .collect(),
        rates: r
            .rates
            .into_iter()
            .map(|t| RateTotal {
                rate: t.rate,
                percent: core::format_decimal(t.percent),
                base: t.base.into(),
                tax: t.tax.into(),
            })
            .collect(),
        net: r.net.into(),
        tax: r.tax.into(),
        gross: r.gross.into(),
    })
}

/// The net price whose exclusive gross is exactly `gross`, if one exists.
#[uniffi::export]
pub fn tax_net_for_gross(
    gross: MoneyValue,
    rates: Vec<TaxRate>,
    mode: RoundingMode,
) -> Result<Option<MoneyValue>> {
    Ok(
        core::tax::net_for_gross(&gross.core()?, &core_rates(&rates)?, mode.into())?
            .map(Into::into),
    )
}

// ---------- FX ----------

/// An exchange rate: 1 `base` = `rate` `quote`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ExchangeRate {
    pub base: String,
    pub quote: String,
    /// A decimal string.
    pub rate: String,
}

impl ExchangeRate {
    fn core(&self) -> Result<core::fx::Rate> {
        Ok(core::fx::Rate::new(
            currency(&self.base)?,
            currency(&self.quote)?,
            dec(&self.rate)?,
        )?)
    }
}

impl From<core::fx::Rate> for ExchangeRate {
    fn from(r: core::fx::Rate) -> Self {
        Self {
            base: r.base.code().to_owned(),
            quote: r.quote.code().to_owned(),
            rate: core::format_decimal(r.rate),
        }
    }
}

/// Converts with a rate (either direction), rounded to the target's minor unit, or by `rule`.
#[uniffi::export]
pub fn fx_convert(
    value: MoneyValue,
    rate: ExchangeRate,
    mode: RoundingMode,
    rule: Option<RoundingRule>,
) -> Result<MoneyValue> {
    let r = rate.core()?;
    let m = value.core()?;
    Ok(match rule {
        Some(rule) => r.convert_with(&m, rule.core()?)?,
        None => r.convert(&m, mode.into())?,
    }
    .into())
}

/// The inverse rate to `digits` significant digits.
#[uniffi::export]
pub fn fx_inverse(rate: ExchangeRate, digits: u32, mode: RoundingMode) -> Result<ExchangeRate> {
    Ok(rate.core()?.inverse(digits, mode.into())?.into())
}

/// A rate rounded to `digits` significant digits.
#[uniffi::export]
pub fn fx_round_rate(rate: ExchangeRate, digits: u32, mode: RoundingMode) -> Result<ExchangeRate> {
    Ok(rate.core()?.round_significant(digits, mode.into())?.into())
}

/// The cross rate between the currencies two rates don't share.
#[uniffi::export]
pub fn fx_cross(
    first: ExchangeRate,
    second: ExchangeRate,
    digits: u32,
    mode: RoundingMode,
) -> Result<ExchangeRate> {
    Ok(core::fx::cross(&first.core()?, &second.core()?, digits, mode.into())?.into())
}

/// Converts through the currency two rates share; `intermediate` rounds the amount in it.
#[uniffi::export]
pub fn fx_triangulate(
    value: MoneyValue,
    from_rate: ExchangeRate,
    to_rate: ExchangeRate,
    intermediate: Option<RoundingRule>,
    mode: RoundingMode,
) -> Result<MoneyValue> {
    let intermediate = intermediate.map(|r| r.core()).transpose()?;
    Ok(core::fx::triangulate(
        &value.core()?,
        &from_rate.core()?,
        &to_rate.core()?,
        intermediate,
        mode.into(),
    )?
    .into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(a: &str, c: &str) -> MoneyValue {
        MoneyValue {
            amount: a.into(),
            currency: c.into(),
        }
    }

    #[test]
    fn strings_in_strings_out() {
        assert_eq!(
            money_add(m("0.1", "EUR"), m("0.2", "EUR")).unwrap(),
            m("0.30", "EUR")
        );
        assert_eq!(money_to_minor(m("12.34", "EUR")).unwrap(), 1234);
        assert_eq!(money_from_minor(-5, "JPY".into()).unwrap(), m("-5", "JPY"));
        assert!(matches!(
            money_add(m("1", "EUR"), m("1", "USD")),
            Err(MoneyError::CurrencyMismatch { .. })
        ));
        assert!(matches!(
            money_parse("1,5".into(), "EUR".into()),
            Err(MoneyError::Parse { .. })
        ));
        let parts = allocate_split(m("100.00", "EUR"), 3, None).unwrap();
        assert_eq!(
            parts.iter().map(|p| p.amount.as_str()).collect::<Vec<_>>(),
            ["33.34", "33.33", "33.33"]
        );
        let c = cash_round(m("17.97", "CHF"), Some("CH".into()), None).unwrap();
        assert_eq!(c.total, m("17.95", "CHF"));
        assert_eq!(c.rule.unwrap().verified, "cldr");
        assert!(
            round_decimal(
                "1".into(),
                RoundingRule {
                    places: Some(1),
                    increment: Some("0.5".into()),
                    mode: RoundingMode::HalfUp
                }
            )
            .is_err()
        );
        assert_eq!(currency_info("EUR".into()).unwrap().numeric, Some(978));
        assert!(currencies(true).len() > currencies(false).len());
    }

    #[test]
    fn tax_through_the_boundary() {
        let r = tax_calculate(
            vec![TaxLine {
                amount: m("9.99", "EUR"),
                rates: vec!["v".into()],
            }],
            vec![TaxRate {
                id: "v".into(),
                percent: "20".into(),
                compound: false,
            }],
            TaxPolicy {
                prices: Prices::Inclusive,
                level: RoundingLevel::Line,
                mode: RoundingMode::HalfUp,
            },
        )
        .unwrap();
        assert_eq!(r.tax, m("1.67", "EUR"));
        assert_eq!(r.net, m("8.32", "EUR"));
    }

    #[test]
    fn fx_through_the_boundary() {
        let rate = ExchangeRate {
            base: "EUR".into(),
            quote: "USD".into(),
            rate: "1.0832".into(),
        };
        assert_eq!(
            fx_convert(m("100", "EUR"), rate.clone(), RoundingMode::HalfUp, None).unwrap(),
            m("108.32", "USD")
        );
        assert_eq!(
            fx_inverse(rate, 6, RoundingMode::HalfEven).unwrap().rate,
            "0.923191"
        );
    }
}
