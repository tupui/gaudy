//! The EUR value of XLM, as an exact fixed-point rate.

use thiserror::Error;

use crate::amount::XLM;

/// The rate is a whole number of 10^-14 EUR per XLM.
///
/// Reflector prices carry 14 decimals and Kraken's XLMEUR trade price at most
/// 8, so every Kraken price is stored exactly, with no float anywhere. A
/// Reflector rate is a quotient of two prices; it is rounded half up to 7
/// decimals and stored at this scale, so a sale can be re-checked by hand
/// from the seven decimals printed on it.
pub const SCALE: i128 = 100_000_000_000_000;
/// Decimals of the rate a Reflector quotient is rounded to.
const REFLECTOR_DECIMALS: u32 = 7;
/// Rates above 1000 EUR per XLM are refused, which keeps `eur_cents` inside i128.
const MAX_UNITS: i128 = 1000 * SCALE;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RateError {
    #[error("not a price: '{0}'")]
    Bad(String),
    #[error("rate is zero, negative or out of range")]
    OutOfRange,
}

/// Where a rate came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateSource {
    Reflector,
    Kraken,
}

/// EUR per XLM, with the oracle or trade time it was read at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    units: i128,
    timestamp: u64,
    source: RateSource,
}

impl Rate {
    /// XLM/EUR from two Reflector prices in USD, with the same decimals:
    /// `xlm_usd / eur_usd`, rounded half up to 7 decimals (the decimals cancel).
    /// `timestamp` is Unix seconds, the older of the two records.
    pub fn from_reflector(xlm_usd: i128, eur_usd: i128, timestamp: u64) -> Result<Self, RateError> {
        if xlm_usd <= 0 || eur_usd <= 0 {
            return Err(RateError::OutOfRange);
        }
        let step = 10_i128.pow(REFLECTOR_DECIMALS);
        let seven = div_round(xlm_usd.checked_mul(step).ok_or(RateError::OutOfRange)?, eur_usd);
        Self::new(seven * (SCALE / step), timestamp, RateSource::Reflector)
    }

    /// XLM/EUR from Kraken's trade price string, such as `0.32237600`: digits
    /// with an optional point and at most 14 decimals.
    pub fn from_kraken(price: &str, timestamp: u64) -> Result<Self, RateError> {
        let text = price.trim();
        let bad = || RateError::Bad(text.to_string());
        let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
        if whole.is_empty() || frac.len() > 14 || !whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
            return Err(bad());
        }
        let whole: i128 = whole.parse().map_err(|_| RateError::OutOfRange)?;
        let frac: i128 = format!("{frac:0<14}").parse().map_err(|_| bad())?;
        let units = whole.checked_mul(SCALE).and_then(|w| w.checked_add(frac));
        Self::new(units.ok_or(RateError::OutOfRange)?, timestamp, RateSource::Kraken)
    }

    fn new(units: i128, timestamp: u64, source: RateSource) -> Result<Self, RateError> {
        if units <= 0 || units > MAX_UNITS {
            return Err(RateError::OutOfRange);
        }
        Ok(Self {
            units,
            timestamp,
            source,
        })
    }

    /// EUR per XLM as decimal text without trailing zeros: `0.1161183`.
    pub fn text(&self) -> String {
        let (whole, frac) = (self.units / SCALE, self.units % SCALE);
        let text = format!("{whole}.{frac:014}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }

    /// EUR per XLM in units of 10^-14.
    pub fn units(&self) -> i128 {
        self.units
    }

    /// Unix seconds the rate was read at.
    pub fn timestamp(&self) -> u64 {
        self.timestamp
    }

    pub fn source(&self) -> RateSource {
        self.source
    }

    /// `stroops` in EUR cents, rounded half up: 0.5 cent is 1 cent. A negative
    /// amount is worth none.
    pub fn eur_cents(&self, stroops: i64) -> i64 {
        // stroops × units × 100 stays below 2^127 since units <= 1000 × SCALE.
        let n = i128::from(stroops.max(0)) * self.units * 100;
        div_round(n, i128::from(XLM) * SCALE) as i64
    }
}

/// `n / d` rounded half up, for `n >= 0` and `d > 0`.
fn div_round(n: i128, d: i128) -> i128 {
    (2 * n + d) / (2 * d)
}
