//! Errors. Every operation is exact or fails with one of these; none panics.

/// Why a money operation failed. [`code`](Self::code) is stable and machine-readable.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Text that should be a decimal amount isn't one.
    #[error("not a decimal amount: {reason}")]
    Parse {
        /// What's wrong.
        reason: String,
    },
    /// No ISO 4217 currency has this code.
    #[error("unknown currency {0:?}")]
    UnknownCurrency(String),
    /// The operation needs one currency and got two.
    #[error("currency mismatch: {left} and {right}")]
    CurrencyMismatch {
        /// The first currency.
        left: String,
        /// The second currency.
        right: String,
    },
    /// The result is larger than a decimal can hold (about ±7.9 × 10^28).
    #[error("the result is too large")]
    Overflow,
    /// The result needs more than 28 decimal places, so it can't be held exactly. Round it
    /// explicitly instead.
    #[error("the result needs more than 28 decimal places: round it explicitly")]
    Precision,
    /// Division by zero.
    #[error("division by zero")]
    DivisionByZero,
    /// The currency has no minor unit (gold, SDR, the testing code), so an explicit number of
    /// decimal places or increment is needed.
    #[error("{0} has no minor unit: give the number of decimal places")]
    NoMinorUnit(String),
    /// An argument is out of range or malformed.
    #[error("{0}")]
    InvalidArgument(String),
}

impl Error {
    /// The stable, machine-readable code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Parse { .. } => "parse",
            Self::UnknownCurrency(_) => "unknown_currency",
            Self::CurrencyMismatch { .. } => "currency_mismatch",
            Self::Overflow => "overflow",
            Self::Precision => "precision",
            Self::DivisionByZero => "division_by_zero",
            Self::NoMinorUnit(_) => "no_minor_unit",
            Self::InvalidArgument(_) => "invalid_argument",
        }
    }

    /// What to do about it: one sentence, stable per code.
    #[must_use]
    pub const fn fix(&self) -> &'static str {
        Self::fix_for(self.code())
    }

    /// The fix for a code (empty for an unknown code).
    #[must_use]
    pub const fn fix_for(code: &str) -> &'static str {
        match code.as_bytes() {
            b"parse" => {
                "Pass plain decimal text: digits, one optional '.', an optional sign or exponent; no spaces, separators or floats."
            }
            b"unknown_currency" => {
                "Use an ISO 4217 code in upper case (EUR), or a numeric code; `currencies` lists them."
            }
            b"currency_mismatch" => {
                "Convert one amount first (fx), or keep the amounts apart: Money never mixes currencies."
            }
            b"overflow" => "Keep amounts within about ±7.9 × 10^28, or work in larger units.",
            b"precision" => {
                "Round explicitly (round, mulDiv or div with a rounding rule) before the result needs more than 28 places."
            }
            b"division_by_zero" => "Check the divisor, ratio sum or rate before dividing.",
            b"no_minor_unit" => {
                "Give decimal places or an increment explicitly: this currency (XAU, XDR, XTS, XXX) has no minor unit."
            }
            b"invalid_argument" => "Read the message: it names the argument and its allowed range.",
            _ => "",
        }
    }

    /// What causes a code: one stable sentence (empty for an unknown code).
    #[must_use]
    pub const fn cause_for(code: &str) -> &'static str {
        match code.as_bytes() {
            b"parse" => {
                "Text that should be a decimal isn't one: separators, spaces, NaN, hex, or more than 28 places."
            }
            b"unknown_currency" => "No ISO 4217 currency, current or historic, has the code.",
            b"currency_mismatch" => "An operation that needs one currency got amounts in two.",
            b"overflow" => "The result exceeds about ±7.9 × 10^28, the largest decimal held.",
            b"precision" => {
                "The result needs more than 28 decimal places, or isn't a whole number of minor units where one is needed."
            }
            b"division_by_zero" => "A divisor, a sum of ratios or weights, or a rate is zero.",
            b"no_minor_unit" => {
                "Rounding to the minor unit of a currency without one (XAU, XDR, XTS, XXX)."
            }
            b"invalid_argument" => {
                "An argument is out of range or malformed: the message names it."
            }
            _ => "",
        }
    }

    /// Every code, for documentation and bindings.
    pub const CODES: [&'static str; 8] = [
        "parse",
        "unknown_currency",
        "currency_mismatch",
        "overflow",
        "precision",
        "division_by_zero",
        "no_minor_unit",
        "invalid_argument",
    ];
}

/// A money result.
pub type Result<T, E = Error> = std::result::Result<T, E>;
