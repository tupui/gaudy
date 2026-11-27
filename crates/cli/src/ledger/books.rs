//! The ledger directory: `cursor.json`, `sales.jsonl` and `other.jsonl`.
//! Rows are only ever appended; the cursor is replaced whole, by a rename.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const SALES: &str = "sales.jsonl";
pub const OTHER: &str = "other.jsonl";
const CURSOR: &str = "cursor.json";

/// Where `sync` stopped, and when it last read to the end.
#[derive(Clone, Serialize, Deserialize)]
pub struct Cursor {
    pub network: String,
    pub pay_to: String,
    /// Horizon's paging token of the last record booked; empty before any.
    pub cursor: String,
    /// When a sync last read every payment, RFC 3339; empty before that.
    pub synced_at: String,
}

/// One sale, priced in EUR. Amounts are decimal text: XLM with up to 7
/// decimals, EUR with 2. Both prices contain the VAT.
#[derive(Clone, Serialize, Deserialize)]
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
#[derive(Clone, Serialize, Deserialize)]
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

    pub fn sales(&self) -> Result<Vec<Sale>, String> {
        self.rows(SALES)
    }

    pub fn others(&self) -> Result<Vec<Other>, String> {
        self.rows(OTHER)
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
