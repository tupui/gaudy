//! The ledger directory: `cursor.json`, `sales.jsonl`, `other.jsonl`,
//! `voids.jsonl` and `synced`. Rows are only ever appended: a sale booked by
//! mistake stays, and a void takes it out of the totals. The cursor is
//! replaced whole, by a rename.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const SALES: &str = "sales.jsonl";
pub const OTHER: &str = "other.jsonl";
pub const VOIDS: &str = "voids.jsonl";
const CURSOR: &str = "cursor.json";
/// When a sync last read every payment. It changes on every run, so it is
/// kept apart from the books, which change only with a new record.
const SYNCED: &str = "synced";

/// Where `sync` stopped.
#[derive(Serialize, Deserialize)]
pub struct Cursor {
    pub network: String,
    pub pay_to: String,
    /// Horizon's paging token of the last record booked; empty before any.
    pub cursor: String,
}

/// One sale, priced in EUR. Amounts are decimal text: XLM with up to 7
/// decimals, EUR with 2. Both prices contain the VAT.
#[derive(Serialize, Deserialize)]
pub struct Sale {
    /// Horizon's operation id of the payment.
    pub operation: String,
    pub hash: String,
    pub time: String,
    pub ledger: u32,
    /// `G` (an account) or `C` (a contract salt).
    pub kind: String,
    pub address: String,
    pub buyer: String,
    pub price_xlm: String,
    pub net_xlm: String,
    pub vat_xlm: String,
    /// Percent.
    pub vat_rate: String,
    pub price_eur: String,
    pub net_eur: String,
    pub vat_eur: String,
    pub eur_per_xlm: String,
    /// `reflector` or `kraken`.
    pub rate_source: String,
    /// The oracle record's or the trade's time.
    pub rate_time: String,
    /// `version` of config/gaudy.toml in the build that booked the sale.
    pub config_version: u32,
}

/// A payment record of `PAY_TO` that is not a sale, in or out.
#[derive(Serialize, Deserialize)]
pub struct Other {
    /// Horizon's operation id.
    pub id: String,
    pub hash: String,
    pub time: String,
    pub ledger: Option<u32>,
    #[serde(rename = "type")]
    pub kind: String,
    pub from: Option<String>,
    pub to: Option<String>,
    /// `native`, or `CODE:ISSUER`.
    pub asset: Option<String>,
    pub amount: Option<String>,
    pub memo_type: Option<String>,
    pub memo: Option<String>,
}

/// A sale taken out of the totals, such as the owner's own test purchase.
#[derive(Serialize, Deserialize)]
pub struct Void {
    /// The sale's transaction hash.
    pub hash: String,
    pub reason: String,
    /// When it was voided, RFC 3339.
    pub time: String,
}

pub struct Books {
    dir: PathBuf,
}

impl Books {
    pub fn new(dir: &Path) -> Self {
        Self { dir: dir.to_path_buf() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Creates the directory, and locks it until the file is dropped: two
    /// syncs at once would each book the same new sale.
    pub fn lock(&self) -> Result<File, String> {
        fs::create_dir_all(&self.dir)
            .and_then(|()| File::open(&self.dir))
            .map_err(|e| format!("{}: {e}", self.dir.display()))
            .and_then(|dir| match dir.try_lock() {
                Ok(()) => Ok(dir),
                Err(e) => Err(format!("{}: {e}, is another sync running?", self.dir.display())),
            })
    }

    /// The cursor, or `None` before the first sync. A directory kept for
    /// another network or another `PAY_TO` is refused.
    pub fn cursor(&self, network: &str, pay_to: &str) -> Result<Option<Cursor>, String> {
        let path = self.dir.join(CURSOR);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let cursor: Cursor = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if cursor.network != network || cursor.pay_to != pay_to {
            return Err(format!(
                "{} holds the books of {} {}, not {network} {pay_to}",
                self.dir.display(),
                cursor.network,
                cursor.pay_to
            ));
        }
        Ok(Some(cursor))
    }

    pub fn save_cursor(&self, cursor: &Cursor) -> Result<(), String> {
        let path = self.dir.join(CURSOR);
        let temp = self.dir.join(format!("{CURSOR}.new"));
        let text = serde_json::to_string_pretty(cursor).map_err(|e| e.to_string())? + "\n";
        fs::write(&temp, text)
            .and_then(|()| fs::rename(&temp, &path))
            .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// When a sync last read every payment, RFC 3339, or `None` before that.
    pub fn synced(&self) -> Result<Option<String>, String> {
        let path = self.dir.join(SYNCED);
        match fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text.trim().to_string()).filter(|t| !t.is_empty())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save_synced(&self, time: &str) -> Result<(), String> {
        let path = self.dir.join(SYNCED);
        fs::write(&path, format!("{time}\n")).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Every booked sale, the voided ones included. A sale booked twice, as
    /// a bad merge would, is refused: the totals would count it twice.
    pub fn sales(&self) -> Result<Vec<Sale>, String> {
        let sales: Vec<Sale> = self.rows(SALES)?;
        let mut seen = HashSet::new();
        match sales.iter().find(|s| !seen.insert(&s.operation)) {
            Some(twice) => Err(format!("{SALES} books the sale {} twice", twice.hash)),
            None => Ok(sales),
        }
    }

    pub fn others(&self) -> Result<Vec<Other>, String> {
        self.rows(OTHER)
    }

    pub fn voids(&self) -> Result<Vec<Void>, String> {
        self.rows(VOIDS)
    }

    fn rows<T: DeserializeOwned>(&self, file: &str) -> Result<Vec<T>, String> {
        let path = self.dir.join(file);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        text.lines()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty())
            .map(|(n, line)| serde_json::from_str(line).map_err(|e| format!("{} line {}: {e}", path.display(), n + 1)))
            .collect()
    }

    /// Voids the sale of transaction `hash`: it must be booked, and not void
    /// already. Its row stays as it was booked.
    pub fn void(&self, hash: &str, reason: &str, time: &str) -> Result<Sale, String> {
        let sale = self
            .sales()?
            .into_iter()
            .find(|s| s.hash == hash)
            .ok_or_else(|| format!("no sale {hash} in {}", self.dir.display()))?;
        if let Some(void) = self.voids()?.into_iter().find(|v| v.hash == hash) {
            return Err(format!("sale {hash} is void since {}: {}", void.time, void.reason));
        }
        if reason.trim().is_empty() {
            return Err("a void needs a reason".into());
        }
        let void = Void {
            hash: hash.into(),
            reason: reason.trim().into(),
            time: time.into(),
        };
        self.append(VOIDS, &void)?;
        Ok(sale)
    }

    /// Appends `row` to `file` as one line, written through to disk.
    pub fn append<T: Serialize>(&self, file: &str, row: &T) -> Result<(), String> {
        let path = self.dir.join(file);
        let line = serde_json::to_string(row).map_err(|e| e.to_string())? + "\n";
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut f| f.write_all(line.as_bytes()).and_then(|()| f.sync_data()))
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}
