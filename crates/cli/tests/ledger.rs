//! `gaudy ledger sync` end to end, on testnet's `PAY_TO` and its newest test
//! sales. It needs Horizon, RPC and Kraken, so it only runs when asked:
//!
//! ```text
//! cargo test -p gaudy-cli --test ledger -- --ignored
//! ```
//!
//! It needs a `G` and a `C` sale among the newest payments. After a testnet
//! reset, `make smoke` makes new ones.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use serde_json::{Value, json};
use vanity::layout::{Kind, encode_string};
use vanity::site::TESTNET;

/// The newest payments a test books. Pricing an old sale takes over a second,
/// and testnet has hundreds.
const NEWEST: usize = 20;

fn gaudy(dir: &Path, args: &[&str]) -> Command {
    let mut gaudy = Command::new(env!("CARGO_BIN_EXE_gaudy"));
    gaudy
        .args(["ledger", "--network", "testnet", "--dir"])
        .arg(dir)
        .args(args);
    gaudy
}

fn ledger(dir: &Path, args: &[&str]) -> std::process::Output {
    gaudy(dir, args).output().expect("gaudy runs")
}

/// An empty directory for a test's books.
fn books(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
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

/// Books that stopped before the newest payments get each of them once, by
/// Horizon's own list, priced with its VAT.
#[test]
#[ignore = "reads testnet Horizon, RPC and Kraken"]
fn sync_books_every_new_sale_once() {
    let dir = books("ledger-testnet");
    let pay_to = encode_string(Kind::Account, &TESTNET.pay_to);
    let url = format!(
        "{}/accounts/{pay_to}/payments?order=desc&limit={}",
        TESTNET.horizon,
        NEWEST + 1
    );
    let get = || {
        let request = ureq::get(&url).config().timeout_global(Some(Duration::from_secs(10)));
        request.build().call()?.body_mut().read_json::<Value>()
    };
    let page = (0..4)
        .find_map(|_| get().ok())
        .unwrap_or_else(|| get().expect("Horizon answers"));
    let mut newest = page["_embedded"]["records"].as_array().expect("records").clone();
    let before = newest.pop().expect("a payment to PAY_TO");
    let cursor = json!({ "network": "testnet", "pay_to": pay_to, "cursor": before["paging_token"] });
    fs::write(dir.join("cursor.json"), cursor.to_string()).unwrap();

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
    for record in &newest {
        let id = record["id"].as_str().unwrap();
        assert!(sales.contains(id) || other.contains(id), "payment {id} is not booked");
    }
    assert!(rows.iter().any(|r| r["kind"] == "G"), "no G sale");
    assert!(rows.iter().any(|r| r["kind"] == "C"), "no C sale");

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

/// What the owner pays in is no revenue: the first record of all is `PAY_TO`'s
/// funding, and the books keep it apart from the sales. The run is stopped
/// there, since the whole history takes many minutes.
#[test]
#[ignore = "reads testnet Horizon"]
fn the_funding_of_pay_to_is_no_sale() {
    let dir = books("ledger-testnet-funding");
    let mut run = gaudy(&dir, &["sync"])
        .stdout(Stdio::null())
        .spawn()
        .expect("gaudy runs");
    let first = (0..300).find_map(|_| {
        sleep(Duration::from_millis(100));
        let other = fs::read_to_string(dir.join("other.jsonl")).unwrap_or_default();
        other.split_once('\n').map(|(line, _)| line.to_string())
    });
    run.kill().unwrap();
    run.wait().unwrap();

    let first: Value = serde_json::from_str(&first.expect("the funding is not in other.jsonl")).unwrap();
    assert_eq!(first["type"], "create_account", "{first}");
    let sales = fs::read_to_string(dir.join("sales.jsonl")).unwrap_or_default();
    assert!(
        !sales.contains(first["hash"].as_str().unwrap()),
        "the funding is a sale"
    );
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
