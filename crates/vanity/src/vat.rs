//! VAT contained in a price.

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VatError {
    #[error("VAT rate '{0}' is not a percent such as 20 or 5.5")]
    Bad(String),
    #[error("VAT rate '{0}' is above 100")]
    TooHigh(String),
}

/// A VAT rate in hundredths of a percent: `20` is 2000. Prices contain it, as
/// consumer prices do; it is never added on top. Zero is a valid rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VatRate(u32);

impl VatRate {
    /// A rate in hundredths of a percent, for the compiled config
    /// ([`crate::site`]); `build.rs` has checked it.
    pub const fn from_hundredths(hundredths: u32) -> Self {
        assert!(hundredths <= 10_000, "VAT above 100%");
        Self(hundredths)
    }

    /// A percent from 0 to 100 with at most two decimals: `20`, `5.5`, `0`.
    pub fn parse(text: &str) -> Result<Self, VatError> {
        let text = text.trim();
        let bad = || VatError::Bad(text.to_string());
        let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
        if whole.is_empty() || frac.len() > 2 || !whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
            return Err(bad());
        }
        let whole: u32 = whole.parse().map_err(|_| bad())?;
        let frac: u32 = format!("{frac:0<2}").parse().map_err(|_| bad())?;
        let hundredths = whole
            .checked_mul(100)
            .and_then(|w| w.checked_add(frac))
            .ok_or_else(bad)?;
        if hundredths > 10_000 {
            return Err(VatError::TooHigh(text.to_string()));
        }
        Ok(Self(hundredths))
    }

    /// The percent without trailing zeros: `20`, `5.5`.
    pub fn text(self) -> String {
        let (whole, frac) = (self.0 / 100, self.0 % 100);
        if frac == 0 {
            whole.to_string()
        } else {
            format!("{whole}.{frac:02}").trim_end_matches('0').to_string()
        }
    }

    /// The VAT inside a gross `amount` (stroops or cents):
    /// `amount × rate / (100 + rate)`, rounded half up to the unit. A negative
    /// amount holds none.
    pub fn contained(self, amount: i64) -> i64 {
        let rate = i128::from(self.0);
        let (n, d) = (i128::from(amount.max(0)) * rate, 10_000 + rate);
        ((2 * n + d) / (2 * d)) as i64
    }
}

/// A gross `price` split into `(net, vat)`, in stroops or cents. VAT is
/// rounded half up to the unit and net is the rest, so the two always add up
/// to the price.
pub fn split(price: i64, rate: VatRate) -> (i64, i64) {
    let vat = rate.contained(price);
    (price - vat, vat)
}
