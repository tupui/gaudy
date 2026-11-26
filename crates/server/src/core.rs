//! What the handlers share: config, chain, store, SQLite,
//! incident log and the JSON the API speaks.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Value, json};
use vanity::contract::Deployer;
use vanity::layout::Kind;

use crate::config::Config;
use crate::oracle::EurRate;
use crate::pricing::format_xlm;
use crate::rpc::{AccountInfo, Chain};
use crate::store::{HitView, Store};

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn kind_letter(kind: Kind) -> &'static str {
    match kind {
        Kind::Account => "G",
        Kind::Contract => "C",
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct OrderRow {
    pub id: String,
    pub created: u64,
    pub address: String,
    pub kind: String,
    pub wallet: String,
    pub deployer: Option<String>,
    pub price_stroops: i64,
    pub tx_hash: String,
    pub salt: Option<String>,
    pub network: String,
    /// EUR per XLM with 7 decimals, from Reflector at delivery; `None` when unknown.
    pub eur_per_xlm: Option<String>,
    /// The price in EUR, rounded to the cent, from `eur_per_xlm`.
    pub price_eur: Option<String>,
    /// Unix seconds of the oracle record behind `eur_per_xlm`.
    pub rate_time: Option<u64>,
    /// The VAT rate in percent the price contained at the sale (`20`);
    /// `None` without VAT, or for a sale recorded before it was kept.
    pub vat_rate: Option<String>,
}

/// Columns added after the first release, as `ALTER TABLE` adds them to an
/// older file. Amounts are exact decimal text, never REAL.
const ADDED_COLUMNS: [(&str, &str); 4] = [
    ("eur_per_xlm", "TEXT"),
    ("price_eur", "TEXT"),
    ("rate_time", "INTEGER"),
    ("vat_rate", "TEXT"),
];

fn add_missing_columns(conn: &Connection) -> rusqlite::Result<()> {
    let present: Vec<String> = conn
        .prepare("PRAGMA table_info(orders)")?
        .query_map([], |r| r.get(1))?
        .collect::<rusqlite::Result<_>>()?;
    for (name, kind) in ADDED_COLUMNS {
        if !present.iter().any(|c| c == name) {
            conn.execute_batch(&format!("ALTER TABLE orders ADD COLUMN {name} {kind};"))?;
        }
    }
    Ok(())
}

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = if path == Path::new(":memory:") {
            Connection::open_in_memory()
        } else {
            Connection::open(path)
        }
        .map_err(|e| format!("sqlite {}: {e}", path.display()))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS orders (
                id TEXT PRIMARY KEY, created INTEGER NOT NULL, address TEXT NOT NULL, kind TEXT NOT NULL,
                wallet TEXT NOT NULL, deployer TEXT, price_stroops INTEGER NOT NULL, tx_hash TEXT NOT NULL,
                salt TEXT, network TEXT NOT NULL);",
        )
        .map_err(|e| e.to_string())?;
        add_missing_columns(&conn).map_err(|e| format!("sqlite {}: {e}", path.display()))?;
        Ok(Self { conn: Mutex::new(conn) })
    }

    pub fn insert(&self, o: &OrderRow) -> Result<(), String> {
        self.conn
            .lock()
            .expect("db lock")
            .execute(
                "INSERT OR REPLACE INTO orders (id, created, address, kind, wallet, deployer, price_stroops, tx_hash, salt, network,
                 eur_per_xlm, price_eur, rate_time, vat_rate)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    o.id,
                    o.created as i64,
                    o.address,
                    o.kind,
                    o.wallet,
                    o.deployer,
                    o.price_stroops,
                    o.tx_hash,
                    o.salt,
                    o.network,
                    o.eur_per_xlm,
                    o.price_eur,
                    o.rate_time.map(|t| t as i64),
                    o.vat_rate
                ],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn get(&self, id: &str) -> Option<OrderRow> {
        self.conn
            .lock()
            .expect("db lock")
            .query_row(
                "SELECT id, created, address, kind, wallet, deployer, price_stroops, tx_hash, salt, network,
                 eur_per_xlm, price_eur, rate_time, vat_rate FROM orders WHERE id = ?1",
                params![id],
                |r| {
                    Ok(OrderRow {
                        id: r.get(0)?,
                        created: r.get::<_, i64>(1)? as u64,
                        address: r.get(2)?,
                        kind: r.get(3)?,
                        wallet: r.get(4)?,
                        deployer: r.get(5)?,
                        price_stroops: r.get(6)?,
                        tx_hash: r.get(7)?,
                        salt: r.get(8)?,
                        network: r.get(9)?,
                        eur_per_xlm: r.get(10)?,
                        price_eur: r.get(11)?,
                        rate_time: r.get::<_, Option<i64>>(12)?.map(|t| t as u64),
                        vat_rate: r.get(13)?,
                    })
                },
            )
            .ok()
    }
}

pub struct Core {
    pub config: Config,
    pub chain: Arc<dyn Chain>,
    pub store: Store,
    pub network_id: [u8; 32],
    pub db: Db,
    /// Stroops, from the latest ledger header.
    pub base_reserve: AtomicI64,
    /// How often and how long a handler polls for its transaction.
    pub poll_every: Duration,
    pub poll_for: Duration,
    /// Addresses that left the shop (sold or dumped), for the feed's `gone`.
    pub gone: tokio::sync::broadcast::Sender<String>,
    /// The EUR value of a sale; `None` with `ORACLE=off`.
    pub oracle: Option<Arc<EurRate>>,
}

impl Core {
    /// Tells every viewer the address is no longer for sale.
    pub fn mark_gone(&self, address: &str) {
        let _ = self.gone.send(address.to_string());
    }

    pub fn base_reserve(&self) -> i64 {
        self.base_reserve.load(Ordering::Relaxed)
    }

    /// Where buyers' payments go.
    pub fn payee(&self) -> [u8; 32] {
        self.config.pay_to
    }

    /// What the buyer's wallet puts into its new account: two base reserves,
    /// one for the signer, and a margin for its first fees.
    pub fn starting_balance(&self) -> i64 {
        3 * self.base_reserve() + self.config.margin
    }

    /// Our fee, in stroops, for a hit of `score` bits: the `PRICE_BY_LETTERS`
    /// step for the letters it fixes, and `ANCHOR_PREMIUM` times more when it
    /// reads from the top. The same for both kinds, and for feed and hunt hits.
    pub fn price(&self, _kind: Kind, score: u32, anchored: bool) -> i64 {
        let base = self.config.prices.price(vanity::layout::letters(score));
        if anchored {
            base.saturating_mul(self.config.anchor_premium_permille) / 1000
        } else {
            base
        }
    }

    /// What a `G` buyer also puts into the new account, which stays theirs.
    pub fn funding(&self, kind: Kind) -> Option<i64> {
        (kind == Kind::Account).then(|| self.starting_balance())
    }

    pub fn hit_json(&self, view: &HitView) -> Value {
        let mut hit = json!({
            "id": view.address,
            "kind": kind_letter(view.kind),
            "address": view.address,
            "words": view.words.iter().map(|w| json!({"start": w.start, "len": w.len, "word": w.word})).collect::<Vec<_>>(),
            "score": view.score,
            "anchored": view.anchored,
            "price": format_xlm(self.price(view.kind, view.score, view.anchored)),
        });
        if let Some(funding) = self.funding(view.kind) {
            hit["funding"] = json!(format_xlm(funding));
        }
        hit
    }

    pub fn explorer_tx(&self, hash: &str) -> String {
        format!("{}/tx/{hash}", self.config.explorer)
    }

    /// Appends to `incidents.jsonl` and says so loudly.
    pub fn incident(&self, address: &str, reason: &str, account: Option<&AccountInfo>, order: Option<&str>) {
        let line = json!({
            "ts": now(),
            "network": self.config.network.name(),
            "address": address,
            "reason": reason,
            "order": order,
            "account": account.map(|a| json!({
                "balance_stroops": a.balance,
                "thresholds": a.thresholds,
                "signers": a.signers.iter().map(|(k, w)| json!({"key": k, "weight": w})).collect::<Vec<_>>(),
            })),
        });
        eprintln!(
            "!!! INCIDENT {reason}: {address} was already on chain; hit dumped. See {}",
            self.config.incidents_path.display()
        );
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.config.incidents_path)
            .and_then(|mut f| writeln!(f, "{line}"));
        if let Err(e) = written {
            eprintln!("!!! could not write the incident log: {e}");
        }
    }
}

/// The deploy snippets for a revealed salt.
pub fn deploy_lines(deployer: &Deployer, salt_hex: &str, network: &str) -> Value {
    match deployer {
        Deployer::Account(_) => {
            let who = deployer.address();
            json!({
                "cli": format!("stellar contract deploy --wasm <path> --source {who} --network {network} --salt {salt_hex}"),
                "js": format!(
                    "Operation.createCustomContract({{ address: new Address(\"{who}\"), wasmHash, salt: Buffer.from(\"{salt_hex}\", \"hex\") }})"
                ),
            })
        }
        Deployer::Contract(_) => json!({
            "rust": format!(
                "env.deployer().with_current_contract(BytesN::from_array(&env, &hex!(\"{salt_hex}\"))).deploy_v2(wasm_hash, args)"
            ),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deploy_lines_per_deployer() {
        let g = deploy_lines(&Deployer::Account([4; 32]), "ab", "testnet");
        assert!(g["cli"].as_str().unwrap().contains("--salt ab"));
        assert!(g["cli"].as_str().unwrap().contains("--network testnet"));
        assert!(g["js"].as_str().unwrap().contains("createCustomContract"));
        let c = deploy_lines(&Deployer::Contract([4; 32]), "ab", "testnet");
        assert!(c["rust"].as_str().unwrap().contains("with_current_contract"));
        assert!(c.get("cli").is_none());
    }

    #[test]
    fn orders_round_trip() {
        let db = Db::open(Path::new(":memory:")).unwrap();
        let row = OrderRow {
            id: "o".into(),
            created: 5,
            address: "CA".into(),
            kind: "C".into(),
            wallet: "GA".into(),
            deployer: Some("GB".into()),
            price_stroops: 7,
            tx_hash: "ff".into(),
            salt: Some("00".into()),
            network: "testnet".into(),
            eur_per_xlm: Some("0.1162520".into()),
            price_eur: Some("6.98".into()),
            rate_time: Some(1_795_697_400),
            vat_rate: Some("20".into()),
        };
        db.insert(&row).unwrap();
        assert_eq!(db.get("o"), Some(row));
        assert_eq!(db.get("x"), None);
    }

    #[test]
    fn an_older_file_gets_the_eur_columns() {
        let mut name = [0u8; 8];
        getrandom::fill(&mut name).unwrap();
        let path = std::env::temp_dir().join(format!("vanity-migrate-{}.sqlite", hex::encode(name)));
        {
            // The schema before EUR amounts, with a sale in it.
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE orders (
                    id TEXT PRIMARY KEY, created INTEGER NOT NULL, address TEXT NOT NULL, kind TEXT NOT NULL,
                    wallet TEXT NOT NULL, deployer TEXT, price_stroops INTEGER NOT NULL, tx_hash TEXT NOT NULL,
                    salt TEXT, network TEXT NOT NULL);
                 INSERT INTO orders VALUES ('old', 5, 'GA', 'G', 'GW', NULL, 7, 'ff', NULL, 'testnet');",
            )
            .unwrap();
        }
        let db = Db::open(&path).unwrap();
        let old = db.get("old").unwrap();
        assert_eq!(
            (
                old.price_stroops,
                old.eur_per_xlm,
                old.price_eur,
                old.rate_time,
                old.vat_rate
            ),
            (7, None, None, None, None)
        );
        let new = OrderRow {
            id: "new".into(),
            eur_per_xlm: Some("0.1162520".into()),
            price_eur: Some("0.00".into()),
            rate_time: Some(9),
            vat_rate: Some("20".into()),
            ..old
        };
        db.insert(&new).unwrap();
        assert_eq!(db.get("new"), Some(new));
        drop(db);
        // A second open finds every column there and changes nothing.
        let db = Db::open(&path).unwrap();
        assert_eq!(db.get("old").unwrap().eur_per_xlm, None);
        assert_eq!(db.get("new").unwrap().rate_time, Some(9));
        drop(db);
        let _ = std::fs::remove_file(&path);
    }
}
