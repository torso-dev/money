//! ISO 4217 currencies: codes, numeric codes, minor units and historic currencies, from a pinned
//! table (see [`data`](crate::data)).

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::data::{BY_NUMERIC, CURRENCIES};
use crate::error::{Error, Result};

/// One row of the currency table.
#[derive(Debug, PartialEq, Eq)]
pub struct CurrencyInfo {
    /// The alphabetic code: `EUR`.
    pub code: &'static str,
    /// The numeric code: 978. Some withdrawn fund codes have none.
    pub numeric: Option<u16>,
    /// The English name ISO 4217 gives.
    pub name: &'static str,
    /// Decimal places of the minor unit: 2 for EUR, 0 for JPY, 3 for BHD. `None` where ISO says
    /// "N.A." (XAU, XDR, XTS, XXX).
    pub minor_units: Option<u8>,
    /// Whether `minor_units` comes from CLDR rather than ISO: true for historic currencies, which
    /// ISO 4217's Table A.3 lists without one.
    pub minor_units_from_cldr: bool,
    /// When ISO withdrew it (`YYYY-MM` or `YYYY`), or `None` for a current currency.
    pub withdrawn: Option<&'static str>,
    /// ISO 3166 regions (and CLDR's `EU`, `EA`) where it's legal tender today, from CLDR.
    pub regions: &'static [&'static str],
}

/// An ISO 4217 currency. Cheap to copy: a reference into the pinned table.
///
/// Parse one with [`Currency::from_code`] (or `"EUR".parse()`), or look one up by number with
/// [`Currency::from_numeric`]. Historic currencies parse too; [`is_historic`](Self::is_historic)
/// tells them apart.
#[derive(Clone, Copy)]
pub struct Currency(&'static CurrencyInfo);

impl Currency {
    /// The currency with this alphabetic code (exactly three upper-case letters).
    pub fn from_code(code: &str) -> Result<Self> {
        CURRENCIES
            .binary_search_by(|c| c.code.cmp(code))
            .map(|i| Self(&CURRENCIES[i]))
            .map_err(|_| Error::UnknownCurrency(code.to_owned()))
    }

    /// The currency with this numeric code. A number ISO has reused (532 was ANG and is XCG)
    /// finds the current currency.
    pub fn from_numeric(numeric: u16) -> Result<Self> {
        let i = BY_NUMERIC.partition_point(|&(n, _)| n < numeric);
        match BY_NUMERIC.get(i) {
            Some(&(n, idx)) if n == numeric => Ok(Self(&CURRENCIES[usize::from(idx)])),
            _ => Err(Error::UnknownCurrency(format!("{numeric:03}"))),
        }
    }

    /// Every currency in the table, current and historic, by code.
    pub fn all() -> impl ExactSizeIterator<Item = Self> {
        CURRENCIES.iter().map(Self)
    }

    /// The current currencies, by code.
    pub fn current() -> impl Iterator<Item = Self> {
        Self::all().filter(|c| !c.is_historic())
    }

    /// The currencies legal tender in `region` (ISO 3166 alpha-2) today.
    pub fn for_region(region: &str) -> impl Iterator<Item = Self> + '_ {
        Self::current().filter(move |c| c.0.regions.contains(&region))
    }

    /// The table row.
    #[must_use]
    pub const fn info(self) -> &'static CurrencyInfo {
        self.0
    }

    /// `EUR`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        self.0.code
    }

    /// 978.
    #[must_use]
    pub const fn numeric(self) -> Option<u16> {
        self.0.numeric
    }

    /// The English ISO name: `Euro`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0.name
    }

    /// Decimal places of the minor unit, or `None` for currencies without one.
    #[must_use]
    pub const fn minor_units(self) -> Option<u8> {
        self.0.minor_units
    }

    /// Decimal places of the minor unit, or [`Error::NoMinorUnit`].
    pub fn minor_units_or_err(self) -> Result<u32> {
        self.0
            .minor_units
            .map(u32::from)
            .ok_or_else(|| Error::NoMinorUnit(self.0.code.to_owned()))
    }

    /// The minor unit as an amount: `0.01` for EUR, `1` for JPY, `0.001` for BHD.
    pub fn minor_unit(self) -> Result<Decimal> {
        Ok(Decimal::new(1, self.minor_units_or_err()?))
    }

    /// Whether ISO has withdrawn it.
    #[must_use]
    pub const fn is_historic(self) -> bool {
        self.0.withdrawn.is_some()
    }

    /// When ISO withdrew it.
    #[must_use]
    pub const fn withdrawn(self) -> Option<&'static str> {
        self.0.withdrawn
    }

    /// Where it's legal tender today.
    #[must_use]
    pub const fn regions(self) -> &'static [&'static str] {
        self.0.regions
    }
}

impl PartialEq for Currency {
    fn eq(&self, other: &Self) -> bool {
        self.0.code == other.0.code
    }
}
impl Eq for Currency {}
impl Hash for Currency {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.code.hash(state);
    }
}
impl PartialOrd for Currency {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Currency {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.code.cmp(other.0.code)
    }
}

impl fmt::Debug for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Currency({})", self.0.code)
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.code)
    }
}

impl FromStr for Currency {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self> {
        Self::from_code(s)
    }
}

impl Serialize for Currency {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.0.code)
    }
}

impl<'de> Deserialize<'de> for Currency {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = <std::borrow::Cow<'de, str>>::deserialize(d)?;
        Self::from_code(&s).map_err(serde::de::Error::custom)
    }
}
