//! VAT contained in a price.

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

    /// The percent without trailing zeros: `20`, `5.5`.
    pub fn text(self) -> String {
        let (whole, frac) = (self.0 / 100, self.0 % 100);
        if frac == 0 {
            whole.to_string()
        } else {
            format!("{whole}.{frac:02}").trim_end_matches('0').to_string()
        }
    }
}

/// A gross `price` split into `(net, vat)`, in stroops or cents. The VAT
/// inside it is `price × rate / (100 + rate)`, rounded half up to the unit,
/// and net is the rest, so the two always add up to the price. A negative
/// price holds no VAT.
pub fn split(price: i64, rate: VatRate) -> (i64, i64) {
    let rate = i128::from(rate.0);
    let (n, d) = (i128::from(price.max(0)) * rate, 10_000 + rate);
    let vat = ((2 * n + d) / (2 * d)) as i64;
    (price - vat, vat)
}
