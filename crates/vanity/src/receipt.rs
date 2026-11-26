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
    /// VAT is rounded from that cent amount, as the server books it, and net
    /// is derived by subtraction, so the parts add up to the price.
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
    use crate::amount::{XLM, format_xlm, parse_xlm};
    use crate::rate::RateSource;

    fn vat(text: &str) -> VatRate {
        VatRate::parse(text).unwrap()
    }

    #[test]
    fn xlm_text_round_trips_and_rejects() {
        for text in ["0", "1", "25", "25.5", "0.0000001", "3.1234567", "100000"] {
            assert_eq!(format_xlm(parse_xlm(text).unwrap()), text);
        }
        assert_eq!(parse_xlm("1.50").unwrap(), 15_000_000);
        assert_eq!(parse_xlm(".5").unwrap(), 5_000_000);
        for bad in ["", ".", "a", "1.12345678", "-1", "1e3", "1,5", "999999999999"] {
            assert!(parse_xlm(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_parts_add_up_to_the_price() {
        let rate = Rate::from_kraken("0.32237600", 0).unwrap();
        for price in [0, 1, 3, 4 * XLM, 25 * XLM + 7, 5_000_000, 20_000 * XLM] {
            for rate_text in ["0", "5.5", "10", "20", "100"] {
                let r = Receipt::new(price, vat(rate_text), Some(&rate));
                assert_eq!(r.net + r.vat, r.price, "{price} at {rate_text}%");
                let eur = r.eur.unwrap();
                assert_eq!(eur.net + eur.vat, eur.price, "{price} at {rate_text}%, EUR");
                if rate_text == "0" {
                    assert_eq!((r.vat, eur.vat), (0, 0));
                }
            }
        }
    }

    /// 4 XLM at 20% VAT, with XLM at 0.139342 USD and EUR at 1.2 USD, both
    /// with 14 decimals:
    /// - rate: 0.139342 / 1.2 = 0.11611833.. rounds to 0.1161183 EUR/XLM;
    /// - gross: 4 × 0.1161183 = 0.4644732 EUR, so 46 cents;
    /// - VAT: 46 × 20 / 120 = 7.67 cents, so 8; net 46 − 8 = 38;
    /// - VAT in XLM: 40 000 000 × 20 / 120 = 6 666 666.67 stroops, so
    ///   6 666 667 (0.6666667 XLM); net 33 333 333.
    #[test]
    fn a_reflector_sale() {
        let rate = Rate::from_reflector(13_934_200_000_000, 120_000_000_000_000, 14, 1_700_000_000).unwrap();
        assert_eq!(rate.units(), 11_611_830_000_000);
        assert_eq!(
            (rate.source(), rate.timestamp()),
            (RateSource::Reflector, 1_700_000_000)
        );
        let r = Receipt::new(4 * XLM, vat("20"), Some(&rate));
        assert_eq!((r.net, r.vat), (33_333_333, 6_666_667));
        let eur = r.eur.unwrap();
        assert_eq!((eur.price, eur.net, eur.vat), (46, 38, 8));
    }

    /// 10 XLM at 20% VAT, Kraken at 0.32237600 EUR/XLM:
    /// - gross: 10 × 0.322376 = 3.22376 EUR, so 322 cents;
    /// - VAT: 322 × 20 / 120 = 53.67 cents, so 54; net 322 − 54 = 268;
    /// - half up: 1.55 XLM at 0.01 EUR/XLM is 0.0155 EUR, so 2 cents.
    #[test]
    fn a_kraken_sale() {
        let rate = Rate::from_kraken("0.32237600", 1_700_000_000).unwrap();
        assert_eq!(rate.units(), 32_237_600_000_000);
        assert_eq!(rate.source(), RateSource::Kraken);
        let eur = Receipt::new(10 * XLM, vat("20"), Some(&rate)).eur.unwrap();
        assert_eq!((eur.price, eur.net, eur.vat), (322, 268, 54));
        let cent = Rate::from_kraken("0.01", 0).unwrap();
        assert_eq!(cent.eur_cents(15_500_000), 2);
        assert_eq!(cent.eur_cents(14_999_999), 1);
        for bad in ["", "abc", "0", "0.123456789012345", "-1", "5000"] {
            assert!(Rate::from_kraken(bad, 0).is_err(), "{bad}");
        }
        assert!(Receipt::new(XLM, vat("20"), None).eur.is_none());
    }
}
