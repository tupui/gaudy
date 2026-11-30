//! The numbers of a receipt, computed once for the page and the books.

use crate::rate::Rate;
use crate::vat::{VatRate, split};

/// The price split into net and VAT, in stroops and, with a rate, in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// Gross price in stroops, VAT included.
    pub price: i64,
    pub net: i64,
    pub vat: i64,
    pub vat_rate: VatRate,
    /// `None` when no rate was available.
    pub eur: Option<Eur>,
}

/// The EUR side of a receipt, in cents, with the rate behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Eur {
    pub price: i64,
    pub net: i64,
    pub vat: i64,
    /// Carries the rate's source and time.
    pub rate: Rate,
}

impl Receipt {
    /// The gross EUR price is the price at the rate, rounded to the cent. Its
    /// VAT is rounded from that cent amount, and net is derived by
    /// subtraction, so the parts add up to the price.
    pub fn new(price: i64, vat_rate: VatRate, rate: Option<&Rate>) -> Self {
        let (net, vat) = split(price, vat_rate);
        let eur = rate.map(|rate| {
            let price = rate.eur_cents(price);
            let (net, vat) = split(price, vat_rate);
            Eur {
                price,
                net,
                vat,
                rate: *rate,
            }
        });
        Self {
            price,
            net,
            vat,
            vat_rate,
            eur,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amount::XLM;
    use crate::site::SALE;

    /// Worked by hand, at the site's 20% VAT.
    ///
    /// 4 XLM, at 0.139342 USD per XLM and 1.2 USD per EUR (14 decimals each):
    /// - the rate, 0.11611833…, rounds to 0.1161183 EUR per XLM;
    /// - 4 × 0.1161183 = 0.4644732 EUR, so 46 cents;
    /// - VAT is 46 × 20 / 120 = 7.67 cents, so 8, and net 46 − 8 = 38;
    /// - VAT in XLM is 6 666 666.67 stroops, so 6 666 667.
    ///
    /// 10 XLM at Kraken's 0.32237600 EUR: 3.22376 EUR, so 322 cents, with
    /// 53.67 cents of VAT, so 54. Half a cent rounds up: 1.55 XLM at 0.01 EUR
    /// is 1.55 cents, so 2, and 1.4999999 XLM is 1.
    #[test]
    fn receipts_worked_by_hand() {
        let rate = Rate::from_reflector(13_934_200_000_000, 120_000_000_000_000, 0).unwrap();
        assert_eq!(rate.text(), "0.1161183");
        let sale = Receipt::new(4 * XLM, SALE.vat_rate, Some(&rate));
        assert_eq!((sale.net, sale.vat), (33_333_333, 6_666_667));
        let eur = sale.eur.unwrap();
        assert_eq!((eur.price, eur.net, eur.vat), (46, 38, 8));

        let rate = Rate::from_kraken("0.32237600", 0).unwrap();
        let eur = Receipt::new(10 * XLM, SALE.vat_rate, Some(&rate)).eur.unwrap();
        assert_eq!((eur.price, eur.net, eur.vat), (322, 268, 54));
        let cent = Rate::from_kraken("0.01", 0).unwrap();
        assert_eq!((cent.eur_cents(15_500_000), cent.eur_cents(14_999_999)), (2, 1));

        // Never a rate from a price that is none.
        for bad in ["", "abc", "0", "-1", "5000"] {
            assert!(Rate::from_kraken(bad, 0).is_err(), "{bad}");
        }
    }
}
