//! The one place a price is computed.
//!
//! `price = min(cap, step(letters) × top × tier)`, in integer stroops:
//! - `letters` is what a match fixes after the kind letter
//!   ([`crate::layout::letters`]); the step is the table's entry with the most
//!   letters not above it. Below the first entry the first applies, and beyond
//!   the last a match costs the cap;
//! - `top` applies when the match fixes character 1, right after the kind
//!   letter (`GALAXY…`, `GDEGEN…`);
//! - `tier` is the word's ([`Tier`]); custom strings are plain.
//!
//! An address costs its priciest span ([`crate::grind::Target`]), so nothing
//! it shows is ever sold below its price. The values come from
//! `config/gaudy.toml` ([`crate::site::PRICES`]).

use crate::words::Tier;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prices {
    /// `(letters, stroops)`, by letters ascending.
    pub steps: &'static [(u32, i64)],
    /// The most any address costs, in stroops.
    pub cap: i64,
    /// The premium for a match from the top, in thousandths.
    pub top: u32,
    /// The multiplier of each tier, in thousandths, by [`Tier`] order.
    pub tiers: [u32; 3],
}

impl Prices {
    /// The price in stroops of a match fixing `letters` letters.
    pub fn price(&self, letters: u32, top: bool, tier: Tier) -> i64 {
        let Some(&(last, _)) = self.steps.last() else {
            return self.cap;
        };
        if letters > last {
            return self.cap;
        }
        let step = self
            .steps
            .iter()
            .rev()
            .find(|(l, _)| *l <= letters)
            .unwrap_or(&self.steps[0])
            .1;
        let top = if top { self.top } else { 1000 };
        let price = i128::from(step) * i128::from(self.tiers[tier as usize]) * i128::from(top) / 1_000_000;
        price.min(i128::from(self.cap)) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amount::XLM;
    use crate::site::PRICES;

    /// The table the owner signed off, with `cap = 50` (config/gaudy.toml).
    #[test]
    fn the_price_table() {
        use Tier::*;
        let rows = [
            (4, [2.0, 4.0, 3.0, 6.0, 6.0, 12.0]),
            (5, [4.0, 8.0, 6.0, 12.0, 12.0, 24.0]),
            (6, [8.0, 16.0, 12.0, 24.0, 24.0, 48.0]),
            (7, [16.0, 32.0, 24.0, 48.0, 48.0, 50.0]),
            (8, [32.0, 50.0, 48.0, 50.0, 50.0, 50.0]),
        ];
        for (letters, xlm) in rows {
            let got = [
                PRICES.price(letters, false, Plain),
                PRICES.price(letters, true, Plain),
                PRICES.price(letters, false, Cool),
                PRICES.price(letters, true, Cool),
                PRICES.price(letters, false, Legendary),
                PRICES.price(letters, true, Legendary),
            ];
            let want = xlm.map(|x| (x * XLM as f64) as i64);
            assert_eq!(got, want, "{letters} letters");
        }
        // Short hunts cost the first step; long ones the cap.
        assert_eq!(PRICES.price(1, false, Plain), 2 * XLM);
        assert_eq!(PRICES.price(3, true, Plain), 4 * XLM);
        assert_eq!(PRICES.price(9, false, Plain), 50 * XLM);
        assert_eq!(PRICES.price(30, true, Legendary), 50 * XLM);
    }
}
