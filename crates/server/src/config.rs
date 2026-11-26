//! Settings from the environment. The server holds no long-lived secret.

use std::path::PathBuf;

use crate::pricing::{DEFAULT_TABLE, PriceTable, parse_xlm};

pub const TESTNET_PASSPHRASE: &str = "Test SDF Network ; September 2015";
pub const MAINNET_PASSPHRASE: &str = "Public Global Stellar Network ; September 2015";

/// Reflector's Pulse oracles, both quoted in USD: XLM from the external CEX &
/// DEX feed, EUR from the foreign exchange feed. Listed at
/// <https://developers.stellar.org/docs/data/oracles/oracle-providers>.
pub const ORACLE_XLM_TESTNET: &str = "CCYOZJCOPG34LLQQ7N24YXBM7LL62R7ONMZ3G6WZAAYPB5OYKOMJRN63";
pub const ORACLE_FX_TESTNET: &str = "CCSSOHTBL3LEWUCBBEB5NJFC2OKFRC74OWEIJIZLRJBGAAU4VMU5NV4W";
pub const ORACLE_XLM_MAINNET: &str = "CAFJZQWSED6YAWZU3GWRTOCNPPCGBN32L7QV43XX5LZLFTK6JLN34DLN";
pub const ORACLE_FX_MAINNET: &str = "CBKGPWGKSKZF52CFHMTRR23TBWTPMRDIYZ4O2P5VS65BMHYH4DXMCJZC";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Network {
    Testnet,
    Mainnet,
}

impl Network {
    pub fn name(self) -> &'static str {
        match self {
            Network::Testnet => "testnet",
            Network::Mainnet => "mainnet",
        }
    }
}

/// A price multiplier such as `2` or `1.5`, in thousandths; at least 1.
fn parse_premium(text: &str) -> Result<i64, String> {
    let value: f64 = text
        .trim()
        .parse()
        .map_err(|_| format!("ANCHOR_PREMIUM '{text}' is not a number"))?;
    if !(1.0..=1000.0).contains(&value) {
        return Err(format!("ANCHOR_PREMIUM '{text}' must be between 1 and 1000"));
    }
    Ok((value * 1000.0).round() as i64)
}

/// The two oracles behind the EUR value of a sale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oracles {
    /// `ORACLE_XLM`: quotes `XLM`.
    pub xlm: [u8; 32],
    /// `ORACLE_FX`: quotes `EUR`, in the same base as `xlm`.
    pub fx: [u8; 32],
}

fn contract_id(name: &str, text: &str) -> Result<[u8; 32], String> {
    stellar_strkey::Contract::from_string(text)
        .map(|c| c.0)
        .map_err(|_| format!("{name} must be a C... contract id"))
}

/// A VAT rate in hundredths of a percent: `20` is 2000. Our prices contain it,
/// as consumer prices do; it is never added on top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VatRate(u32);

impl VatRate {
    /// A percent from 0 to 100 with at most two decimals: `20`, `5.5`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let bad = || format!("VAT_RATE '{text}' is not a percent such as 20 or 5.5");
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
            return Err(format!("VAT_RATE '{text}' is above 100"));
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

    /// The VAT inside a gross `amount` in stroops or cents:
    /// `amount × rate / (100 + rate)`, rounded half up to the unit.
    pub fn contained(self, amount: i64) -> i64 {
        let rate = i128::from(self.0);
        let (n, d) = (i128::from(amount.max(0)) * rate, 10_000 + rate);
        ((2 * n + d) / (2 * d)) as i64
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Seller {
    pub name: Option<String>,
    pub address: Option<String>,
    pub vat_id: Option<String>,
    pub email: Option<String>,
}

pub struct Config {
    pub network: Network,
    pub passphrase: String,
    pub rpc_urls: Vec<String>,
    /// `PAY_TO`: the plain `G` address that receives payments.
    pub pay_to: [u8; 32],
    pub port: u16,
    pub threads: usize,
    pub explorer: String,
    pub word_files: Vec<PathBuf>,
    pub min_word_len: usize,
    pub min_score: u32,
    /// Feed bar for words that start from the first character.
    pub min_score_anchored: u32,
    /// Price multiplier, in thousandths, for a match that reads from the top.
    pub anchor_premium_permille: i64,
    pub hold_secs: u64,
    pub fee_per_op: u32,
    pub margin: i64,
    pub hunt_eta_cap_secs: u64,
    pub prices: PriceTable,
    /// The seller printed on receipts: `SELLER_NAME`, `SELLER_ADDRESS`,
    /// `SELLER_VAT_ID`, `SELLER_EMAIL`. Lines left unset are left out.
    pub seller: Seller,
    /// Where the EUR value of a sale comes from; `None` with `ORACLE=off`.
    pub oracle: Option<Oracles>,
    /// `VAT_RATE`, contained in every price; `None` with `VAT_RATE=0`.
    pub vat: Option<VatRate>,
    pub db_path: PathBuf,
    pub incidents_path: PathBuf,
    pub web_dir: PathBuf,
}

impl Config {
    /// `get` reads a variable.
    pub fn build(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let var = |k: &str| get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let network = match var("NETWORK").as_deref().unwrap_or("testnet") {
            "testnet" => Network::Testnet,
            "mainnet" => Network::Mainnet,
            other => return Err(format!("NETWORK must be testnet or mainnet, not '{other}'")),
        };
        let passphrase = var("NETWORK_PASSPHRASE").unwrap_or_else(|| {
            match network {
                Network::Testnet => TESTNET_PASSPHRASE,
                Network::Mainnet => MAINNET_PASSPHRASE,
            }
            .to_string()
        });
        let rpc_urls: Vec<String> = match var("RPC_URLS") {
            Some(list) => list
                .split(',')
                .map(|u| u.trim().trim_end_matches('/').to_string())
                .filter(|u| !u.is_empty())
                .collect(),
            None if network == Network::Testnet => {
                vec!["https://soroban-testnet.stellar.org".into()]
            }
            None => return Err("RPC_URLS is required on mainnet".into()),
        };
        if rpc_urls.is_empty() {
            return Err("RPC_URLS is empty".into());
        }
        let num = |k: &str, default: u64| -> Result<u64, String> {
            var(k).map_or(Ok(default), |v| v.parse().map_err(|_| format!("{k} must be a number")))
        };
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        let threads = num("THREADS", cores.saturating_sub(2).max(1) as u64)? as usize;
        let explorer = var("EXPLORER").unwrap_or_else(|| {
            match network {
                Network::Testnet => "https://stellar.expert/explorer/testnet",
                Network::Mainnet => "https://stellar.expert/explorer/public",
            }
            .to_string()
        });
        let pay_to = match vanity::layout::decode(&var("PAY_TO").ok_or("PAY_TO is not set")?) {
            Some((vanity::layout::Kind::Account, key)) => key,
            _ => return Err("PAY_TO must be a plain G... address".into()),
        };
        // The old table was keyed by bits: read as letters it would sell
        // everything at its top price, so it is refused rather than guessed.
        if var("PRICE_TABLE").is_some() {
            return Err("PRICE_TABLE (bits:XLM) is replaced by PRICE_BY_LETTERS (letters:XLM): \
                        divide each bits key by 5, e.g. 25:15 becomes 5:15"
                .into());
        }
        let oracle = match var("ORACLE").as_deref() {
            Some("off") => None,
            None | Some("on") => {
                let (xlm, fx) = match network {
                    Network::Testnet => (ORACLE_XLM_TESTNET, ORACLE_FX_TESTNET),
                    Network::Mainnet => (ORACLE_XLM_MAINNET, ORACLE_FX_MAINNET),
                };
                Some(Oracles {
                    xlm: contract_id("ORACLE_XLM", &var("ORACLE_XLM").unwrap_or_else(|| xlm.into()))?,
                    fx: contract_id("ORACLE_FX", &var("ORACLE_FX").unwrap_or_else(|| fx.into()))?,
                })
            }
            Some(other) => return Err(format!("ORACLE must be on or off, not '{other}'")),
        };
        Ok(Self {
            network,
            passphrase,
            rpc_urls,
            pay_to,
            port: num("PORT", 8080)? as u16,
            threads: threads.max(1),
            explorer: explorer.trim_end_matches('/').to_string(),
            word_files: var("WORD_FILES")
                .map(|l| {
                    l.split(',')
                        .map(|p| PathBuf::from(p.trim()))
                        .filter(|p| !p.as_os_str().is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            min_word_len: num("MIN_WORD_LEN", 5)? as usize,
            min_score: num("MIN_SCORE", 30)? as u32,
            min_score_anchored: num("MIN_SCORE_ANCHORED", 22)? as u32,
            anchor_premium_permille: parse_premium(&var("ANCHOR_PREMIUM").unwrap_or_else(|| "2".into()))?,
            hold_secs: num("HOLD_SECS", 120)?,
            fee_per_op: num("FEE_PER_OP", 10_000)? as u32,
            margin: parse_xlm(&var("STARTING_BALANCE_MARGIN").unwrap_or_else(|| "1".into()))?,
            hunt_eta_cap_secs: num("HUNT_ETA_CAP_SECS", 600)?,
            prices: PriceTable::parse(&var("PRICE_BY_LETTERS").unwrap_or_else(|| DEFAULT_TABLE.into()))?,
            seller: Seller {
                name: var("SELLER_NAME"),
                address: var("SELLER_ADDRESS"),
                vat_id: var("SELLER_VAT_ID"),
                email: var("SELLER_EMAIL"),
            },
            oracle,
            vat: Some(VatRate::parse(&var("VAT_RATE").unwrap_or_else(|| "20".into()))?).filter(|v| v.0 > 0),
            db_path: var("DB_PATH").unwrap_or_else(|| "vanity.sqlite".into()).into(),
            incidents_path: var("INCIDENTS_PATH").unwrap_or_else(|| "incidents.jsonl".into()).into(),
            web_dir: var("WEB_DIR").unwrap_or_else(|| "web".into()).into(),
        })
    }

    /// Reads `.env` (which never overrides the process environment) and builds.
    pub fn from_env() -> Result<Self, String> {
        let _ = dotenvy::dotenv();
        Self::build(|k| std::env::var(k).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k| map.get(k).cloned()
    }

    fn payee() -> String {
        stellar_strkey::ed25519::PublicKey([7u8; 32])
            .to_string()
            .as_str()
            .to_owned()
    }

    #[test]
    fn defaults_on_testnet() {
        let g = payee();
        let c = Config::build(env(&[("PAY_TO", g.as_str())])).unwrap();
        assert_eq!(c.network, Network::Testnet);
        assert_eq!(c.passphrase, TESTNET_PASSPHRASE);
        assert_eq!(c.hold_secs, 120);
        assert_eq!(c.margin, 10_000_000);
        assert_eq!(c.pay_to, [7u8; 32]);
        assert!(c.rpc_urls[0].contains("testnet"));
    }

    #[test]
    fn mainnet_needs_rpc_urls() {
        let g = payee();
        let vars = [
            ("NETWORK", "mainnet"),
            ("PAY_TO", g.as_str()),
            ("RPC_URLS", "https://a/, https://b"),
        ];
        let c = Config::build(env(&vars)).unwrap();
        assert_eq!(c.rpc_urls, ["https://a", "https://b"]);
        assert_eq!(c.passphrase, MAINNET_PASSPHRASE);
        assert!(Config::build(env(&[("NETWORK", "mainnet"), ("PAY_TO", g.as_str())])).is_err());
    }

    #[test]
    fn rejects_bad_values() {
        let g = payee();
        assert!(Config::build(env(&[])).is_err());
        assert!(Config::build(env(&[("PAY_TO", g.as_str()), ("NETWORK", "dev")])).is_err());
        assert!(Config::build(env(&[("PAY_TO", g.as_str()), ("PORT", "x")])).is_err());
        let old = Config::build(env(&[("PAY_TO", g.as_str()), ("PRICE_TABLE", "0:1,25:15")]));
        assert!(old.err().unwrap().contains("PRICE_BY_LETTERS"));
    }

    #[test]
    fn anchor_premium_parses() {
        assert_eq!(parse_premium("2"), Ok(2000));
        assert_eq!(parse_premium("1.5"), Ok(1500));
        assert!(parse_premium("0.5").is_err());
        assert!(parse_premium("lots").is_err());
    }

    #[test]
    fn oracles_default_per_network_and_can_be_turned_off() {
        let g = payee();
        let id = |s: &str| stellar_strkey::Contract::from_string(s).unwrap().0;
        let c = Config::build(env(&[("PAY_TO", g.as_str())])).unwrap();
        assert_eq!(
            c.oracle,
            Some(Oracles {
                xlm: id(ORACLE_XLM_TESTNET),
                fx: id(ORACLE_FX_TESTNET)
            })
        );
        let vars = [
            ("NETWORK", "mainnet"),
            ("PAY_TO", g.as_str()),
            ("RPC_URLS", "https://a"),
        ];
        let c = Config::build(env(&vars)).unwrap();
        assert_eq!(c.oracle.unwrap().xlm, id(ORACLE_XLM_MAINNET));
        assert_eq!(c.oracle.unwrap().fx, id(ORACLE_FX_MAINNET));

        let own = stellar_strkey::Contract([3u8; 32]).to_string();
        let c = Config::build(env(&[("PAY_TO", g.as_str()), ("ORACLE_FX", own.as_str())])).unwrap();
        assert_eq!(c.oracle.unwrap().fx, [3u8; 32]);
        assert_eq!(c.oracle.unwrap().xlm, id(ORACLE_XLM_TESTNET));

        let off = Config::build(env(&[("PAY_TO", g.as_str()), ("ORACLE", "off")])).unwrap();
        assert_eq!(off.oracle, None);
        assert!(Config::build(env(&[("PAY_TO", g.as_str()), ("ORACLE", "maybe")])).is_err());
        assert!(Config::build(env(&[("PAY_TO", g.as_str()), ("ORACLE_XLM", g.as_str())])).is_err());
    }

    #[test]
    fn vat_is_contained_in_the_price() {
        let g = payee();
        let c = Config::build(env(&[("PAY_TO", g.as_str())])).unwrap();
        let vat = c.vat.unwrap();
        assert_eq!(vat.text(), "20");
        // 60 XLM at 20% holds 10 XLM of VAT: 50 net, 10 VAT.
        assert_eq!(vat.contained(60 * 10_000_000), 10 * 10_000_000);
        // 5 XLM: 0.8333333 XLM to the stroop; 0.58 EUR: 0.0966 to the cent.
        assert_eq!(vat.contained(50_000_000), 8_333_333);
        assert_eq!(vat.contained(58), 10);
        // Half up: 3 cents at 20% hold 0.5 cents.
        assert_eq!(vat.contained(3), 1);
        assert_eq!(vat.contained(2), 0);
        assert_eq!(vat.contained(0), 0);
        let reduced = VatRate::parse("5.5").unwrap();
        assert_eq!(reduced.text(), "5.5");
        assert_eq!(reduced.contained(10_550), 550);
        assert_eq!(VatRate::parse("13.50").unwrap().text(), "13.5");
        assert_eq!(VatRate::parse("7.05").unwrap().text(), "7.05");
        assert_eq!(VatRate::parse("100").unwrap().contained(200), 100);

        let off = Config::build(env(&[("PAY_TO", g.as_str()), ("VAT_RATE", "0")])).unwrap();
        assert_eq!(off.vat, None);
        let ten = Config::build(env(&[("PAY_TO", g.as_str()), ("VAT_RATE", "10")])).unwrap();
        assert_eq!(ten.vat.unwrap().contained(110), 10);
        for bad in ["", ".5", "20%", "-1", "1.234", "101", "4294967296", "x"] {
            assert!(VatRate::parse(bad).is_err(), "{bad}");
        }
        assert!(Config::build(env(&[("PAY_TO", g.as_str()), ("VAT_RATE", "abc")])).is_err());
    }

    #[test]
    fn pay_to_is_a_plain_g_address() {
        let contract = stellar_strkey::Contract([7u8; 32]).to_string();
        assert!(Config::build(env(&[("PAY_TO", contract.as_str())])).is_err());
        assert!(Config::build(env(&[("PAY_TO", "GNOPE")])).is_err());
    }
}
