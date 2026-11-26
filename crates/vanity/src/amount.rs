//! XLM amounts in integer stroops, and their decimal text.

use thiserror::Error;

/// One XLM in stroops.
pub const XLM: i64 = 10_000_000;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AmountError {
    #[error("not an XLM amount: '{0}'")]
    Bad(String),
    #[error("XLM amount too large: '{0}'")]
    TooLarge(String),
}

/// A decimal XLM amount (`12`, `0.5`, `3.1234567`) in stroops. At most 7
/// decimals, digits only.
pub fn parse_xlm(text: &str) -> Result<i64, AmountError> {
    let text = text.trim();
    let bad = || AmountError::Bad(text.to_string());
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() && frac.is_empty() || frac.len() > 7 {
        return Err(bad());
    }
    if !whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
        return Err(bad());
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| AmountError::TooLarge(text.to_string()))?
    };
    let frac: i64 = format!("{frac:0<7}").parse().map_err(|_| bad())?;
    whole
        .checked_mul(XLM)
        .and_then(|w| w.checked_add(frac))
        .ok_or_else(|| AmountError::TooLarge(text.to_string()))
}

/// Stroops as an XLM string with no trailing zeros: `25`, `25.5`.
pub fn format_xlm(stroops: i64) -> String {
    let (whole, frac) = (stroops / XLM, stroops % XLM);
    if frac == 0 {
        return whole.to_string();
    }
    format!("{whole}.{frac:07}").trim_end_matches('0').to_string()
}
