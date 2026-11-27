//! `gaudy ledger sync` end to end, on testnet's `PAY_TO` and its real test
//! sales. It needs Horizon, RPC and Kraken, so it only runs when asked:
//!
//! ```text
//! cargo test -p gaudy-cli --test ledger -- --ignored
//! ```
//!
//! It needs at least one `G` and one `C` sale on testnet. After a testnet
//! reset, `make smoke` makes new ones.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn ledger(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_gaudy"))
        .args(["ledger", "--network", "testnet", "--dir"])
        .arg(dir)
        .args(args)
        .output()
        .expect("gaudy runs")
}

fn sync(dir: &Path) {
    let run = ledger(dir, &["sync"]);
    assert!(
        run.status.success(),
        "sync failed: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

/// EUR text with two decimals, in cents.
fn cents(row: &Value, field: &str) -> i64 {
    let text = row[field].as_str().unwrap_or_else(|| panic!("{field} in {row}"));
    let (whole, frac) = text.split_once('.').unwrap_or_else(|| panic!("{field} = {text}"));
    assert_eq!(frac.len(), 2, "{field} = {text}");
    whole.parse::<i64>().unwrap() * 100 + frac.parse::<i64>().unwrap()
}

#[test]
#[ignore = "reads testnet Horizon, RPC and Kraken"]
fn sync_books_every_test_sale_once() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ledger-testnet");
    let _ = fs::remove_dir_all(&dir);

    sync(&dir);
    let sales = fs::read_to_string(dir.join("sales.jsonl")).expect("sales.jsonl");
    let other = fs::read_to_string(dir.join("other.jsonl")).unwrap_or_default();
    let rows: Vec<Value> = sales.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert!(!rows.is_empty(), "no sale booked");
    for row in &rows {
        let kind = row["kind"].as_str().unwrap();
        assert!(kind == "G" || kind == "C", "{row}");
        assert!(row["address"].as_str().unwrap().starts_with(kind), "{row}");
        let price = cents(row, "price_eur");
        assert!(price > 0, "{row}");
        assert_eq!(cents(row, "net_eur") + cents(row, "vat_eur"), price, "{row}");
        assert!(
            ["reflector", "kraken"].contains(&row["rate_source"].as_str().unwrap()),
            "{row}"
        );
    }
    // The testnet PAY_TO has both kinds of sale, and its own funding, which is no sale.
    assert!(rows.iter().any(|r| r["kind"] == "G"), "no G sale");
    assert!(rows.iter().any(|r| r["kind"] == "C"), "no C sale");
    assert!(
        other.contains("\"create_account\""),
        "PAY_TO's funding is missing from other.jsonl"
    );

    // Testnet keeps selling while this runs, so the second run may append
    // new sales, but it leaves every booked line as it was and books no
    // transaction twice.
    sync(&dir);
    let sales_again = fs::read_to_string(dir.join("sales.jsonl")).unwrap();
    let other_again = fs::read_to_string(dir.join("other.jsonl")).unwrap_or_default();
    assert!(sales_again.starts_with(&sales), "a second run changed booked sales");
    assert!(other_again.starts_with(&other), "a second run changed booked payments");
    assert_unique(&sales_again, "hash");
    assert_unique(&other_again, "id");
    assert!(ledger(&dir, &["status"]).status.success(), "status after a sync");
}

/// No two lines of `jsonl` share `key`.
fn assert_unique(jsonl: &str, key: &str) {
    let mut seen = HashSet::new();
    for line in jsonl.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        let value = row[key].as_str().unwrap().to_string();
        assert!(seen.insert(value), "{key} booked twice: {line}");
    }
}
