//! Prices in integer stroops, from a table keyed by letters.
//!
//! A buyer sees letters, not bits, so the table is keyed by the letters a
//! match fixes after the version letter ([`vanity::layout::letters`]).
//! Character 1 counts as a full letter although it carries 2 bits only.

use vanity::handover::XLM;

/// `letters:xlm` steps, e.g. `1:1,4:5,6:50`. The price of a match is the step
/// with the most letters not above its own; below the first step the first
/// applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceTable {
    steps: Vec<(u32, i64)>,
}

pub const DEFAULT_TABLE: &str = "1:1,3:2,4:5,5:15,6:60,7:250,8:1000,9:5000,10:20000";

/// A decimal XLM amount (`12`, `0.5`, `3.1234567`) in stroops.
pub fn parse_xlm(text: &str) -> Result<i64, String> {
    let text = text.trim();
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() && frac.is_empty() || frac.len() > 7 {
        return Err(format!("bad XLM amount '{text}'"));
    }
    if !whole.chars().chain(frac.chars()).all(|c| c.is_ascii_digit()) {
        return Err(format!("bad XLM amount '{text}'"));
    }
    let whole: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().map_err(|_| format!("bad XLM amount '{text}'"))?
    };
    let frac_padded = format!("{frac:0<7}");
    let frac: i64 = frac_padded.parse().map_err(|_| format!("bad XLM amount '{text}'"))?;
    whole
        .checked_mul(XLM)
        .and_then(|w| w.checked_add(frac))
        .ok_or_else(|| format!("XLM amount '{text}' too large"))
}

/// Stroops as an XLM string with no trailing zeros: `25`, `25.5`.
pub fn format_xlm(stroops: i64) -> String {
    let (whole, frac) = (stroops / XLM, stroops % XLM);
    if frac == 0 {
        return whole.to_string();
    }
    format!("{whole}.{frac:07}").trim_end_matches('0').to_string()
}

impl PriceTable {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut steps = Vec::new();
        for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (letters, xlm) = part
                .split_once(':')
                .ok_or_else(|| format!("price step '{part}' is not letters:xlm"))?;
            let letters: u32 = letters.trim().parse().map_err(|_| format!("bad letters in '{part}'"))?;
            let price = parse_xlm(xlm)?;
            if price <= 0 {
                return Err(format!("price in '{part}' must be positive"));
            }
            steps.push((letters, price));
        }
        if steps.is_empty() {
            return Err("empty price table".into());
        }
        steps.sort();
        Ok(Self { steps })
    }

    /// The price of a match that fixes `letters` letters.
    pub fn price(&self, letters: u32) -> i64 {
        self.steps
            .iter()
            .rev()
            .find(|(l, _)| *l <= letters)
            .unwrap_or(&self.steps[0])
            .1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xlm_round_trip() {
        for text in ["0", "1", "25", "25.5", "0.0000001", "3.1234567", "100000"] {
            assert_eq!(format_xlm(parse_xlm(text).unwrap()), text);
        }
        assert_eq!(parse_xlm("1.50").unwrap(), 15_000_000);
        assert_eq!(parse_xlm(".5").unwrap(), 5_000_000);
        for bad in ["", ".", "a", "1.12345678", "-1", "1e3", "1,5"] {
            assert!(parse_xlm(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn table_steps() {
        let table = PriceTable::parse("4:5, 6:50,2:1").unwrap();
        assert_eq!(table.price(0), XLM);
        assert_eq!(table.price(2), XLM);
        assert_eq!(table.price(3), XLM);
        assert_eq!(table.price(4), 5 * XLM);
        assert_eq!(table.price(5), 5 * XLM);
        assert_eq!(table.price(6), 50 * XLM);
        assert_eq!(table.price(40), 50 * XLM);
        assert!(PriceTable::parse("").is_err());
        assert!(PriceTable::parse("20").is_err());
        assert!(PriceTable::parse("20:0").is_err());
        assert!(PriceTable::parse(DEFAULT_TABLE).is_ok());
    }

    #[test]
    fn default_table_grows_with_every_letter() {
        let table = PriceTable::parse(DEFAULT_TABLE).unwrap();
        let prices: Vec<i64> = (3..=10).map(|l| table.price(l)).collect();
        assert!(prices.windows(2).all(|p| p[0] < p[1]), "{prices:?}");
        assert_eq!(table.price(5), 15 * XLM);
        assert_eq!(table.price(6), 60 * XLM);
    }
}
